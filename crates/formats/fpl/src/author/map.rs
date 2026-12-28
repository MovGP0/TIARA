//! Project unplaced footprint pads into the verified FPL layer vocabulary.
//!
//! This operates on the physical model only. Callers with a source drawing
//! must also report any artwork or rules not present in the projection.
use super::{Land, MAX_MM, Package};
use crate::invalid;
use std::{
    collections::BTreeSet,
    io::{self, Result},
};
use tiara_parts::{Footprint, Pad};

mod faces;
mod overlap;
#[cfg(test)]
mod tests;

type Warnings = BTreeSet<&'static str>;

fn bounded(point: [f64; 2]) -> bool {
    point.into_iter().all(|v| (-MAX_MM..=MAX_MM).contains(&v))
}

fn positive(size: [f64; 2]) -> bool {
    bounded(size) && size.iter().all(|&d| d > 0.0)
}

fn land(pad: &Pad, warnings: &mut Warnings) -> Result<Land> {
    if !bounded(pad.position_mm) || !(-360_000.0..=360_000.0).contains(&pad.angle) {
        return Err(invalid("Invalid or out-of-range position or rotation"));
    }
    let drill_mm = match pad.kind.as_str() {
        "thru_hole" => {
            let hole = pad
                .drill_mm
                .ok_or_else(|| invalid("Missing through-hole drill"))?;
            if !positive(hole) || (hole[0] - hole[1]).abs() > 0.0 {
                return Err(invalid("FPL requires a positive circular bore, not a slot"));
            }
            Some(hole[0])
        }
        "smd" if pad.drill_mm.is_none() && pad.offset_mm.iter().all(|v| *v == 0.0) => None,
        "smd" => {
            return Err(invalid(
                "FPL surface pads cannot have drills or independent offsets",
            ));
        }
        _ => {
            return Err(invalid(
                "Only plated through-hole and surface-mount electrical pads can be exported",
            ));
        }
    };
    Ok(Land {
        number: pad.number.clone(),
        at_mm: pad.position_mm,
        drill_mm,
        layers: faces::map(pad, drill_mm.is_some(), warnings)?,
    })
}

fn check_name(s: &str) -> bool {
    !s.is_empty() && s.trim() == s && !s.contains(char::is_control)
}

/// Prepare an FPL package and a deduplicated list of losses for the
/// caller's confirmation dialog. Positions and offsets remain in mm.
///
/// # Errors
/// Rejects unrepresentable or ambiguous copper, unsupported bores, duplicate
/// pad identities and shorts introduced by the native coordinate precision.
pub fn convert(footprint: &Footprint) -> Result<(Package, Vec<String>)> {
    if footprint.layer != "F.Cu" {
        return Err(invalid("Select an unplaced front-side library footprint"));
    }
    if !check_name(&footprint.name)
        || footprint.name.encode_utf16().count() > 255
        || footprint.description.encode_utf16().count() > 4096
        || footprint
            .description
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    {
        return Err(invalid("Invalid FPL footprint name or description"));
    }
    if !(1..=4096).contains(&footprint.pads.len()) {
        return Err(invalid("FPL export requires 1 to 4096 electrical pads"));
    }
    let mut warnings = Warnings::new();
    warnings.insert("The FPL stores single-precision mil dimensions. Coordinates and sizes may round by up to 0.001 mil.");
    if !footprint.fields.is_empty() {
        warnings.insert("KiCad text fields, including reference and value labels, are not stored.");
    }
    if !footprint.tags.is_empty() {
        warnings.insert("KiCad footprint tags are not stored. Choose an FPL group separately.");
    }
    if !footprint.models.is_empty() {
        warnings.insert("3D models and their placement are not stored in the FPL.");
    }
    let mut numbers = BTreeSet::new();
    let mut pads = Vec::with_capacity(footprint.pads.len());
    for (index, pad) in footprint.pads.iter().enumerate() {
        if !check_name(&pad.number) || pad.number.encode_utf16().count() > 64 {
            return Err(invalid(&format!(
                "Pad {} needs a nonempty terminal number of at most 64 characters",
                index + 1
            )));
        }
        if !numbers.insert(pad.number.to_lowercase()) {
            return Err(invalid(&format!(
                "Duplicate pad number {}. Each FPL terminal needs a unique number.",
                pad.number
            )));
        }
        pads.push(
            land(pad, &mut warnings)
                .map_err(|why| io::Error::new(why.kind(), format!("Pad {}: {why}", pad.number)))?,
        );
    }
    check_clearance(&pads)?;
    let package = Package {
        name: footprint.name.clone(),
        description: footprint.description.clone(),
        pads,
    };
    Ok((package, warnings.into_iter().map(str::to_owned).collect()))
}

pub(super) fn check_clearance(pads: &[Land]) -> Result<()> {
    overlap::check(pads)
}
