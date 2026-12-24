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
        colors: vec![],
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

// Colours and normals use the same four per-face/per-corner indexing
// rules. Duplicate a vertex at each corner so shared coordinates can still
// have distinct attributes across adjacent triangles.
struct Attribute<'a> {
    values: &'a Value,
    indices: &'a [i32],
    per_vertex: bool,
}

impl<'a> Attribute<'a> {
    fn read(
        scene: &'a Scene,
        node: &'a Node,
        coords: &[i32],
        name: &str,
    ) -> io::Result<Option<Self>> {
        let Some(id) = child(node, name)? else {
            return Ok(None);
        };
        let values = field(
            lookup(scene, id)?,
            if name == "normal" { "vector" } else { "color" },
        )?;
        let Value::MFInt32(indices) = field(node, &format!("{name}Index"))? else {
            return Err(invalid("Invalid attribute indices."));
        };
        let per_vertex = boolean(node, &format!("{name}PerVertex"))?;
        // The VRML reader adds a trailing -1 to coordIndex only. A
        // matching final marker in the other arrays is optional.
        let coords = coords.strip_suffix(&[-1]).unwrap_or(coords);
        if per_vertex
            && !indices.is_empty()
            && (indices.len() < coords.len()
                || coords
                    .iter()
                    .zip(indices)
                    .any(|(&c, &n)| (c == -1) != (n == -1)))
        {
            return Err(invalid("Attribute indices do not match coordinate faces."));
        }
        Ok(Some(Self {
            values,
            indices,
            per_vertex,
        }))
    }

    fn at(&self, face: usize, corner: usize, vertex: usize) -> io::Result<usize> {
        if self.indices.is_empty() {
            return Ok(if self.per_vertex { vertex } else { face });
        }
        let offset = if self.per_vertex { corner } else { face };
        index(
            *self
                .indices
                .get(offset)
                .ok_or_else(|| invalid("Missing face attribute index."))?,
        )
    }

    fn rgba(&self, id: usize) -> io::Result<[f32; 4]> {
        // Read only the referenced colours. Shared palettes can be large.
        match self.values {
            Value::MFColor(v) => v.as_chunks::<3>().0.get(id).map(|p| [p[0], p[1], p[2], 1.]),
            Value::MFColorRGBA(v) => v.as_chunks::<4>().0.get(id).copied(),
            _ => None,
        }
        .ok_or_else(|| invalid("Missing indexed colour."))
    }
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
    work: &mut usize,
) -> io::Result<Surface> {
    let coord = child(node, "coord")?.ok_or_else(|| invalid("Missing coordinates."))?;
    let data = field(lookup(scene, coord)?, "point")?;
    let Value::MFInt32(indices) = field(node, "coordIndex")? else {
        return Err(invalid("Missing face indices."));
    };
    charge(budget, indices.len())?;
    let assigned = Attribute::read(scene, node, indices, "normal")?;
    let colors = Attribute::read(scene, node, indices, "color")?;
    let ccw = boolean(node, "ccw")?;
    let mut surface = Surface {
        positions: vec![],
        triangles: vec![],
        material,
        normals: vec![],
        colors: vec![],
        solid: boolean(node, "solid")?,
    };
    // ColorRGBA replaces the material alpha. Footprint opacity is
    // applied separately when placing this mesh.
    if colors
        .as_ref()
        .is_some_and(|c| matches!(c.values, Value::MFColorRGBA(_)))
    {
        surface.material.opacity = 1.;
    }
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
            if let Some(palette) = &colors {
                let key = palette.at(face, cursor + i, id)?;
                surface.colors.push(palette.rgba(key)?);
            }
            if let Some(source) = &assigned {
                surface
                    .normals
                    .push(vector_at(source.values, source.at(face, cursor + i, id)?)?.to_array());
            } else {
                vertices.push(id);
            }
        }
        let first = u32::try_from(start).map_err(io::Error::other)?;
        let axis = super::triangulate::append(
            &surface.positions[start..],
            ccw,
            first,
            &mut surface.triangles,
            work,
        )?;
        if assigned.is_none() {
            surface
                .normals
                .resize(surface.positions.len(), axis.to_array());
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
