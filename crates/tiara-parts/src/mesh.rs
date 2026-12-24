//! Indexed component geometry in right-handed millimetres. Triangle fronts
//! wind counterclockwise. Normals are per vertex or empty for flat shading.
use crate::Model3d;
use glam::{DAffine3, DQuat, DVec3};
use serde::Serialize;
use std::io;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Material {
    pub diffuse: [f64; 3],
    pub emissive: [f64; 3],
    pub specular: [f64; 3],
    pub shininess: f64,
    pub opacity: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Surface {
    pub positions: Vec<[f64; 3]>,
    pub normals: Vec<[f64; 3]>,
    /// Optional per-vertex diffuse RGBA. Alpha multiplies material opacity.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub colors: Vec<[f32; 4]>,
    pub triangles: Vec<[u32; 3]>,
    pub material: Material,
    pub solid: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Mesh {
    pub surfaces: Vec<Surface>,
    pub visible: bool,
}

fn invalid(reason: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, reason)
}

impl Material {
    fn valid(&self) -> bool {
        self.diffuse
            .iter()
            .chain(&self.emissive)
            .chain(&self.specular)
            .chain([&self.opacity, &self.shininess])
            .all(|v| (0.0..=1.0).contains(v))
    }
}

impl Surface {
    /// Apply an affine instance transform. Reflections change the winding
    /// independently of whether a surface is visible from both sides.
    /// # Errors
    /// Rejects inconsistent attributes, invalid indices and singular transforms.
    pub fn transformed(mut self, transform: DAffine3) -> io::Result<Self> {
        if self.triangles.is_empty()
            || self
                .triangles
                .iter()
                .flatten()
                .any(|&i| i as usize >= self.positions.len())
        {
            return Err(invalid("Missing triangles or invalid mesh index."));
        }
        if !self.colors.is_empty()
            && (self.colors.len() != self.positions.len()
                || self
                    .colors
                    .iter()
                    .flatten()
                    .any(|c| !(0.0..=1.0).contains(c)))
        {
            return Err(invalid("Invalid mesh vertex colours."));
        }
        if !self.material.valid()
            || (!self.normals.is_empty() && self.normals.len() != self.positions.len())
        {
            return Err(invalid("Invalid material or mesh normal count."));
        }
        let det = transform.matrix3.determinant();
        if !det.is_finite() || det == 0. {
            return Err(invalid("Invalid or singular model transform."));
        }
        for point in &mut self.positions {
            let p = transform.transform_point3(DVec3::from_array(*point));
            if !p.is_finite() {
                return Err(invalid("Non-finite model coordinates."));
            }
            *point = p.to_array();
        }
        let normals = transform.matrix3.inverse().transpose();
        for normal in &mut self.normals {
            *normal = (normals * DVec3::from_array(*normal))
                .try_normalize()
                .ok_or_else(|| invalid("Invalid surface normal."))?
                .to_array();
        }
        if det.is_sign_negative() {
            for face in &mut self.triangles {
                face.swap(1, 2);
            }
        }
        Ok(self)
    }
}

impl Model3d {
    /// Place geometry in the footprint frame. `KiCad` applies scale, then
    /// negative X, Y, Z rotations, then translation in millimetres.
    /// # Errors
    /// Reports invalid placement parameters or unusable surface data.
    pub fn place_mesh(&self, mut mesh: Mesh) -> io::Result<Mesh> {
        if mesh.surfaces.is_empty()
            || !(0.0..=1.0).contains(&self.opacity)
            || !self.rotation_deg.iter().all(|v| v.is_finite())
        {
            return Err(invalid("Missing geometry or invalid model placement."));
        }
        let [x, y, z] = self.rotation_deg.map(|v| -v.to_radians());
        let rotation =
            DQuat::from_rotation_z(z) * DQuat::from_rotation_y(y) * DQuat::from_rotation_x(x);
        let transform = DAffine3::from_scale_rotation_translation(
            DVec3::from_array(self.scale),
            rotation,
            DVec3::from_array(self.offset_mm),
        );
        mesh.visible &= self.visible;
        mesh.surfaces = mesh
            .surfaces
            .into_iter()
            .map(|surface| {
                let mut placed = surface.transformed(transform)?;
                placed.material.opacity *= self.opacity;
                Ok(placed)
            })
            .collect::<io::Result<_>>()?;
        Ok(mesh)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Case {
        scale: [f64; 3],
        angles: [f64; 3],
        offset: [f64; 3],
        point: [f64; 3],
        normal: [f64; 3],
        expected_point: [f64; 3],
        expected_normal: [f64; 3],
        reversed: bool,
    }
    fn sample(point: [f64; 3], normal: [f64; 3]) -> Mesh {
        Mesh {
            visible: true,
            surfaces: vec![Surface {
                positions: vec![point, [1., 0., 0.], [0., 0., 1.]],
                triangles: vec![[0, 1, 2]],
                normals: vec![normal; 3],
                colors: vec![],
                solid: true,
                material: Material {
                    diffuse: [0.5; 3],
                    specular: [0.; 3],
                    emissive: [0.; 3],
                    shininess: 0.2,
                    opacity: 0.6,
                },
            }],
        }
    }
    #[test]
    fn placement_rotates_axes_and_handles_reflections() -> io::Result<()> {
        // Independent column-vector examples from TIARA-s10v.185.
        for c in [
            Case {
                scale: [1.0, 1.0, 1.0],
                angles: [90.0, 0.0, 0.0],
                offset: [0.0, 0.0, 0.0],
                point: [1.0, 2.0, 3.0],
                normal: [0.0, 1.0, 0.0],
                expected_point: [1.0, 3.0, -2.0],
                expected_normal: [0.0, 0.0, -1.0],
                reversed: false,
            },
            Case {
                scale: [1.0, 1.0, 1.0],
                angles: [0.0, 90.0, 0.0],
                offset: [0.0, 0.0, 0.0],
                point: [4.0, 5.0, 6.0],
                normal: [1.0, 0.0, 0.0],
                expected_point: [-6.0, 5.0, 4.0],
                expected_normal: [0.0, 0.0, 1.0],
                reversed: false,
            },
            Case {
                scale: [1.0, 1.0, 1.0],
                angles: [0.0, 0.0, 90.0],
                offset: [0.0, 0.0, 0.0],
                point: [3.0, -1.0, 2.0],
                normal: [1.0, 0.0, 0.0],
                expected_point: [-1.0, -3.0, 2.0],
                expected_normal: [0.0, -1.0, 0.0],
                reversed: false,
            },
            Case {
                scale: [2.0, 3.0, 4.0],
                angles: [90.0, 90.0, 90.0],
                offset: [10.0, -1.0, 5.0],
                point: [1.0, 2.0, 3.0],
                normal: [1.0, 1.0, 1.0],
                expected_point: [22.0, -7.0, 7.0],
                expected_normal: [0.384_110_638_5, -0.512_147_518, 0.768_221_277],
                reversed: false,
            },
            Case {
                scale: [1.0, 2.0, 1.0],
                angles: [30.0, 0.0, 90.0],
                offset: [1.0, 2.0, 3.0],
                point: [0.0, 1.0, 0.0],
                normal: [0.0, 1.0, 1.0],
                expected_point: [2.732_050_807_6, 2.0, 2.0],
                expected_normal: [0.834_511_93, 0.0, 0.550_989_871_4],
                reversed: false,
            },
            Case {
                scale: [-1.0, 1.0, 1.0],
                angles: [0.0, 0.0, 0.0],
                offset: [5.0, 0.0, 0.0],
                point: [2.0, 3.0, 4.0],
                normal: [1.0, 2.0, 2.0],
                expected_point: [3.0, 3.0, 4.0],
                expected_normal: [-0.333_333_333_3, 0.666_666_666_7, 0.666_666_666_7],
                reversed: true,
            },
            Case {
                scale: [-2.0, -1.0, 1.0],
                angles: [0.0, 0.0, 90.0],
                offset: [0.0, 0.0, 1.0],
                point: [1.0, 1.0, 1.0],
                normal: [1.0, 1.0, 0.0],
                expected_point: [-1.0, 2.0, 2.0],
                expected_normal: [-0.894_427_191, 0.447_213_595_5, 0.0],
                reversed: false,
            },
        ] {
            let model = Model3d {
                path: String::new(),
                scale: c.scale,
                rotation_deg: c.angles,
                offset_mm: c.offset,
                opacity: 0.5,
                visible: false,
            };
            let mesh = model.place_mesh(sample(c.point, c.normal))?;
            assert!(!mesh.visible);
            let surface = &mesh.surfaces[0];
            assert!((surface.material.opacity - 0.3).abs() < 1e-10);
            assert!(
                DVec3::from_array(surface.positions[0]).abs_diff_eq(c.expected_point.into(), 1e-8)
            );
            assert!(
                DVec3::from_array(surface.normals[0]).abs_diff_eq(c.expected_normal.into(), 1e-8)
            );
            assert_eq!(
                surface.triangles[0],
                if c.reversed { [0, 2, 1] } else { [0, 1, 2] }
            );
        }
        Ok(())
    }

    #[test]
    fn invalid_mesh_never_reaches_a_renderer() {
        let surface = sample([0.; 3], [0., 0., 1.]).surfaces.remove(0);
        let mut bad = surface.clone();
        bad.triangles[0][1] = 3;
        assert!(bad.transformed(DAffine3::IDENTITY).is_err());
        let mut bad = surface.clone();
        bad.normals.pop();
        assert!(bad.transformed(DAffine3::IDENTITY).is_err());
        let mut bad = surface.clone();
        bad.positions[0][0] = f64::NAN;
        assert!(bad.transformed(DAffine3::IDENTITY).is_err());
        let mut bad = surface.clone();
        bad.material.opacity = 2.;
        assert!(bad.transformed(DAffine3::IDENTITY).is_err());
        assert!(
            surface
                .transformed(DAffine3::from_scale(DVec3::ZERO))
                .is_err()
        );
    }
}
