//! Build a V1.0 wide footprint library or insert an independent footprint
//! immediately before the end marker.
//!
//! Existing records stay byte-for-byte
//! intact, including original group lists and unrecognized payloads.
use crate::{FootprintRecord, Library, Mapper, Record, invalid, wire};
use std::collections::BTreeSet;
use std::io::{self, Result};
use tiara_format_ports::ImportMapper;
use tiara_parts::CopperFace;

mod encode;
pub mod map;
#[cfg(test)]
mod tests;

/// One unlinked footprint. Its origin is (0, 0) in local millimetres.
#[derive(Clone, Debug)]
pub struct Package {
    pub name: String,
    pub description: String,
    pub pads: Vec<Land>,
}

/// A round drill makes a through pad. Surface pads instead have exactly
/// one outer copper face, whose centre determines the pad's position.
#[derive(Clone, Debug)]
pub struct Land {
    pub number: String,
    pub at_mm: [f64; 2],
    pub drill_mm: Option<f64>,
    /// Copper, mask and paste contours in the footprint axes. Offsets are
    /// relative to the pad position, never to the preceding layer.
    pub layers: Vec<CopperFace>,
}

fn record(tag: &str, subtype: u16, data: Vec<u8>) -> Record {
    Record {
        tag: tag.as_bytes().to_vec(),
        subtype,
        data,
    }
}

fn label(name: &str, limit: usize, field: &str) -> Result<()> {
    if name.is_empty()
        || name.trim() != name
        || name.chars().any(char::is_control)
        || name.encode_utf16().count() > limit
    {
        return Err(invalid(&format!(
            "Invalid FPL {field}: enter 1 to {limit} printable UTF-16 units without surrounding spaces"
        )));
    }
    Ok(())
}

const MM_PER_MIL: f64 = 0.0254;
const TOLERANCE_MM: f64 = MM_PER_MIL * 0.001;
const MAX_MM: f64 = 2_147.483_647;

// Every FPL scalar is binary32. Check the physical result again after the
// reader reconstructs rectangle widths and centres from the stored corners.
fn mil(mm: f64) -> Result<f32> {
    if !(-MAX_MM..=MAX_MM).contains(&mm) {
        return Err(invalid(
            "FPL dimension or coordinate outside ±2147.483647 mm",
        ));
    }
    #[allow(
        clippy::cast_possible_truncation,
        reason = "The native f32 conversion is checked immediately below"
    )]
    let stored = (mm / MM_PER_MIL) as f32;
    if f64::from(stored).mul_add(MM_PER_MIL, -mm).abs() > TOLERANCE_MM {
        return Err(invalid("Coordinate loses more than 0.001 mil in FPL"));
    }
    Ok(stored)
}

/// Start an empty wide-character library with a valid end marker.
///
/// # Errors
/// Returns an error for an empty, overlong or invalid library name.
pub fn new_library(name: &str) -> Result<Library> {
    label(name, 255, "library name")?;
    let mut fields = std::array::from_fn(|_| String::new());
    fields[0] = "TINA FootPrint Library".into();
    fields[1] = "V1.0".into();
    Ok(Library {
        preamble: 0,
        version: record("[FILE_VERSION]", 1, vec![]),
        fields,
        flags: 0,
        library: record("TFootPrintLibrary", 2, vec![]),
        name: name.into(),
        records: vec![record("[END_OF_FILE]", 0, vec![])],
    })
}

/// Return exact nonempty group names in first appearance order. The
/// underlying Delphi string lists can contain more than one group.
///
/// # Errors
/// Rejects libraries with unsupported or incomplete record framing.
pub fn groups(library: &Library) -> Result<Vec<String>> {
    Ok(groups_from_records(&library.footprints()?))
}

/// Read groups from previously parsed footprints, keeping their spelling and order.
#[must_use]
pub fn groups_from_records(records: &[FootprintRecord]) -> Vec<String> {
    let mut result = Vec::new();
    let mut seen = BTreeSet::new();
    for package in records {
        for name in package.entry.categories.split(['\r', '\n']) {
            if !name.is_empty() && seen.insert(name) {
                result.push(name.to_owned());
            }
        }
    }
    result
}

fn header(package: &Package, group: &str) -> Result<Record> {
    if package.description.encode_utf16().count() > 4096
        || package
            .description
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\r' | '\n' | '\t'))
    {
        return Err(invalid(
            "Invalid FPL description (maximum 4096 UTF-16 units)",
        ));
    }
    let mut data = Vec::new();
    wire::put_text(&mut data, &package.name, true)?;
    wire::put_text(&mut data, &format!("{group}\r\n"), true)?;
    wire::put_text(&mut data, &package.description, true)?;
    data.extend([0; 5]);
    wire::put_text(&mut data, "", true)?;
    // Local origin at zero and no external source or placement metadata.
    data.extend([0; 36]);
    Ok(record("TFootPrint", 2, data))
}

/// Append one complete footprint to a group, creating that group if needed.
/// Existing footprints are never renamed, rewritten or replaced.
///
/// # Errors
/// Rejects incompatible library layouts, duplicate names or pad numbers,
/// ambiguous geometry, and excessive precision loss before changing the library.
pub fn append(library: &mut Library, group: &str, package: &Package) -> Result<()> {
    label(group, 255, "group")?;
    label(&package.name, 255, "footprint name")?;
    if !(1..=4096).contains(&package.pads.len()) {
        return Err(invalid("An FPL footprint needs between 1 and 4096 pads"));
    }
    let key = package.name.to_lowercase();
    if library
        .footprints()?
        .iter()
        .any(|p| p.entry.name.trim().to_lowercase() == key)
    {
        return Err(invalid(
            "A footprint with that name already exists in this FPL library",
        ));
    }
    // Parse the new records separately to avoid copying or changing any
    // existing records on an unsuccessful conversion.
    let mut pending = new_library(&package.name)?;
    let end = pending
        .records
        .pop()
        .ok_or_else(|| invalid("Missing FPL end marker"))?;
    pending.records.push(header(package, group)?);
    let mut numbers = BTreeSet::new();
    for pad in &package.pads {
        label(&pad.number, 64, "pad number")?;
        if !numbers.insert(pad.number.to_lowercase()) {
            return Err(invalid(&format!("Duplicate FPL pad number {}", pad.number)));
        }
        encode::pad(pad, &mut pending.records)
            .map_err(|why| io::Error::new(why.kind(), format!("Pad {}: {why}", pad.number)))?;
    }
    map::check_clearance(&package.pads)?;
    if library.records.len() + pending.records.len() > 1_000_000 {
        return Err(invalid("Too many FPL records"));
    }
    pending.records.push(end);
    let parsed = pending.footprints()?;
    let [item] = parsed.as_slice() else {
        return Err(invalid("Unexpected FPL footprint count"));
    };
    let model = Mapper.to_model(item)?;
    encode::verify(package, &model, item)?;
    pending.records.pop();
    // Library::footprints checks that the original end marker occurs once
    // and is the last record. Keep it, even when appending to an empty file.
    let at = library.records.len() - 1;
    library.records.splice(at..at, pending.records);
    Ok(())
}
