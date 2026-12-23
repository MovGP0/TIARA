//! Validate embedded library geometry before using it as a source of electrical pins.
use crate::ddb_device::Facing;
use crate::device_catalogue::Symbol;
use crate::schematic_document::{Document, Pin, Point};
use crate::symbol_library::SymbolDrawing;
use std::collections::BTreeSet;
pub use tiara_parts::drawing::Drawing;

fn project(symbol: &Symbol) -> Option<Vec<Pin>> {
    let Symbol::Library {
        unit,
        drawing: Some(body),
        numbers,
        pin_names,
        ..
    } = symbol
    else {
        return None;
    };
    let grid = tiara_parts::drawing::grid_nm(&body.pins)?;
    let applies = |u, s| (u == 0 || u == *unit) && (s == 0 || s == body.style);
    if grid != body.grid_nm
        || *unit == 0
        || body.style == 0
        || body.style_name.trim().is_empty()
        || body.pins.len() != numbers.len()
        || body.pins.len() != pin_names.len()
        || body
            .artwork
            .graphics
            .iter()
            .any(|g| !applies(g.unit, g.style))
    {
        return None;
    }
    let mut seen = BTreeSet::new();
    body.pins
        .iter()
        .enumerate()
        .map(|(i, pin)| {
            if pin.hidden
                || !applies(pin.unit, pin.style)
                || pin.length_nm < 0
                || pin.number != numbers[i]
                || pin.name != pin_names[i]
                || pin.number.trim().is_empty()
                || pin.number.chars().count() > 128
                || pin.number.chars().any(char::is_control)
                || !seen.insert(&pin.number)
            {
                return None;
            }
            // Library coordinates grow upwards. The direction points towards the body,
            // whereas TIARA stores the direction away from it.
            let facing = match pin.angle {
                0 => Facing::Left,
                90 => Facing::Down,
                180 => Facing::Right,
                270 => Facing::Up,
                _ => return None,
            };
            let [x, y] = pin.position_nm;
            Some(Pin::new(pin.number.clone(), Point::new(x / grid, -(y / grid))).facing(facing))
        })
        .collect()
}

pub(crate) fn drawing(symbol: &Symbol) -> Option<SymbolDrawing> {
    Some(SymbolDrawing {
        designator: "U".into(),
        pins: project(symbol)?,
        figures: Vec::new(),
    })
}

/// Check both the saved connection points and the catalogue's terminal order.
/// Legacy library symbols keep their original automatically assigned offsets.
#[must_use]
pub fn valid(document: &Document) -> bool {
    document.parts().iter().all(|part| {
        if let Some(identity) = &part.catalogue
            && let Symbol::Library {
                drawing: Some(_),
                numbers,
                ..
            } = &identity.symbol
            && (identity.model_pins != *numbers
                || project(&identity.symbol).as_deref() != Some(&part.pins))
        {
            return false;
        }
        document.macro_body(part.id).is_none_or(valid)
    })
}
