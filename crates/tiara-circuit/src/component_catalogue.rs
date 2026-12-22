//! Native fallback symbols in the installed `clcf.cat` component catalogue.
//!
//! `FUN_01d77520` and `FUN_01d77ad0` read the V3 header and fixed tables.
//! `FUN_01d3c8a0` widens the on-disk 0xb8 component to 0xbc in memory.
//! `FUN_01cfae00` reads terminals; `FUN_01cfb4e0` reads drawing deltas
//! and labels. These offsets describe the disk record, before widening.
//! Installation data stays outside the repository.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::Path;

use crate::ddb_device::{Figure, Place, UNITS_PER_SQUARE};
use crate::ddb_graphics::Text;
use crate::schematic_document::{Pin, Point};
use crate::symbol_library::SymbolDrawing;

const HEADER: &[u8] = b" - TINA Component Library & Catalogue File V3 -\x1a\0";
const MAX_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct Definition {
    /// A literal catalogue name, or the code when the name needs localization.
    pub name: String,
    /// None when geometry needs a layout that this reader cannot represent.
    pub drawing: Option<SymbolDrawing>,
}

/// Reads an external component catalogue with bounded allocation.
///
/// # Errors
/// Refuses missing files, oversized data, invalid headers and table bounds.
pub fn read(path: &Path) -> Result<BTreeMap<u16, Definition>, &'static str> {
    let file = std::fs::File::open(path).map_err(|_| "Component catalogue unavailable.")?;
    let mut bytes = Vec::new();
    file.take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Component catalogue read failed.")?;
    if u64::try_from(bytes.len()).map_err(|_| "Component catalogue too large.")? > MAX_BYTES {
        return Err("Component catalogue too large.");
    }
    decode(&bytes)
}

/// Decodes catalogue records. Unsupported individual drawings stay unavailable.
///
/// # Errors
/// Refuses malformed headers, truncated tables, invalid names and duplicate codes.
pub fn decode(bytes: &[u8]) -> Result<BTreeMap<u16, Definition>, &'static str> {
    if !bytes.starts_with(HEADER) {
        return Err("Component catalogue V3 header is invalid.");
    }
    let mut at = HEADER.len() + 14;
    let mut tables = Vec::new();
    for width in [95, 12, 4, 5, 5, 31, 21, 114, 184] {
        let count = number(bytes, at).ok_or("Component catalogue table count is missing.")?;
        at = at.checked_add(4).ok_or("Component catalogue overflow.")?;
        let length = usize::try_from(count)
            .ok()
            .and_then(|count| count.checked_mul(width))
            .ok_or("Component catalogue table is too large.")?;
        let end = at
            .checked_add(length)
            .ok_or("Component catalogue overflow.")?;
        tables.push(
            bytes
                .get(at..end)
                .ok_or("Component catalogue table is truncated.")?,
        );
        at = end;
    }
    let mut result = BTreeMap::new();
    for record in tables[8].as_chunks::<184>().0 {
        let code = word(record, 0).ok_or("Component code is missing.")?;
        let raw_name =
            short_string(&record[2..123], 120).ok_or("Component catalogue name is invalid.")?;
        let name = literal_name(raw_name).unwrap_or_else(|| code.to_string());
        let definition = Definition {
            name,
            drawing: drawing(record, tables[3], tables[4], tables[6]),
        };
        if result.insert(code, definition).is_some() {
            return Err("Component catalogue has duplicate codes.");
        }
    }
    Ok(result)
}

fn literal_name(bytes: &[u8]) -> Option<String> {
    let name = std::str::from_utf8(bytes).ok()?;
    if !name.is_ascii() || name.bytes().any(|byte| byte.is_ascii_control()) || name.starts_with(':')
    {
        return None;
    }
    // The literal part follows the slash. '$', '|', '#' and '@' begin
    // catalogue description and model metadata, not the part number.
    let name = name.split_once('/').map_or(name, |(_, name)| name);
    Some(name.split(['$', '|', '#', '@']).next()?.to_owned())
}

fn drawing(
    record: &[u8],
    terminals: &[u8],
    commands: &[u8],
    labels: &[u8],
) -> Option<SymbolDrawing> {
    let mut pins = Vec::new();
    for (index, terminal) in range(terminals, number(record, 0x92)?, record[0xb0], 5)?
        .as_chunks::<5>()
        .0
        .iter()
        .enumerate()
    {
        let at = point(terminal, 0)?;
        if terminal[4] > 1 || at.x % UNITS_PER_SQUARE != 0 || at.y % UNITS_PER_SQUARE != 0 {
            return None;
        }
        // The table stores position and axis, not a model pin name or role.
        pins.push(Pin::new(
            (index + 1).to_string(),
            Point::new(
                i32::from(at.x / UNITS_PER_SQUARE),
                i32::from(at.y / UNITS_PER_SQUARE),
            ),
        ));
    }
    let mut figures = Vec::new();
    let mut at = point(record, 0x81)?;
    for command in range(commands, number(record, 0x96)?, record[0xb1], 5)?
        .as_chunks::<5>()
        .0
    {
        let delta = point(command, 0)?;
        let next = Place {
            x: at.x.checked_add(delta.x)?,
            y: at.y.checked_add(delta.y)?,
        };
        if command[4] == 0 {
            figures.push(Figure::Line { from: at, to: next });
        }
        at = next;
    }
    for label in range(labels, number(record, 0xab)?, record[0xaf], 21)?
        .as_chunks::<21>()
        .0
    {
        if label[0] > 1 {
            return None;
        }
        let bytes = short_string(&label[5..], 15)?;
        let mut at = point(label, 1)?;
        let right = label[0] == 1;
        at.x = at.x.checked_add(if right { -2 } else { 2 })?;
        figures.push(Figure::Text(Text::catalogue(bytes.to_vec(), at, right)));
    }
    if figures.is_empty() {
        return None;
    }
    Some(SymbolDrawing {
        // U is TIARA's generic designator, not a decoded catalogue field.
        designator: "U".into(),
        figures,
        pins,
    })
}

fn range(table: &[u8], start: u32, count: u8, width: usize) -> Option<&[u8]> {
    if count == 0 {
        return Some(&[]);
    }
    let start = usize::try_from(start.checked_sub(1)?)
        .ok()?
        .checked_mul(width)?;
    let end = start.checked_add(usize::from(count).checked_mul(width)?)?;
    table.get(start..end)
}

fn short_string(bytes: &[u8], maximum: usize) -> Option<&[u8]> {
    let count = usize::from(*bytes.first()?);
    if count > maximum {
        return None;
    }
    bytes.get(1..1 + count)
}

fn word(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

fn number(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        bytes.get(at..at.checked_add(4)?)?.try_into().ok()?,
    ))
}

fn point(bytes: &[u8], at: usize) -> Option<Place> {
    Some(Place {
        x: i16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?),
        y: i16::from_le_bytes(bytes.get(at + 2..at + 4)?.try_into().ok()?),
    })
}

#[cfg(test)]
#[path = "component_catalogue_tests.rs"]
mod component_catalogue_tests;
