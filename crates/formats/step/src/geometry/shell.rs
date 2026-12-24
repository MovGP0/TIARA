use crate::{Id, invalid};
use golf_step::StepData;
use std::collections::{BTreeMap, BTreeSet};
use std::io;

pub(super) fn validate(data: &StepData, solids: BTreeSet<Id>) -> io::Result<usize> {
    let faces = data.all("ADVANCED_FACE").len();
    let edges = data.all("EDGE_CURVE").len();
    if faces > 8000 || edges > 40000 || solids.len() > 512 {
        return Err(invalid("STEP solid exceeds preview limits"));
    }
    let mut seen = BTreeSet::new();
    let mut edge_count = 0;
    let mut face_count = 0;
    for id in solids {
        let shell = data
            .record(id, "MANIFOLD_SOLID_BREP")
            .and_then(|r| r.reference(1))
            .and_then(|id| data.record(id, "CLOSED_SHELL"))
            .and_then(|r| r.references(1))
            .map_err(io::Error::other)?;
        let mut uses = BTreeMap::new();
        if shell.is_empty() {
            return Err(invalid("Empty STEP shell"));
        }
        for face in shell {
            face_count += 1;
            let bounds = data
                .record(face, "ADVANCED_FACE")
                .and_then(|r| r.references(1))
                .map_err(io::Error::other)?;
            if bounds.is_empty() || !seen.insert(face) {
                return Err(invalid("Empty or repeated STEP face"));
            }
            for bound in bounds {
                ring(data, bound, &mut uses, &mut seen)?;
            }
        }
        // Each closed-shell edge must have exactly one use in each direction.
        if uses.values().any(|&mask| mask != 3) {
            return Err(invalid("Open STEP shell"));
        }
        edge_count += uses.len();
    }
    if face_count != faces || edge_count != edges {
        return Err(invalid("Unaccounted STEP faces or edges"));
    }
    Ok(faces)
}

fn ring(
    data: &StepData,
    bound: Id,
    uses: &mut BTreeMap<Id, u8>,
    seen: &mut BTreeSet<Id>,
) -> io::Result<()> {
    let boundary = data
        .record(bound, "FACE_OUTER_BOUND")
        .or_else(|_| data.record(bound, "FACE_BOUND"))
        .map_err(io::Error::other)?;
    let forward = boundary.boolean(2).map_err(io::Error::other)?;
    let edges = boundary
        .reference(1)
        .and_then(|id| data.record(id, "EDGE_LOOP"))
        .and_then(|r| r.references(1))
        .map_err(io::Error::other)?;
    let mut first = None;
    let mut last = None;
    for id in edges {
        if !seen.insert(id) {
            return Err(invalid("Repeated STEP oriented edge"));
        }
        let oriented = data.record(id, "ORIENTED_EDGE").map_err(io::Error::other)?;
        let direction = oriented.boolean(4).map_err(io::Error::other)?;
        let edge = oriented.reference(3).map_err(io::Error::other)?;
        let record = data.record(edge, "EDGE_CURVE").map_err(io::Error::other)?;
        let start = record
            .reference(if direction { 1 } else { 2 })
            .map_err(io::Error::other)?;
        let end = record
            .reference(if direction { 2 } else { 1 })
            .map_err(io::Error::other)?;
        if last.is_some_and(|v| v != start) {
            return Err(invalid("Disconnected STEP boundary"));
        }
        first.get_or_insert(start);
        last = Some(end);
        let bit = if direction == forward { 1 } else { 2 };
        let mask = uses.entry(edge).or_default();
        if *mask & bit != 0 {
            return Err(invalid("Inconsistent STEP edge orientation"));
        }
        *mask |= bit;
    }
    if first.is_none() || first != last {
        return Err(invalid("Open STEP boundary"));
    }
    Ok(())
}
