//! Resolve physical pad identities before offering any component for placement.
use super::{Land, Layout, MAX_SHAPES, Package};
use std::collections::{BTreeMap, BTreeSet};
use tiara_circuit::pcb::Board;
use tiara_parts::{Footprint, Pad};

#[cfg(test)]
mod tests;

impl Layout {
    /// Build an unplaced board using the standalone footprint for each package.
    ///
    /// The caller resolves the complete library identifier. All numbered lands
    /// on the package, including loose contacts, must match the projection.
    /// Repeated physical lands with the same number share the same assignment.
    ///
    /// # Errors
    /// Refuses missing, ambiguous or extraneous pad assignments and unsupported
    /// geometry. The result contains electrical lands and holes only.
    pub fn from_board(
        board: &Board,
        width: f64,
        height: f64,
        mut lookup: impl FnMut(&str) -> Result<Footprint, String>,
    ) -> Result<Self, String> {
        if board.parts.is_empty() {
            return Err("There are no physical PCB components to place.".into());
        }
        let connections = assignments(board)?;
        let mut parts = Vec::with_capacity(board.parts.len());
        let mut references = BTreeSet::new();
        let mut available = MAX_SHAPES;
        for part in &board.parts {
            let reference = part.reference.as_str();
            if !references.insert(reference.to_ascii_uppercase()) {
                return Err(format!("Duplicate PCB reference {reference}."));
            }
            let context = |why: String| format!("{reference} ({}): {why}", part.footprint);
            let footprint = lookup(&part.footprint).map_err(context)?;
            available = available
                .checked_sub(footprint.pads.len())
                .ok_or_else(|| context("Too many physical lands for the PCB editor.".into()))?;
            let pads = lands(part, footprint, &connections).map_err(context)?;
            parts.push(Package {
                reference: reference.to_owned(),
                value: part.value.clone(),
                footprint: part.footprint.clone(),
                fpl: None,
                at: None,
                rotation: 0,
                pads,
                graphics: Vec::new(),
            });
        }
        let layout = Self {
            width,
            height,
            rules: super::Rules::default(),
            parts,
            tracks: Vec::new(),
            legends: Vec::new(),
        };
        layout.validate()?;
        Ok(layout)
    }
}

type Connections<'a> = BTreeMap<(&'a str, &'a str), Option<&'a str>>;

pub(super) fn assignments(board: &Board) -> Result<Connections<'_>, String> {
    let mut connections = BTreeMap::new();
    for part in &board.parts {
        if part.pads.len() > MAX_SHAPES - connections.len() {
            return Err("Too many physical pads for the PCB editor.".into());
        }
        if part.pads.is_empty() {
            return Err(format!(
                "{} has no verified physical pad mapping.",
                part.reference
            ));
        }
        for number in &part.pads {
            let key = (part.reference.as_str(), number.as_str());
            if number.is_empty()
                || number.trim() != number
                || number.chars().any(char::is_control)
                || connections.insert(key, None).is_some()
            {
                return Err(format!(
                    "{} has an invalid or repeated projected pad {number:?}.",
                    part.reference
                ));
            }
        }
    }
    let mut nets = BTreeSet::new();
    for net in &board.nets {
        if !super::name(&net.name) || net.pads.is_empty() || !nets.insert(net.name.as_str()) {
            return Err(format!("Empty or duplicate PCB net {:?}.", net.name));
        }
        for pad in &net.pads {
            let key = (pad.reference.as_str(), pad.number.as_str());
            let Some(slot) = connections.get_mut(&key) else {
                return Err(format!(
                    "Net {} refers to unknown pad {}.{}.",
                    net.name, pad.reference, pad.number
                ));
            };
            if slot.replace(net.name.as_str()).is_some() {
                return Err(format!(
                    "Pad {}.{} is assigned more than once.",
                    pad.reference, pad.number
                ));
            }
        }
    }
    Ok(connections)
}

pub(super) fn lands(
    part: &tiara_circuit::pcb::Component,
    footprint: Footprint,
    connections: &Connections<'_>,
) -> Result<Vec<Land>, String> {
    let entry = part
        .footprint
        .split_once(':')
        .map_or(part.footprint.as_str(), |(_, name)| name);
    if entry.is_empty() || (footprint.name != part.footprint && footprint.name != entry) {
        return Err(format!(
            "Lookup returned a different footprint {:?}.",
            footprint.name
        ));
    }
    if footprint.layer != "F.Cu" {
        return Err("Choose a front-side footprint on F.Cu.".into());
    }
    let mut missing: BTreeSet<_> = part.pads.iter().map(String::as_str).collect();
    let mut pads = Vec::with_capacity(footprint.pads.len());
    for pad in footprint.pads {
        let number = pad.number.as_str();
        let net = if pad.kind == "np_thru_hole" {
            if !number.is_empty() {
                return Err(format!(
                    "Non-plated hole {number} cannot establish an electrical pad mapping."
                ));
            }
            None
        } else {
            let Some(&net) = connections.get(&(part.reference.as_str(), number)) else {
                return Err(format!(
                    "Footprint pad {number:?} has no verified schematic contact."
                ));
            };
            missing.remove(number);
            net.map(str::to_owned)
        };
        pads.push(land(pad, net)?);
    }
    if let Some(number) = missing.first() {
        return Err(format!("The footprint is missing physical pad {number}."));
    }
    Ok(pads)
}

pub(super) fn land(pad: Pad, net: Option<String>) -> Result<Land, String> {
    let number = &pad.number;
    let stack = super::fpl::stack(&pad)?;
    if pad.has_shape_overrides && stack.is_none() || pad.offset_mm.iter().any(|&v| v != 0.0) {
        return Err(format!(
            "Pad {number:?} has a shape override or copper offset."
        ));
    }
    if !matches!(pad.kind.as_str(), "thru_hole" | "np_thru_hole" | "smd")
        || !matches!(pad.shape.as_str(), "circle" | "oval" | "rect" | "roundrect")
    {
        return Err(format!(
            "Unsupported pad {number:?}: {} {}.",
            pad.kind, pad.shape
        ));
    }
    if (pad.shape == "roundrect") != pad.corner_radius_mm.is_some() {
        return Err(format!("Pad {number:?} has an unresolved corner radius."));
    }
    // A standalone footprint has no board rotation. Its pad angles are
    // counterclockwise, while the editor uses clockwise screen rotations.
    Ok(Land {
        number: pad.number,
        at: pad.position_mm,
        size: pad.size_mm,
        angle: -pad.angle,
        kind: pad.kind,
        shape: pad.shape,
        drill: pad.drill_mm,
        radius: pad.corner_radius_mm,
        layers: pad.layers,
        stack,
        net,
    })
}
