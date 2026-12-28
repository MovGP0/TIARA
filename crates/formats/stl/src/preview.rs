//! STL has no unit tag. One native unit is one millimetre before applying
//! the user's footprint scale. Normals come from the stored vertex order.
use super::{Document, invalid};
use glam::DVec3;
use std::io;
use tiara_format_ports::ImportMapper;
use tiara_parts::mesh::{Material, Mesh, Surface};

const MAX_TRIANGLES: usize = 100_000;

pub struct MeshMapper;

impl ImportMapper<Document, Mesh> for MeshMapper {
    type Error = io::Error;

    fn to_model(&self, source: &Document) -> io::Result<Mesh> {
        let count = match source {
            Document::Binary { facets, .. } => facets.len(),
            Document::Ascii(solids) => solids.iter().map(|s| s.facets.len()).sum(),
        };
        if !(1..=MAX_TRIANGLES).contains(&count) {
            return Err(invalid("Expected 1 to 100000 STL triangles for preview"));
        }
        source.validate()?;
        // Keep corners independent across sharp creases. Some writers provide
        // zero normals, so let the renderer compute the flat face normals.
        let mut positions = Vec::with_capacity(3 * count);
        let mut triangles = Vec::with_capacity(count);
        let mut push = |corners: [[f64; 3]; 3]| -> io::Result<()> {
            let [a, b, c] = corners.map(DVec3::from_array);
            if corners.iter().flatten().any(|v| v.abs() > 100_000.0) {
                return Err(invalid("STL coordinates exceed 100000 mm"));
            }
            if (b - a).cross(c - a).try_normalize().is_none() {
                return Err(invalid("Degenerate STL triangle"));
            }
            let start = u32::try_from(positions.len()).map_err(io::Error::other)?;
            positions.extend(corners);
            triangles.push([start, start + 1, start + 2]);
            Ok(())
        };
        match source {
            Document::Ascii(solids) => {
                for triangle in solids.iter().flat_map(|s| &s.facets) {
                    push(triangle.vertices)?;
                }
            }
            Document::Binary { facets, .. } => {
                for facet in facets {
                    push(facet.triangle.vertices.map(|p| p.map(f64::from)))?;
                }
            }
        }
        Ok(Mesh {
            visible: true,
            surfaces: vec![Surface {
                positions,
                triangles,
                colors: Vec::new(),
                normals: Vec::new(),
                solid: false,
                material: Material {
                    diffuse: [0.7, 0.74, 0.8],
                    specular: [0.2; 3],
                    emissive: [0.; 3],
                    shininess: 0.3,
                    opacity: 1.0,
                },
            }],
        })
    }
}
