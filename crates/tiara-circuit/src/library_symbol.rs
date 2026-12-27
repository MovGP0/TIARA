//! Validate embedded library geometry before using it as a source of electrical pins.
use crate::ddb_device::Facing;
use crate::device_catalogue::Symbol;
use crate::schematic_document::{Document, Part, Pin, Point};
use crate::symbol_library::SymbolDrawing;
use std::collections::{BTreeMap, BTreeSet};
pub use tiara_parts::drawing::Drawing;

/// Embedded library metadata alone determines whether a component is a net marker.
#[must_use]
pub fn embedded(part: &Part) -> Option<&Drawing> {
    match &part.catalogue.as_ref()?.symbol {
        Symbol::Library { drawing, .. } => drawing.as_deref(),
        _ => None,
    }
}

#[must_use]
pub fn supplies(part: &Part) -> &[tiara_parts::Terminal] {
    embedded(part).map_or(&[], |body| body.supplies.as_slice())
}

#[must_use]
pub fn power_marker(part: &Part) -> bool {
    embedded(part).is_some_and(|body| body.power.is_some())
}

/// Power flags assert a driver. Only power inputs label a scalar net.
#[must_use]
pub fn power_label(part: &Part) -> Option<(tiara_parts::drawing::PowerScope, &str)> {
    let body = embedded(part)?;
    let scope = body.power?;
    let name = part.value.as_str();
    (matches!(body.pins.as_slice(), [p] if p.electrical == "power_in")
        && !name.is_empty()
        && name == name.trim()
        && !name.contains("${")
        && !name.chars().any(char::is_control))
    .then_some((scope, name))
}

#[must_use]
pub fn power_ground(part: &Part) -> bool {
    matches!(
        power_label(part),
        Some((tiara_parts::drawing::PowerScope::Global, "GND" | "0"))
    )
}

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
    let grid = body.grid_nm;
    let applies = |u, s| (u == 0 || u == *unit) && (s == 0 || s == body.style);
    if !body.valid_connections()
        || !body.valid_package(*unit)
        || *unit == 0
        || body.style == 0
        || body.style_name.trim().is_empty()
        || body.pins.len() + body.supplies.len() != numbers.len()
        || numbers.len() != pin_names.len()
        || body
            .artwork
            .graphics
            .iter()
            .any(|g| !applies(g.unit, g.style))
    {
        return None;
    }
    let common = body.has_common_pad();
    let mut seen = BTreeSet::new();
    for (i, pin) in body.pins.iter().chain(&body.supplies).enumerate() {
        if !applies(pin.unit, pin.style)
            || pin.length_nm < 0
            || pin.number != numbers[i]
            || pin.name != pin_names[i]
            || pin.number.trim().is_empty()
            || pin.number.chars().count() > 128
            || pin.number.chars().any(char::is_control)
            || (!common && !seen.insert(&pin.number))
        {
            return None;
        }
    }
    body.pins
        .iter()
        .map(|pin| {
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

/// Every unit on one sheet must agree on its package definition. The package
/// survives removal of the first unit and is independent of editable labels.
#[must_use]
pub fn valid_packages(document: &Document) -> bool {
    let mut groups = BTreeMap::new();
    let mut units = BTreeSet::new();
    for part in document.parts() {
        let Some(identity) = &part.catalogue else {
            continue;
        };
        let Symbol::Library {
            unit,
            drawing: Some(body),
            ..
        } = &identity.symbol
        else {
            continue;
        };
        let Some(package) = &body.package else {
            continue;
        };
        let key = package.instance;
        let definition = (
            &identity.catalogue,
            &identity.category,
            &identity.name,
            &identity.maker,
            &package.bonds,
        );
        if key == 0
            || key > part.id.number()
            || !units.insert((key, *unit))
            || *groups.entry(key).or_insert(definition) != definition
        {
            return false;
        }
    }
    true
}

pub(crate) fn package_mut(part: &mut Part) -> Option<&mut tiara_parts::drawing::Package> {
    let Symbol::Library {
        drawing: Some(body),
        ..
    } = &mut part.catalogue.as_mut()?.symbol
    else {
        return None;
    };
    body.package.as_mut()
}

/// Check both the saved connection points and the catalogue's terminal order.
/// Legacy library symbols keep their original automatically assigned offsets.
#[must_use]
pub fn valid(document: &Document) -> bool {
    valid_packages(document)
        && document.parts().iter().all(|part| {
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
