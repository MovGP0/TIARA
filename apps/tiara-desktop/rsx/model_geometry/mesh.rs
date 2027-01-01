//! Prepare a shared model extent, then build each surface for upload.
#![allow(
    clippy::cast_possible_truncation,
    reason = "WebGL attributes use single precision and WASM indices are 32-bit."
)]
use super::Vector;
use serde::{Deserialize, Deserializer};
use wasm_bindgen::JsError;

#[derive(Deserialize)]
pub(super) struct Surface {
    #[serde(deserialize_with = "vectors")]
    positions: Vec<Vector>,
    #[serde(deserialize_with = "vectors")]
    normals: Vec<Vector>,
    #[serde(default)]
    colors: Vec<[f32; 4]>,
    triangles: Vec<Vec<Option<f64>>>,
    pub solid: bool,
    pub material: Material,
}

// JSON encodes nonfinite coordinates as null. Reject them for positions but
// treat them in source normals as a request to calculate flat normals.
fn vectors<'de, D: Deserializer<'de>>(input: D) -> Result<Vec<Vector>, D::Error> {
    let source = Vec::<[Option<f64>; 3]>::deserialize(input)?;
    Ok(source
        .into_iter()
        .map(|xyz| xyz.map(|v| v.unwrap_or(f64::NAN)))
        .collect())
}

#[derive(Deserialize)]
pub(super) struct Material {
    #[serde(default)]
    diffuse: Vec<Option<f32>>,
    #[serde(default)]
    emissive: Vec<Option<f32>>,
    #[serde(default)]
    specular: Vec<Option<f32>>,
    shininess: Option<f32>,
    opacity: Option<f32>,
}

fn rgb(values: &[Option<f32>], fallback: f32) -> [f32; 3] {
    std::array::from_fn(|i| {
        values
            .get(i)
            .copied()
            .flatten()
            .unwrap_or(fallback)
            .clamp(0.0, 1.0)
    })
}

pub(super) struct Lighting {
    pub diffuse: [f32; 3],
    pub emissive: [f32; 3],
    pub specular: [f32; 3],
    pub shininess: f32,
    pub opacity: f32,
}

impl Material {
    pub(super) fn lighting(&self) -> Lighting {
        let exponent = self.shininess.unwrap_or(32.0);
        let shininess = if exponent <= 1.0 {
            exponent * 128.0
        } else {
            exponent
        };
        Lighting {
            diffuse: rgb(&self.diffuse, 0.8),
            emissive: rgb(&self.emissive, 0.0),
            specular: rgb(&self.specular, 0.0),
            shininess: shininess.clamp(1.0, 256.0),
            opacity: self.opacity.unwrap_or(1.0).clamp(0.0, 1.0),
        }
    }
}

fn delta(a: Vector, b: Vector) -> Vector {
    std::array::from_fn(|i| a[i] - b[i])
}

fn length([x, y, z]: Vector) -> f64 {
    x.hypot(y).hypot(z)
}

fn normal(origin: Vector, second: Vector, third: Vector) -> Vector {
    let [dx, dy, dz] = delta(second, origin);
    let [ex, ey, ez] = delta(third, origin);
    let cross = [
        dy.mul_add(ez, -dz * ey),
        dz.mul_add(ex, -dx * ez),
        dx.mul_add(ey, -dy * ex),
    ];
    let magnitude = length(cross);
    if magnitude > 0.0 {
        cross.map(|value| value / magnitude)
    } else {
        [0.0, 0.0, 1.0]
    }
}

pub(super) struct Extent {
    centre: Vector,
    scale: f64,
}

impl Extent {
    pub(super) fn measure(surfaces: &[Option<Surface>]) -> Result<Self, JsError> {
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        for (index, surface) in surfaces.iter().flatten().enumerate() {
            for (vertex, xyz) in surface.positions.iter().enumerate() {
                for axis in 0..3 {
                    if !xyz[axis].is_finite() {
                        return Err(JsError::new(&format!(
                            "Model renderer: surface {index} vertex {vertex} has a non-finite coordinate"
                        )));
                    }
                    lo[axis] = lo[axis].min(xyz[axis]);
                    hi[axis] = hi[axis].max(xyz[axis]);
                }
            }
        }
        if lo[0] > hi[0] {
            return Err(JsError::new("No geometry to display."));
        }
        let centre = std::array::from_fn(|i| lo[i].midpoint(hi[i]));
        let radius = length(delta(hi, lo)) / 2.0;
        if !radius.is_finite() || radius <= 0.0 {
            return Err(JsError::new("Invalid model extent."));
        }
        Ok(Self {
            centre,
            scale: radius.recip(),
        })
    }
}

#[derive(Default)]
pub(super) struct Geometry {
    pub positions: Vec<f32>,
    pub normals: Vec<f32>,
    pub colors: Vec<f32>,
    pub indices: Vec<u32>,
    pub centre: Vector,
}

impl Surface {
    pub(super) const fn empty(&self) -> bool {
        self.triangles.is_empty()
    }

    pub(super) fn translucent(&self) -> bool {
        self.material.opacity.is_some_and(|alpha| alpha < 1.0)
            || self.colors.iter().any(|color| color[3] < 1.0)
    }

    #[allow(
        clippy::cast_sign_loss,
        reason = "Indices are validated as non-negative integers below the vertex count."
    )]
    fn indices(&self, index: usize) -> Result<Vec<[usize; 3]>, JsError> {
        let count = self.positions.len();
        self.triangles.iter().enumerate().map(|(number,t)| {
            if t.len()<3 {
                return Err(JsError::new(&format!("Model renderer: surface {index} triangle {number} has {} indices, expected 3",t.len())));
            }
            let mut corners=[0;3];
            for (dst,src) in corners.iter_mut().zip(t) {
                let v=src.unwrap_or(f64::NAN);
                if !v.is_finite() || v.fract()!=0.0 || v<0.0 || v as usize>=count {
                    return Err(JsError::new(&format!("Model renderer: surface {index} triangle {number} references vertex {v}, but the surface has {count}")));
                }
                *dst=v as usize;
            }
            Ok(corners)
        }).collect()
    }

    pub(super) fn geometry(&mut self, index: usize, extent: &Extent) -> Result<Geometry, JsError> {
        let triangles = self.indices(index)?;
        let count = self.positions.len();
        let mut result = Geometry::default();
        for xyz in &mut self.positions {
            *xyz = delta(*xyz, extent.centre).map(|coord| coord * extent.scale);
            for (centre, value) in result.centre.iter_mut().zip(*xyz) {
                *centre += value / f64::from(count as u32);
            }
        }
        let smooth = self.normals.len() == count
            && self.normals.iter().all(|&n| {
                let magnitude = length(n);
                magnitude.is_finite() && magnitude > 1e-12
            });
        if smooth {
            result.positions = self.positions.iter().flatten().map(|&v| v as f32).collect();
            result.normals = self
                .normals
                .iter()
                .flat_map(|&n| {
                    let magnitude = length(n);
                    n.map(|v| (v / magnitude) as f32)
                })
                .collect();
            result.colors = self.colors.iter().flatten().copied().collect();
            result.indices = triangles.into_iter().flatten().map(|i| i as u32).collect();
        } else {
            for corners in triangles {
                let [a, b, c] = corners.map(|i| self.positions[i]);
                let face = normal(a, b, c).map(|v| v as f32);
                for i in corners {
                    result.positions.extend(self.positions[i].map(|v| v as f32));
                    result.normals.extend(face);
                    if let Some(color) = self.colors.get(i) {
                        result.colors.extend(*color);
                    }
                }
            }
        }
        Ok(result)
    }
}
