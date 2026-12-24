//! Check data the kernel could otherwise silently default or partially import.
use crate::{Entity, Id, Record, Value, invalid};
use golf_step::StepData;
use std::collections::{BTreeMap, BTreeSet};
use std::io;

pub(super) fn model(data: &StepData) -> io::Result<usize> {
    let mut solids = BTreeSet::new();
    let mut contexts = BTreeSet::new();
    for entity in data.entities() {
        for record in &entity.records {
            match record.name.as_str() {
                "ADVANCED_BREP_SHAPE_REPRESENTATION" | "SHAPE_REPRESENTATION" => {
                    let context = record.reference(2).map_err(io::Error::other)?;
                    if contexts.insert(context) {
                        check_units(data, context)?;
                    }
                    for id in record.references(1).map_err(io::Error::other)? {
                        if data.get(id).is_some_and(|e| e.is("MANIFOLD_SOLID_BREP"))
                            && !solids.insert(id)
                        {
                            return Err(invalid("Ambiguous STEP solid placement"));
                        }
                    }
                }
                "MAPPED_ITEM"
                | "TRIANGULATED_FACE_SET"
                | "TESSELLATED_SHELL"
                | "FACETED_BREP"
                | "BREP_WITH_VOIDS"
                | "SHELL_BASED_SURFACE_MODEL"
                | "GEOMETRICALLY_BOUNDED_SURFACE_SHAPE_REPRESENTATION"
                | "FACE_BASED_SURFACE_MODEL"
                | "CSG_SOLID"
                | "BOOLEAN_RESULT" => {
                    return Err(io::Error::new(
                        io::ErrorKind::Unsupported,
                        format!("Unsupported STEP geometry {}", record.name),
                    ));
                }
                _ => {}
            }
        }
    }
    if solids.is_empty() || solids.len() != data.all("MANIFOLD_SOLID_BREP").len() {
        return Err(invalid(
            "Expected STEP manifold solids with explicit shape representations",
        ));
    }
    assembly(data)?;
    super::shell::validate(data, solids)
}

fn check_units(data: &StepData, context: Id) -> io::Result<()> {
    let units = data
        .record(context, "GLOBAL_UNIT_ASSIGNED_CONTEXT")
        .and_then(|r| r.references(0))
        .map_err(io::Error::other)?;
    let mut lengths = units
        .into_iter()
        .filter_map(|id| data.get(id))
        .filter(|e| e.is("LENGTH_UNIT"));
    if !lengths
        .next()
        .is_some_and(|unit| length_unit(data, unit, 0))
        || lengths.next().is_some()
    {
        return Err(invalid(
            "Missing, unsupported or ambiguous STEP length unit",
        ));
    }
    Ok(())
}

fn length_unit(data: &StepData, unit: &Entity, depth: usize) -> bool {
    if depth > 8 || !unit.is("LENGTH_UNIT") {
        return false;
    }
    if let Some(si) = unit.record("SI_UNIT") {
        return si.enumeration(1).ok() == Some("METRE")
            && (si.params.first() == Some(&Value::Null)
                || matches!(
                    si.enumeration(0),
                    Ok("KILO" | "HECTO" | "DECA" | "DECI" | "CENTI" | "MILLI" | "MICRO" | "NANO")
                ));
    }
    let Some(measure) = unit
        .record("CONVERSION_BASED_UNIT")
        .and_then(|r| r.reference(1).ok())
        .and_then(|id| data.get(id))
    else {
        return false;
    };
    measure.records.iter().any(|r| {
        r.name.ends_with("MEASURE_WITH_UNIT")
            && r.real(0).is_ok_and(|n| n.is_finite() && n > 0.0)
            && r.reference(1)
                .ok()
                .and_then(|id| data.get(id))
                .is_some_and(|u| length_unit(data, u, depth + 1))
    })
}

// Count occurrences, not distinct products. Even an acyclic graph can expand
// exponentially if each subassembly references the following one twice.
fn assembly(data: &StepData) -> io::Result<()> {
    let mut children = BTreeMap::<Id, Vec<Id>>::new();
    let mut used = BTreeSet::new();
    let mut placements = BTreeSet::new();
    for e in data.all("CONTEXT_DEPENDENT_SHAPE_REPRESENTATION") {
        let link = data
            .record(e.id, "CONTEXT_DEPENDENT_SHAPE_REPRESENTATION")
            .map_err(io::Error::other)?;
        let occurrence = link
            .reference(1)
            .and_then(|id| data.record(id, "PRODUCT_DEFINITION_SHAPE"))
            .and_then(|r| r.reference(2))
            .map_err(io::Error::other)?;
        if !placements.insert(occurrence) {
            return Err(invalid("Duplicate STEP occurrence placement"));
        }
    }
    let occurrences = data.all("NEXT_ASSEMBLY_USAGE_OCCURRENCE");
    if occurrences.len() > 512 {
        return Err(invalid("Excessive STEP occurrence count"));
    }
    for e in occurrences {
        let r = data
            .record(e.id, "NEXT_ASSEMBLY_USAGE_OCCURRENCE")
            .map_err(io::Error::other)?;
        let (parent, child) = products(r).map_err(io::Error::other)?;
        data.record(parent, "PRODUCT_DEFINITION")
            .map_err(io::Error::other)?;
        data.record(child, "PRODUCT_DEFINITION")
            .map_err(io::Error::other)?;
        if !placements.contains(&e.id) {
            return Err(invalid("Missing STEP occurrence placement"));
        }
        children.entry(parent).or_default().push(child);
        used.insert(child);
    }
    let mut pending: Vec<_> = children
        .keys()
        .filter(|id| !used.contains(id))
        .map(|&id| (id, 0))
        .collect();
    let mut visited = BTreeSet::new();
    let mut count = 0;
    while let Some((id, depth)) = pending.pop() {
        count += 1;
        visited.insert(id);
        if count > 512 || depth > 32 {
            return Err(invalid("Cyclic or excessive STEP assembly"));
        }
        if let Some(ids) = children.get(&id) {
            pending.extend(ids.iter().map(|&child| (child, depth + 1)));
        }
    }
    if !used.is_subset(&visited) {
        return Err(invalid("Cyclic STEP assembly"));
    }
    Ok(())
}

fn products(r: &Record) -> Result<(Id, Id), golf_step::DecodeError> {
    Ok((r.reference(3)?, r.reference(4)?))
}
