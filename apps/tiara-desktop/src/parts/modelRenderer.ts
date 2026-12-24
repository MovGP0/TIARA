import type { Mesh } from "./types";

type Surface = Mesh["surfaces"][number];
type Vec3 = [number, number, number];
export function hasVisibleFaces(s: Surface): boolean {
  return s.material.opacity > 0 && (!s.colors?.length || s.colors.some(c => c[3] > 0));
}

interface GpuSurface {
  index: number; indexed: boolean; translucent: boolean;
  vao: WebGLVertexArrayObject; buffers: WebGLBuffer[]; count: number; solid: boolean; opacity: number;
  centre: Vec3; diffuse: Vec3; emissive: Vec3; specular: Vec3; shininess: number;
}

const VERTEX = `#version 300 es
layout(location = 0) in vec3 aPos;
layout(location = 1) in vec3 aNormal;
layout(location = 2) in vec4 aColor;
uniform mat3 uView;
uniform vec2 uScale;
out vec3 vNormal;
out vec4 vColor;
void main() {
  vec3 p = uView * aPos;
  vNormal = uView * aNormal;
  vColor = aColor;
  gl_Position = vec4(p.xy * uScale, -p.z * 0.99, 1.0);
}`;

const FRAGMENT = `#version 300 es
precision highp float;
in vec3 vNormal;
in vec4 vColor;
uniform vec3 uEmissive, uSpecular;
uniform float uShininess, uOpacity;
out vec4 outColor;
void main() {
  vec3 n = normalize(vNormal);
  if (!gl_FrontFacing) n = -n;
  vec3 key = normalize(vec3(0.35, 0.55, 0.76));
  float lambert = max(dot(n, key), 0.0);
  float fill = 0.25 * max(dot(n, normalize(vec3(-0.5, -0.3, 0.4))), 0.0);
  float spec = lambert > 0.0 ? pow(max(dot(n, normalize(key + vec3(0.0, 0.0, 1.0))), 0.0), uShininess) : 0.0;
  vec3 c = min(uEmissive + vColor.rgb * (0.22 + 0.7 * lambert + fill) + uSpecular * spec, vec3(1.0));
  float alpha = vColor.a * uOpacity;
  outColor = vec4(c * alpha, alpha);
}`;

const clamp01 = (v: number) => Math.min(1, Math.max(0, v));
const rgb = (a: number[] | undefined, fallback: number): Vec3 =>
  [0, 1, 2].map((i) => clamp01(Number.isFinite(a?.[i]) ? (a as number[])[i] : fallback)) as Vec3;

function compile(gl: WebGL2RenderingContext, type: number, source: string, name: string): WebGLShader {
  const shader = gl.createShader(type);
  if (!shader) throw new Error(`Model renderer: could not create the ${name} shader (WebGL context lost?)`);
  gl.shaderSource(shader, source);
  gl.compileShader(shader);
  if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS) && !gl.isContextLost()) {
    const log = gl.getShaderInfoLog(shader) ?? "no log";
    gl.deleteShader(shader);
    throw new Error(`Model renderer: the ${name} shader failed to compile: ${log}`);
  }
  return shader;
}

function geometry(s: Surface, index: number, c: Vec3, k: number) {
  const n = s.positions.length;
  const p = s.positions.map((v) => [(v[0] - c[0]) * k, (v[1] - c[1]) * k, (v[2] - c[2]) * k]);
  s.triangles.forEach((t, ti) => {
    if (t.length < 3) throw new Error(`Model renderer: surface ${index} triangle ${ti} has ${t.length} indices, expected 3`);
    for (const v of t.slice(0, 3))
      if (!Number.isInteger(v) || v < 0 || v >= n)
        throw new Error(`Model renderer: surface ${index} triangle ${ti} references vertex ${v}, but the surface has ${n}`);
  });
  const smooth = s.normals.length === n && s.normals.every((v) => Number.isFinite(Math.hypot(v[0], v[1], v[2])) && Math.hypot(v[0], v[1], v[2]) > 1e-12);
  if (smooth) {
    const nrm = s.normals.flatMap((v) => { const l = Math.hypot(v[0], v[1], v[2]); return [v[0] / l, v[1] / l, v[2] / l]; });
    return { pos: new Float32Array(p.flat()), nrm: new Float32Array(nrm), idx: new Uint32Array(s.triangles.flatMap((t) => t.slice(0, 3))) };
  }
  const pos = new Float32Array(s.triangles.length * 9);
  const nrm = new Float32Array(s.triangles.length * 9);
  s.triangles.forEach(([ia, ib, ic], t) => {
    const [a, b, d] = [p[ia], p[ib], p[ic]];
    const e = [b[0] - a[0], b[1] - a[1], b[2] - a[2]], f = [d[0] - a[0], d[1] - a[1], d[2] - a[2]];
    let x = e[1] * f[2] - e[2] * f[1], y = e[2] * f[0] - e[0] * f[2], z = e[0] * f[1] - e[1] * f[0];
    const l = Math.hypot(x, y, z);
    [x, y, z] = l > 0 ? [x / l, y / l, z / l] : [0, 0, 1];
    [a, b, d].forEach((v, j) => { pos.set(v, t * 9 + j * 3); nrm.set([x, y, z], t * 9 + j * 3); });
  });
  return { pos, nrm, idx: null };
}

export function createRenderer(canvas: HTMLCanvasElement, mesh: Mesh): { draw(yaw: number, pitch: number, zoom: number, hidden?: ReadonlySet<number>): void; dispose(): void } {
  const gl = canvas.getContext("webgl2", { alpha: true, premultipliedAlpha: true, antialias: true, depth: true });
  if (!gl) throw new Error("3D preview needs WebGL 2. File inspection is still available.");
  const surfaces: GpuSurface[] = [];
  const shaders: WebGLShader[] = [];
  let program: WebGLProgram | null = null;
  let disposed = false;
  const dispose = () => {
    if (disposed) return;
    disposed = true;
    for (const s of surfaces) { gl.deleteVertexArray(s.vao); s.buffers.forEach((b) => gl.deleteBuffer(b)); }
    surfaces.length = 0;
    shaders.forEach((s) => gl.deleteShader(s));
    gl.bindVertexArray(null);
    gl.useProgram(null);
    if (program) gl.deleteProgram(program);
  };
  try {
    shaders.push(compile(gl, gl.VERTEX_SHADER, VERTEX, "vertex"));
    shaders.push(compile(gl, gl.FRAGMENT_SHADER, FRAGMENT, "fragment"));
    program = gl.createProgram();
    if (!program) throw new Error("Model renderer: could not create a shader program (WebGL context lost?)");
    shaders.forEach((s) => gl.attachShader(program as WebGLProgram, s));
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS) && !gl.isContextLost())
      throw new Error(`Model renderer: the shader program failed to link: ${gl.getProgramInfoLog(program) ?? "no log"}`);
    const lo = [Infinity, Infinity, Infinity], hi = [-Infinity, -Infinity, -Infinity];
    mesh.surfaces.filter(hasVisibleFaces).forEach((s, i) => s.positions.forEach((v, j) => {
      for (let a = 0; a < 3; a++) {
        if (!Number.isFinite(v[a])) throw new Error(`Model renderer: surface ${i} vertex ${j} has a non-finite coordinate`);
        lo[a] = Math.min(lo[a], v[a]); hi[a] = Math.max(hi[a], v[a]);
      }
    }));
    if (lo[0] > hi[0]) throw new Error("No geometry to display.");
    const centre: Vec3 = [(lo[0] + hi[0]) / 2, (lo[1] + hi[1]) / 2, (lo[2] + hi[2]) / 2];
    const radius = Math.hypot(hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]) / 2;
    if (!Number.isFinite(radius) || radius <= 0) throw new Error("Invalid model extent.");
    const k = 1 / radius;
    mesh.surfaces.forEach((s, i) => {
      const m = s.material, opacity = clamp01(Number.isFinite(m?.opacity) ? m.opacity : 1);
      if (s.triangles.length === 0 || !hasVisibleFaces(s)) return;
      const g = geometry(s, i, centre, k);
      const vao = gl.createVertexArray();
      if (!vao) throw new Error("Model renderer: could not create a vertex array (WebGL context lost?)");
      const gpu: GpuSurface = {
        index: i, indexed: !!g.idx, translucent: opacity < 1 || !!s.colors?.some(c => c[3] < 1),
        vao, buffers: [], count: g.idx ? g.idx.length : g.pos.length / 3, solid: s.solid, opacity,
        centre: s.positions.reduce<Vec3>((sum, v) => {
          for (let a = 0; a < 3; a++) sum[a] += (v[a] - centre[a]) * k / s.positions.length;
          return sum;
        }, [0, 0, 0]),
        diffuse: rgb(m?.diffuse, 0.8), emissive: rgb(m?.emissive, 0), specular: rgb(m?.specular, 0),
        shininess: Math.min(256, Math.max(1, Number.isFinite(m?.shininess) ? (m.shininess <= 1 ? m.shininess * 128 : m.shininess) : 32)),
      };
      surfaces.push(gpu);
      gl.bindVertexArray(vao);
      const upload = (target: number, data: Float32Array<ArrayBuffer> | Uint32Array<ArrayBuffer>, attribute?: number, width = 3) => {
        const buffer = gl.createBuffer();
        if (!buffer) throw new Error("Model renderer: could not create a GPU buffer (out of memory or context lost)");
        gpu.buffers.push(buffer);
        gl.bindBuffer(target, buffer);
        gl.bufferData(target, data, gl.STATIC_DRAW);
        if (attribute !== undefined) { gl.enableVertexAttribArray(attribute); gl.vertexAttribPointer(attribute, width, gl.FLOAT, false, 0, 0); }
      };
      upload(gl.ARRAY_BUFFER, g.pos, 0);
      upload(gl.ARRAY_BUFFER, g.nrm, 1);
      if (s.colors?.length) {
        const colors = s.colors;
        const values = g.idx ? colors.flat() : s.triangles.flatMap(t => t.flatMap(i => colors[i]));
        upload(gl.ARRAY_BUFFER, new Float32Array(values), 2, 4);
      }
      if (g.idx) upload(gl.ELEMENT_ARRAY_BUFFER, g.idx);
      gl.bindVertexArray(null);
    });
  } catch (error) { dispose(); throw error; }
  const prog = program as WebGLProgram;
  const u = (name: string) => gl.getUniformLocation(prog, name);
  const loc = { view: u("uView"), scale: u("uScale"), emissive: u("uEmissive"), specular: u("uSpecular"), shininess: u("uShininess"), opacity: u("uOpacity") };
  const render = (s: GpuSurface) => {
    if (s.solid) gl.enable(gl.CULL_FACE); else gl.disable(gl.CULL_FACE);
    // This constant supplies the colour when the VAO has no colour buffer.
    gl.vertexAttrib4f(2, ...s.diffuse, 1);
    gl.uniform3fv(loc.emissive, s.emissive); gl.uniform3fv(loc.specular, s.specular);
    gl.uniform1f(loc.shininess, s.shininess); gl.uniform1f(loc.opacity, s.opacity);
    gl.bindVertexArray(s.vao);
    if (s.indexed) gl.drawElements(gl.TRIANGLES, s.count, gl.UNSIGNED_INT, 0); else gl.drawArrays(gl.TRIANGLES, 0, s.count);
  };
  return {
    draw(yaw: number, pitch: number, zoom: number, hidden?: ReadonlySet<number>) {
      if (disposed) throw new Error("Model renderer: draw() called after dispose()");
      if (gl.isContextLost()) return;
      const w = Math.max(1, canvas.width), h = Math.max(1, canvas.height);
      gl.viewport(0, 0, w, h);
      gl.clearColor(0, 0, 0, 0);
      gl.depthMask(true);
      gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
      if (!mesh.visible || surfaces.length === 0) return;
      const cy = Math.cos(yaw), sy = Math.sin(yaw), cp = Math.cos(pitch), sp = Math.sin(pitch);
      const r: Vec3 = [cy, sy, 0], d: Vec3 = [sy * cp, -cy * cp, sp], up: Vec3 = [-sp * sy, sp * cy, cp];
      const aspect = w / h, z = Number.isFinite(zoom) && zoom > 0 ? zoom : 1;
      gl.useProgram(prog);
      gl.uniformMatrix3fv(loc.view, false, [r[0], up[0], d[0], r[1], up[1], d[1], r[2], up[2], d[2]]);
      gl.uniform2f(loc.scale, aspect >= 1 ? z / aspect : z, aspect >= 1 ? z : z * aspect);
      gl.enable(gl.DEPTH_TEST);
      gl.depthFunc(gl.LEQUAL);
      gl.frontFace(gl.CCW);
      gl.cullFace(gl.BACK);
      gl.disable(gl.BLEND);
      const visible = hidden ? surfaces.filter(s => !hidden.has(s.index)) : surfaces;
      visible.filter((s) => !s.translucent).forEach(render);
      const depth = (s: GpuSurface) => s.centre[0] * d[0] + s.centre[1] * d[1] + s.centre[2] * d[2];
      const translucent = visible.filter((s) => s.translucent).sort((a, b) => depth(a) - depth(b));
      if (translucent.length > 0) {
        gl.enable(gl.BLEND);
        gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
        gl.depthMask(false);
        translucent.forEach(render);
        gl.depthMask(true);
        gl.disable(gl.BLEND);
      }
      gl.bindVertexArray(null);
    },
    dispose,
  };
}
