use super::{
    DVec3, Material, Node, Scene, Surface, Value, child, field, invalid, io, lookup, scalar,
};

pub(super) fn boolean(node: &Node, key: &str) -> io::Result<bool> {
    match field(node, key)? {
        Value::SFBool(v) => Ok(*v),
        _ => Err(invalid("Invalid geometry flag.")),
    }
}
pub(super) fn charge(left: &mut usize, cost: usize) -> io::Result<()> {
    *left = left
        .checked_sub(cost)
        .ok_or_else(|| invalid("Model exceeds the preview geometry limit."))?;
    Ok(())
}

pub(super) fn box_surface(
    size: DVec3,
    solid: bool,
    material: Material,
    budget: &mut usize,
) -> io::Result<Surface> {
    if size.min_element() <= 0. {
        return Err(invalid("Invalid box size."));
    }
    charge(budget, 8)?;
    let positions = (0..8)
        .map(|i| {
            let sign = |axis| if i & (1_i32 << axis) == 0 { -0.5 } else { 0.5 };
            (size * DVec3::new(sign(0), sign(1), sign(2))).to_array()
        })
        .collect();
    let mut triangles = Vec::new();
    for [a, b, c, d] in [
        [0, 2, 3, 1],
        [4, 5, 7, 6],
        [0, 1, 5, 4],
        [2, 6, 7, 3],
        [0, 4, 6, 2],
        [1, 3, 7, 5],
    ] {
        triangles.extend([[a, b, c], [a, c, d]]);
    }
    Ok(Surface {
        positions,
        triangles,
        material,
        solid,
        normals: vec![],
    })
}

fn vector_at(data: &Value, index: usize) -> io::Result<DVec3> {
    let i = index
        .checked_mul(3)
        .ok_or_else(|| invalid("Vector index overflow."))?;
    let result = match data {
        Value::MFVec3f(v) => v
            .get(i..)
            .and_then(|s| s.first_chunk::<3>())
            .map(|a| DVec3::from_array(a.map(f64::from))),
        Value::MFVec3d(v) => v
            .get(i..)
            .and_then(|s| s.first_chunk::<3>())
            .map(|a| DVec3::from_array(*a)),
        _ => None,
    };
    result.ok_or_else(|| invalid("Missing coordinate or normal."))
}

fn index(i: i32) -> io::Result<usize> {
    usize::try_from(i).map_err(|_| invalid("Negative vertex index."))
}

struct Normals<'a> {
    values: &'a Value,
    indices: &'a [i32],
    per_vertex: bool,
}
impl<'a> Normals<'a> {
    fn read(scene: &'a Scene, node: &'a Node, coords: &[i32]) -> io::Result<Option<Self>> {
        let Some(id) = child(node, "normal")? else {
            return Ok(None);
        };
        let values = field(lookup(scene, id)?, "vector")?;
        let Value::MFInt32(indices) = field(node, "normalIndex")? else {
            return Err(invalid("Invalid normal indices."));
        };
        let per_vertex = boolean(node, "normalPerVertex")?;
        if per_vertex
            && !indices.is_empty()
            && (coords.len() != indices.len()
                || coords
                    .iter()
                    .zip(indices)
                    .any(|(&c, &n)| (c == -1) != (n == -1)))
        {
            return Err(invalid("Coordinate and normal faces differ."));
        }
        Ok(Some(Self {
            values,
            indices,
            per_vertex,
        }))
    }

    fn at(&self, face: usize, corner: usize, vertex: usize) -> io::Result<DVec3> {
        let id = if self.indices.is_empty() {
            if self.per_vertex { vertex } else { face }
        } else {
            index(
                *self
                    .indices
                    .get(if self.per_vertex { corner } else { face })
                    .ok_or_else(|| invalid("Missing normal index."))?,
            )?
        };
        vector_at(self.values, id)
    }
}

fn polygon(points: &[[f64; 3]], ccw: bool) -> io::Result<DVec3> {
    let origin = DVec3::from_array(points[0]);
    let edges = points[1..]
        .windows(2)
        .map(|p| (DVec3::from_array(p[0]) - origin).cross(DVec3::from_array(p[1]) - origin));
    let axis = edges
        .clone()
        .sum::<DVec3>()
        .try_normalize()
        .ok_or_else(|| invalid("Degenerate indexed face."))?;
    if points.len() > 3 {
        for i in 0..points.len() {
            let [a, b, c] = [0, 1, 2].map(|j| DVec3::from_array(points[(i + j) % points.len()]));
            if (b - a).cross(c - b).dot(axis) < 0. {
                return Err(invalid(
                    "Concave faces require triangulation before preview.",
                ));
            }
        }
    }
    Ok(if ccw { axis } else { -axis })
}

// Duplicate a corner where two faces require distinct normals. Use only
// incident faces inside the crease angle. Bound work for high-valence fans.
fn smooth(normals: &mut [[f64; 3]], vertices: &[usize], angle: f64) -> io::Result<()> {
    if angle <= 0. {
        return Ok(());
    }
    let mut incident = std::collections::BTreeMap::<usize, Vec<DVec3>>::new();
    for (&id, &n) in vertices.iter().zip(normals.iter()) {
        incident.entry(id).or_default().push(n.into());
    }
    let threshold = angle.min(std::f64::consts::PI).cos();
    for (&id, normal) in vertices.iter().zip(normals) {
        let faces = &incident[&id];
        if faces.len() > 256 {
            return Err(invalid("Too many faces at one vertex."));
        }
        let n = DVec3::from_array(*normal);
        *normal = faces
            .iter()
            .copied()
            .filter(|v| v.dot(n) > threshold)
            .sum::<DVec3>()
            .try_normalize()
            .unwrap_or(n)
            .to_array();
    }
    Ok(())
}

pub(super) fn indexed(
    scene: &Scene,
    node: &Node,
    material: Material,
    budget: &mut usize,
) -> io::Result<Surface> {
    if child(node, "color")?.is_some() {
        return Err(invalid("Vertex colours are not supported in preview."));
    }
    let coord = child(node, "coord")?.ok_or_else(|| invalid("Missing coordinates."))?;
    let data = field(lookup(scene, coord)?, "point")?;
    let Value::MFInt32(indices) = field(node, "coordIndex")? else {
        return Err(invalid("Missing face indices."));
    };
    charge(budget, indices.len())?;
    let assigned = Normals::read(scene, node, indices)?;
    let ccw = boolean(node, "ccw")?;
    let mut surface = Surface {
        positions: vec![],
        triangles: vec![],
        material,
        normals: vec![],
        solid: boolean(node, "solid")?,
    };
    let mut vertices = vec![];
    let mut cursor = 0;
    for (face, ids) in indices
        .split(|&v| v == -1)
        .filter(|ids| !ids.is_empty())
        .enumerate()
    {
        if ids.len() < 3 {
            return Err(invalid("Missing face vertices."));
        }
        let start = surface.positions.len();
        for (i, &number) in ids.iter().enumerate() {
            let id = index(number)?;
            surface.positions.push(vector_at(data, id)?.to_array());
            if let Some(source) = &assigned {
                surface
                    .normals
                    .push(source.at(face, cursor + i, id)?.to_array());
            } else {
                vertices.push(id);
            }
        }
        let axis = polygon(&surface.positions[start..], ccw)?;
        if assigned.is_none() {
            surface
                .normals
                .resize(surface.positions.len(), axis.to_array());
        }
        let first = u32::try_from(start).map_err(io::Error::other)?;
        let end = u32::try_from(surface.positions.len()).map_err(io::Error::other)?;
        for b in first + 1..end - 1 {
            surface.triangles.push(if ccw {
                [first, b, b + 1]
            } else {
                [first, b + 1, b]
            });
        }
        cursor += ids.len() + 1;
    }
    if assigned.is_none() {
        smooth(
            &mut surface.normals,
            &vertices,
            scalar(node, "creaseAngle")?,
        )?;
    }
    Ok(surface)
}
