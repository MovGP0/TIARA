//! WebGL resources belong to one canvas and are released on error or disposal.
#![allow(
    clippy::cast_possible_truncation,
    reason = "Shader inputs require 32-bit floats."
)]
use super::{
    Vector,
    mesh::{Extent, Geometry, Lighting, Surface},
};
use js_sys::{Float32Array, Uint32Array};
use wasm_bindgen::{JsCast, JsError, prelude::wasm_bindgen};
use web_sys::{
    HtmlCanvasElement, WebGl2RenderingContext as Gl, WebGlBuffer, WebGlContextAttributes,
    WebGlProgram, WebGlShader, WebGlUniformLocation, WebGlVertexArrayObject,
};

fn context(canvas: &HtmlCanvasElement) -> Result<Gl, JsError> {
    let attributes = WebGlContextAttributes::new();
    attributes.set_alpha(true);
    attributes.set_premultiplied_alpha(true);
    attributes.set_antialias(true);
    attributes.set_depth(true);
    canvas
        .get_context_with_context_options("webgl2", &attributes)
        .ok()
        .flatten()
        .map(JsCast::unchecked_into)
        .ok_or_else(|| {
            JsError::new("3D preview needs WebGL 2. File inspection is still available.")
        })
}

fn compile(gl: &Gl, kind: u32, source: &str, name: &str) -> Result<WebGlShader, JsError> {
    let shader = gl.create_shader(kind).ok_or_else(|| {
        JsError::new(&format!(
            "Model renderer: could not create the {name} shader (WebGL context lost?)"
        ))
    })?;
    gl.shader_source(&shader, source);
    gl.compile_shader(&shader);
    if !gl
        .get_shader_parameter(&shader, Gl::COMPILE_STATUS)
        .is_truthy()
        && !gl.is_context_lost()
    {
        let log = gl
            .get_shader_info_log(&shader)
            .unwrap_or_else(|| "no log".to_owned());
        gl.delete_shader(Some(&shader));
        return Err(JsError::new(&format!(
            "Model renderer: the {name} shader failed to compile: {log}"
        )));
    }
    Ok(shader)
}

struct Program {
    gl: Gl,
    handle: WebGlProgram,
}

impl Program {
    fn link(gl: Gl) -> Result<Self, JsError> {
        let handle = gl.create_program().ok_or_else(|| {
            JsError::new("Model renderer: could not create a shader program (WebGL context lost?)")
        })?;
        let program = Self { gl, handle };
        for (kind, source, name) in [
            (Gl::VERTEX_SHADER, include_str!("model.vert"), "vertex"),
            (Gl::FRAGMENT_SHADER, include_str!("model.frag"), "fragment"),
        ] {
            let shader = compile(&program.gl, kind, source, name)?;
            program.gl.attach_shader(&program.handle, &shader);
            // Deletion is deferred by WebGL while the shader is attached.
            program.gl.delete_shader(Some(&shader));
        }
        let gl = &program.gl;
        gl.link_program(&program.handle);
        if !gl
            .get_program_parameter(&program.handle, Gl::LINK_STATUS)
            .is_truthy()
            && !gl.is_context_lost()
        {
            let log = gl
                .get_program_info_log(&program.handle)
                .unwrap_or_else(|| "no log".to_owned());
            return Err(JsError::new(&format!(
                "Model renderer: the shader program failed to link: {log}"
            )));
        }
        Ok(program)
    }
}

impl Drop for Program {
    fn drop(&mut self) {
        self.gl.bind_vertex_array(None);
        self.gl.use_program(None);
        self.gl.delete_program(Some(&self.handle));
    }
}

struct Uniforms {
    view: Option<WebGlUniformLocation>,
    scale: Option<WebGlUniformLocation>,
    emissive: Option<WebGlUniformLocation>,
    specular: Option<WebGlUniformLocation>,
    shininess: Option<WebGlUniformLocation>,
    opacity: Option<WebGlUniformLocation>,
}

impl Uniforms {
    fn new(program: &Program) -> Self {
        let uniform = |name| program.gl.get_uniform_location(&program.handle, name);
        Self {
            view: uniform("uView"),
            scale: uniform("uScale"),
            emissive: uniform("uEmissive"),
            specular: uniform("uSpecular"),
            shininess: uniform("uShininess"),
            opacity: uniform("uOpacity"),
        }
    }
}

struct GpuSurface {
    gl: Gl,
    vao: WebGlVertexArrayObject,
    buffers: Vec<WebGlBuffer>,
    index: u32,
    centre: Vector,
    lighting: Lighting,
    translucent: bool,
    solid: bool,
    indexed: bool,
    count: i32,
}

impl Drop for GpuSurface {
    fn drop(&mut self) {
        self.gl.delete_vertex_array(Some(&self.vao));
        for buffer in &self.buffers {
            self.gl.delete_buffer(Some(buffer));
        }
    }
}

impl GpuSurface {
    fn upload(
        gl: &Gl,
        surface: &Surface,
        index: usize,
        geometry: &Geometry,
    ) -> Result<Self, JsError> {
        let indexed = !geometry.indices.is_empty();
        let count = if indexed {
            geometry.indices.len()
        } else {
            geometry.positions.len() / 3
        };
        let count = i32::try_from(count)?;
        let vao = gl.create_vertex_array().ok_or_else(|| {
            JsError::new("Model renderer: could not create a vertex array (WebGL context lost?)")
        })?;
        let mut gpu = Self {
            gl: gl.clone(),
            vao,
            buffers: Vec::new(),
            index: index as u32,
            centre: geometry.centre,
            lighting: surface.material.lighting(),
            translucent: surface.translucent(),
            solid: surface.solid,
            indexed,
            count,
        };
        gl.bind_vertex_array(Some(&gpu.vao));
        gpu.attribute(0, 3, &geometry.positions)?;
        gpu.attribute(1, 3, &geometry.normals)?;
        if !geometry.colors.is_empty() {
            gpu.attribute(2, 4, &geometry.colors)?;
        }
        if indexed {
            gpu.buffer(
                Gl::ELEMENT_ARRAY_BUFFER,
                &Uint32Array::from(geometry.indices.as_slice()),
            )?;
        }
        gl.bind_vertex_array(None);
        Ok(gpu)
    }

    fn buffer(&mut self, target: u32, data: &js_sys::Object) -> Result<(), JsError> {
        let buffer = self.gl.create_buffer().ok_or_else(|| {
            JsError::new(
                "Model renderer: could not create a GPU buffer (out of memory or context lost)",
            )
        })?;
        self.gl.bind_buffer(target, Some(&buffer));
        self.gl
            .buffer_data_with_array_buffer_view(target, data, Gl::STATIC_DRAW);
        self.buffers.push(buffer);
        Ok(())
    }

    fn attribute(&mut self, index: u32, width: i32, data: &[f32]) -> Result<(), JsError> {
        self.buffer(Gl::ARRAY_BUFFER, &Float32Array::from(data))?;
        self.gl.enable_vertex_attrib_array(index);
        self.gl
            .vertex_attrib_pointer_with_i32(index, width, Gl::FLOAT, false, 0, 0);
        Ok(())
    }

    fn render(&self, uniforms: &Uniforms) {
        let gl = &self.gl;
        if self.solid {
            gl.enable(Gl::CULL_FACE);
        } else {
            gl.disable(Gl::CULL_FACE);
        }
        // This constant supplies the colour when the VAO has no colour buffer.
        let [red, green, blue] = self.lighting.diffuse;
        gl.vertex_attrib4f(2, red, green, blue, 1.0);
        gl.uniform3fv_with_f32_array(uniforms.emissive.as_ref(), &self.lighting.emissive);
        gl.uniform3fv_with_f32_array(uniforms.specular.as_ref(), &self.lighting.specular);
        gl.uniform1f(uniforms.shininess.as_ref(), self.lighting.shininess);
        gl.uniform1f(uniforms.opacity.as_ref(), self.lighting.opacity);
        gl.bind_vertex_array(Some(&self.vao));
        if self.indexed {
            gl.draw_elements_with_i32(Gl::TRIANGLES, self.count, Gl::UNSIGNED_INT, 0);
        } else {
            gl.draw_arrays(Gl::TRIANGLES, 0, self.count);
        }
    }

    fn depth(&self, direction: Vector) -> f64 {
        self.centre.iter().zip(direction).map(|(a, b)| a * b).sum()
    }
}

#[wasm_bindgen]
pub struct ModelRenderer {
    canvas: HtmlCanvasElement,
    program: Program,
    uniforms: Uniforms,
    surfaces: Vec<GpuSurface>,
    visible: bool,
}

#[wasm_bindgen]
impl ModelRenderer {
    #[wasm_bindgen(constructor)]
    pub fn new(canvas: HtmlCanvasElement, input: &str, visible: bool) -> Result<Self, JsError> {
        let program = Program::link(context(&canvas)?)?;
        let uniforms = Uniforms::new(&program);
        let source: Vec<Option<Surface>> = serde_json::from_str(input)?;
        let extent = Extent::measure(&source)?;
        let mut surfaces = Vec::new();
        for (index, entry) in source.into_iter().enumerate() {
            let Some(mut surface) = entry else { continue };
            if surface.empty() {
                continue;
            }
            let geometry = surface.geometry(index, &extent)?;
            surfaces.push(GpuSurface::upload(&program.gl, &surface, index, &geometry)?);
        }
        Ok(Self {
            canvas,
            program,
            uniforms,
            surfaces,
            visible,
        })
    }

    pub fn draw(&self, yaw: f64, pitch: f64, zoom: f64, hidden: &[u32]) {
        let gl = &self.program.gl;
        if gl.is_context_lost() {
            return;
        }
        let width = i32::try_from(self.canvas.width().max(1)).unwrap_or(i32::MAX);
        let height = i32::try_from(self.canvas.height().max(1)).unwrap_or(i32::MAX);
        gl.viewport(0, 0, width, height);
        gl.clear_color(0.0, 0.0, 0.0, 0.0);
        gl.depth_mask(true);
        gl.clear(Gl::COLOR_BUFFER_BIT | Gl::DEPTH_BUFFER_BIT);
        if !self.visible || self.surfaces.is_empty() {
            return;
        }
        gl.use_program(Some(&self.program.handle));
        let direction = self.set_view(yaw, pitch, zoom, f64::from(width) / f64::from(height));
        gl.enable(Gl::DEPTH_TEST);
        gl.depth_func(Gl::LEQUAL);
        gl.front_face(Gl::CCW);
        gl.cull_face(Gl::BACK);
        gl.disable(Gl::BLEND);
        let mut translucent = Vec::new();
        for surface in &self.surfaces {
            if hidden.contains(&surface.index) {
                continue;
            }
            if surface.translucent {
                translucent.push((surface.depth(direction), surface));
            } else {
                surface.render(&self.uniforms);
            }
        }
        if !translucent.is_empty() {
            translucent.sort_by(|a, b| a.0.total_cmp(&b.0));
            gl.enable(Gl::BLEND);
            gl.blend_func(Gl::ONE, Gl::ONE_MINUS_SRC_ALPHA);
            gl.depth_mask(false);
            for (_, surface) in translucent {
                surface.render(&self.uniforms);
            }
            gl.depth_mask(true);
            gl.disable(Gl::BLEND);
        }
        gl.bind_vertex_array(None);
    }
}

impl ModelRenderer {
    fn set_view(&self, yaw: f64, pitch: f64, zoom: f64, aspect: f64) -> Vector {
        let (sy, cy) = yaw.sin_cos();
        let (sp, cp) = pitch.sin_cos();
        let direction = [sy * cp, -cy * cp, sp];
        let matrix = [
            cy,
            -sp * sy,
            direction[0],
            sy,
            sp * cy,
            direction[1],
            0.0,
            cp,
            direction[2],
        ];
        let z = if zoom.is_finite() && zoom > 0.0 {
            zoom
        } else {
            1.0
        };
        let gl = &self.program.gl;
        gl.uniform_matrix3fv_with_f32_array(
            self.uniforms.view.as_ref(),
            false,
            &matrix.map(|v| v as f32),
        );
        gl.uniform2f(
            self.uniforms.scale.as_ref(),
            (z / aspect.max(1.0)) as f32,
            (z * aspect.min(1.0)) as f32,
        );
        direction
    }
}
