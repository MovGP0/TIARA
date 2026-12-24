//! Match an explicitly supplied library against the inspected project.
//! The returned interface is for confirmation. No model body is executed.
use super::{Inspection, ModelGroup, ModelSource, ModelUnit, requirements::UNBOUND};
use std::collections::BTreeSet;
use tiara_format_spice_library::index::Declaration;

#[derive(Debug, PartialEq, Eq)]
pub struct ModelCandidate {
    pub name: String,
    pub family: String,
    pub line: usize,
    /// Ordered pairs of schematic role and declaration terminal.
    pub terminals: Vec<(String, String)>,
    pub positional: bool,
}

fn signature<'a>(
    unit: &'a ModelUnit<'_>,
    source: ModelSource<'_>,
) -> Result<(&'static str, Vec<&'a str>), String> {
    let (family, order) = match (source, unit.primitive.1) {
        (ModelSource::Spice { .. }, "SUBCKT") if unit.declared_order => {
            return Ok(("SUBCKT", unit.pins.iter().map(|p| p.role).collect()));
        }
        (ModelSource::Spice { .. }, "DIODE") => ("D", vec!["A", "K"]),
        (
            ModelSource::Proteus {
                kind: "BIPOLAR", ..
            },
            "NPN",
        ) => ("NPN", vec!["C", "B", "E"]),
        _ => return Err("No verified SPICE terminal order for this model type.".into()),
    };
    if unit.pins.len() != order.len()
        || !order
            .iter()
            .all(|role| unit.pins.iter().any(|p| p.role == *role))
        || (unit.declared_order && !unit.pins.iter().map(|p| p.role).eq(order.iter().copied()))
    {
        return Err(format!(
            "Expected {family} pins in {} order.",
            order.join(", ")
        ));
    }
    Ok((family, order))
}

fn expected<'a>(
    inspection: &'a Inspection<'_>,
    group: &'a ModelGroup<'_>,
) -> Result<(&'a str, &'static str, Vec<&'a str>), String> {
    let first = group.units.first().ok_or("Missing group members.")?;
    // A Proteus MODEL pair identifies a primitive, not a SPICE model.
    // For bipolar transistors require the exact device identifier as well.
    let target = match group.source {
        ModelSource::Spice { name, .. } => name,
        ModelSource::Proteus { .. } => inspection.devices[first.device].device,
    };
    let wanted = signature(first, group.source)?;
    for unit in &group.units {
        let d = &inspection.devices[unit.device];
        if d.model != Err(UNBOUND) {
            return Err(format!(
                "Check the unresolved terminals or reference on {}.",
                d.reference
            ));
        }
        if (matches!(group.source, ModelSource::Proteus { .. }) && d.device != target)
            || signature(unit, group.source)? != wanted
        {
            return Err("The group contains incompatible device names or terminal orders.".into());
        }
    }
    Ok((target, wanted.0, wanted.1))
}

/// Check all devices in one requirement against a unique public declaration.
///
/// Numeric subcircuit terminals identify positions only. The picker must show the proposed order before confirmation.
///
/// # Errors
/// Returns a diagnostic on conflicting nets, names, model kinds or terminals.
pub fn match_model(
    inspection: &Inspection<'_>,
    group: usize,
    index: &[Declaration],
) -> Result<ModelCandidate, String> {
    let group = inspection
        .requirements
        .get(group)
        .ok_or("Unknown model group.")?;
    let (name, family, roles) = expected(inspection, group)?;
    let mut hits = index.iter().filter(|d| d.name().eq_ignore_ascii_case(name));
    let entry = hits
        .next()
        .ok_or_else(|| format!("No public declaration named {name}."))?;
    if hits.next().is_some() {
        return Err(format!("Multiple public declarations named {name}."));
    }
    let (nodes, positional) = match entry {
        Declaration::Model { family: kind, .. }
            if family != "SUBCKT" && kind.eq_ignore_ascii_case(family) =>
        {
            (roles.iter().copied().map(str::to_owned).collect(), false)
        }
        Declaration::Subcircuit(s) if family == "SUBCKT" => {
            if s.nodes.len() != roles.len() || !s.optional.is_empty() {
                return Err(format!(
                    "Expected {} required terminals and no optional pins.",
                    roles.len()
                ));
            }
            let mut seen = BTreeSet::new();
            if s.nodes.iter().any(|n| !seen.insert(n.to_ascii_uppercase())) {
                return Err("Duplicate subcircuit terminal.".into());
            }
            let positional = s
                .nodes
                .iter()
                .all(|n| n.parse::<u32>().is_ok_and(|v| v > 0 && v.to_string() == *n));
            if !positional
                && !s
                    .nodes
                    .iter()
                    .zip(&roles)
                    .all(|(node, role)| node.eq_ignore_ascii_case(role))
            {
                return Err(format!(
                    "Expected SPICE terminals in {} order.",
                    roles.join(", ")
                ));
            }
            (s.nodes.clone(), positional)
        }
        Declaration::Unsupported { .. } => {
            return Err(format!(
                "Unsupported declaration for {name} on line {}.",
                entry.line()
            ));
        }
        _ => return Err(format!("Expected a {family} declaration for {name}.")),
    };
    Ok(ModelCandidate {
        name: entry.name().to_owned(),
        family: family.into(),
        line: entry.line(),
        positional,
        terminals: roles.into_iter().map(str::to_owned).zip(nodes).collect(),
    })
}
