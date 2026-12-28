//! Resolve coedge loops, then check the triangulator's coverage against
//! the outer boundary minus every hole. Never fill a failed hole with a fan.
use super::invalid;
use glam::{DAffine3, DVec3};
use openskp::{CoEdge, Definition, EntityId, Face, triangulate_face_3d};
use std::collections::BTreeMap;
use std::io::{self, Result};
use tiara_parts::mesh::Surface;

fn boundary(def: &Definition, edges: &[CoEdge]) -> Result<Vec<EntityId>> {
    if edges.len() < 3 {
        return Err(invalid("Incomplete SketchUp face boundary"));
    }
    let mut ids = Vec::with_capacity(edges.len());
    let mut last = None;
    for side in edges {
        let edge = def
            .edges
            .get(&side.edge_id)
            .ok_or_else(|| invalid("Missing SketchUp edge"))?;
        let (start, end) = match side.orientation {
            1 => (edge.v1_id, edge.v2_id),
            -1 => (edge.v2_id, edge.v1_id),
            _ => return Err(invalid("Invalid SketchUp edge direction")),
        };
        if start == end || last.is_some_and(|id| id != start) {
            return Err(invalid("Disconnected SketchUp loop"));
        }
        ids.push(start);
        last = Some(end);
    }
    if last != ids.first().copied() {
        return Err(invalid("Open SketchUp loop"));
    }
    Ok(ids)
}

// Twice the oriented area. Work relative to the first point so offsets
// far from the origin don't overwhelm a small face.
fn area_vector(ring: &[DVec3]) -> DVec3 {
    let origin = ring[0];
    ring.windows(2)
        .map(|p| (p[0] - origin).cross(p[1] - origin))
        .sum()
}

fn plane(face: &Face, rings: &[Vec<DVec3>], pose: DAffine3) -> Result<(DVec3, f64)> {
    let area = area_vector(&rings[0]);
    let mut normal = area
        .try_normalize()
        .ok_or_else(|| invalid("Degenerate SketchUp face"))?;
    if let Some(local) = face.normal {
        let inverse = pose.matrix3.inverse().transpose();
        let outward = (inverse * DVec3::from_array(local))
            .try_normalize()
            .ok_or_else(|| invalid("Invalid SketchUp face normal"))?;
        if normal.dot(outward) < 0.0 {
            normal = -normal;
        }
    } else if pose.matrix3.determinant().is_sign_negative() {
        normal = -normal;
    }
    let origin = rings[0][0];
    if rings
        .iter()
        .flatten()
        .any(|&v| (v - origin).dot(normal).abs() > 0.000_1)
    {
        return Err(invalid("Non-planar SketchUp face"));
    }
    let holes: f64 = rings[1..]
        .iter()
        .map(|ring| area_vector(ring).length())
        .sum();
    let expected = area.length() - holes;
    if expected <= 0.0 {
        return Err(invalid("Invalid SketchUp hole area"));
    }
    Ok((normal, expected))
}

pub(super) fn append(
    def: &Definition,
    face: &Face,
    pose: DAffine3,
    target: &mut Surface,
    remaining: &mut usize,
    work: &mut usize,
) -> Result<()> {
    let count: usize = face.loops.iter().map(Vec::len).sum();
    if !(3..=1024).contains(&count) {
        return Err(invalid("Missing or excessive SketchUp face vertices"));
    }
    *work = work
        .checked_sub(count * count)
        .ok_or_else(|| invalid("SketchUp polygon work limit exceeded"))?;
    let mut indices = BTreeMap::new();
    let mut rings = Vec::new();
    let mut loops = Vec::new();
    for edges in &face.loops {
        let ids = boundary(def, edges)?;
        let mut points = Vec::with_capacity(ids.len());
        for &id in &ids {
            let vertex = def
                .vertices
                .get(&id)
                .ok_or_else(|| invalid("Missing SketchUp vertex"))?;
            let point = pose.transform_point3(DVec3::new(vertex.x, vertex.y, vertex.z));
            if !point.is_finite() || point.abs().max_element() > 100_000.0 {
                return Err(invalid(
                    "Invalid SketchUp vertex or coordinates beyond 100000 mm",
                ));
            }
            let index = u32::try_from(target.positions.len()).map_err(io::Error::other)?;
            if indices.insert(id, index).is_some() {
                return Err(invalid("Repeated SketchUp loop vertex"));
            }
            target.positions.push(point.to_array());
            points.push(point);
        }
        rings.push(points);
        loops.push(ids);
    }
    let (normal, expected) = plane(face, &rings, pose)?;
    let local = (pose.matrix3.transpose() * normal)
        .try_normalize()
        .ok_or_else(|| invalid("Invalid local SketchUp normal"))?;
    let tris = triangulate_face_3d(&def.vertices, &loops, local.to_array());
    *remaining = remaining
        .checked_sub(tris.len())
        .ok_or_else(|| invalid("SketchUp triangle limit exceeded"))?;
    let index = |id| {
        indices
            .get(&id)
            .copied()
            .ok_or_else(|| invalid("Invalid SketchUp triangle index"))
    };
    let mut total = 0.0;
    for [a, b, c] in tris {
        let mut corners = [index(a)?, index(b)?, index(c)?];
        let [first, second, third] =
            corners.map(|i| DVec3::from_array(target.positions[i as usize]));
        let area = (second - first).cross(third - first).dot(normal);
        if area == 0.0 {
            return Err(invalid("Degenerate SketchUp triangle"));
        }
        if area < 0.0 {
            corners.swap(1, 2);
        }
        total += area.abs();
        target.triangles.push(corners);
    }
    if (expected - total).abs() > expected * 1e-7 {
        return Err(invalid(
            "Incomplete SketchUp face or invalid hole boundaries",
        ));
    }
    Ok(())
}
