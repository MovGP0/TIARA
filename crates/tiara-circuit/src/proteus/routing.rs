//! Place two-terminal devices on distinct columns. Each net has its own row.
//! Crossing a row is not a junction. Split the row only at intended contacts.
use super::{Device, inspect, native::nominal};
use crate::{
    netlist::nets,
    schematic_document::{Document, Id, Point, Sheet},
    schematic_file::{new_document, place_stock, validate_write},
    symbol_library::SymbolLibrary,
};
use std::collections::BTreeSet;
use tiara_format_pdsprj::Schematic;

#[derive(Default)]
pub(super) struct Row {
    pub(super) points: Vec<Point>,
    pub(super) pins: BTreeSet<(Id, String)>,
}

fn position(index: usize, ground: bool, rows: usize) -> Result<Point, String> {
    let x = i32::try_from(index).map_err(|_| "Too many components")?;
    let bottom = i32::try_from(rows).map_err(|_| "Too many nets")?;
    Ok(Point::new(
        8 + 12 * x,
        if ground { 14 + 3 * bottom } else { 6 },
    ))
}

fn place(
    sheet: &mut Sheet,
    symbols: &mut SymbolLibrary,
    rows: &mut [Row],
    index: usize,
    device: &Device<'_>,
) -> Result<(), String> {
    let kind = device
        .model
        .map_err(|why| format!("{}: {why}", device.reference))?;
    let ground = kind == "GND";
    let meter = kind == "Voltmeter";
    let at = position(index, ground, rows.len())?;
    let value = if ground || meter {
        ""
    } else {
        nominal(kind, device.value).ok_or("Missing nominal value")?
    };
    let id = place_stock(sheet, symbols, kind, at, value)
        .map_err(|e| format!("{}: {e}", device.reference))?;
    if !ground {
        sheet.rename(id, device.reference);
    }
    let part = sheet
        .document()
        .parts()
        .last()
        .filter(|p| p.id == id)
        .ok_or("Missing native component")?;
    let pins = part.pin_places();
    let fail = || format!("{}: incompatible native {kind} terminals", device.reference);
    if pins.len() != device.pins.len()
        || pins.first().is_none_or(|p| p.1 != at)
        || (meter && pins != [("+", at), ("-", at.moved(0, 5))])
        || (!ground && !meter && (pins[1].1 != at.moved(5, 0) || pins[0].0 == pins[1].0))
    {
        return Err(fail());
    }

    let mut leads = Vec::new();
    for contact in &device.pins {
        let &(name, point) = if ground {
            pins.first()
        } else {
            pins.iter().find(|p| p.0 == contact.name)
        }
        .ok_or_else(fail)?;
        let net = contact.net.ok_or_else(fail)?;
        let row = rows.get_mut(net).ok_or_else(fail)?;
        // The meter stands upright. Lead the top pin around its body so
        // that the two vertical drops never coincide.
        let top = meter && name == "+";
        let x = point.x + if top { 5 } else { 0 };
        let tap = Point::new(x, 12 + 3 * i32::try_from(net).map_err(|_| fail())?);
        row.points.push(tap);
        row.pins.insert((id, name.to_owned()));
        leads.push((point, tap, top));
    }
    for (point, tap, top) in leads {
        if top {
            sheet.load_wire(&[point, point.moved(0, -2), point.moved(5, -2), tap], None);
        } else {
            sheet.load_wire(&[point, tap], None);
        }
    }
    Ok(())
}

/// Create a separate native circuit only when every contact is resolved.
///
/// # Errors
/// Returns diagnostics for unsupported records, missing library symbols, wire
/// changes and fields that would not survive a native save.
pub fn to_native(source: &Schematic, symbols: &mut SymbolLibrary) -> Result<Document, String> {
    to_native_with_dc(source, symbols, &[])
}

/// Apply explicit, ordered generator assignments to a copy of the inspection.
///
/// The output voltage is relative to GND. A positive current flows
/// in the chosen direction. Inline contacts drive the entire joined net.
///
/// # Errors
/// Rejects missing or extra bindings, unsupported sources and every error
/// that would prevent a normal native conversion.
pub fn to_native_with_dc(
    source: &Schematic,
    symbols: &mut SymbolLibrary,
    drives: &[(usize, super::DcDrive)],
) -> Result<Document, String> {
    to_native_reviewed(source, symbols, drives, &[])
}

/// Convert confirmed source types and fixed wiper settings. Each setting is
/// the device index and resistance from pin 1 to 2 in basis points of total.
///
/// # Errors
/// Rejects endpoints, missing or mismatched assignments, and changes to net membership.
pub fn to_native_reviewed(
    source: &Schematic,
    symbols: &mut SymbolLibrary,
    drives: &[(usize, super::DcDrive)],
    settings: &[(usize, u16)],
) -> Result<Document, String> {
    let mut inspection = inspect(source).map_err(|e| e.to_string())?;
    super::generators::apply(&mut inspection, drives)?;
    if !inspection.issues.is_empty() {
        return Err(inspection.issues.join(". "));
    }
    let wipers = super::wiper::assignments(&inspection.wipers, settings)?;
    let mut sheet = Sheet::holding(new_document().map_err(|e| e.to_string())?);
    let mut rows: Vec<_> = inspection.nets.iter().map(|_| Row::default()).collect();
    if inspection.gates.is_empty() {
        let mut extra = inspection.devices.len();
        for (index, device) in inspection.devices.iter().enumerate() {
            if let Some(&(wiper, bps)) = wipers.get(&index) {
                let mut column = Some(index);
                wiper.resistors(bps, |arm| {
                    let x = column.take().unwrap_or_else(|| {
                        extra += 1;
                        extra - 1
                    });
                    place(&mut sheet, symbols, &mut rows, x, arm)
                })?;
                continue;
            }
            let Some(meter) = inspection.meters.get(&index) else {
                place(&mut sheet, symbols, &mut rows, index, device)?;
                continue;
            };
            let mut probe = Device {
                reference: &meter.name,
                ..device.clone()
            };
            place(&mut sheet, symbols, &mut rows, index, &probe)?;
            if let Some((name, load)) = &meter.shunt {
                probe.reference = name;
                probe.value = load;
                probe.model = Ok("R");
                for pin in &mut probe.pins {
                    pin.name = if pin.name == "+" { "1" } else { "2" };
                }
                place(&mut sheet, symbols, &mut rows, extra, &probe)?;
                extra += 1;
            }
        }
    } else {
        super::digital::route(&mut sheet, symbols, &inspection, &mut rows)?;
    }
    for (row, name) in rows.iter_mut().zip(inspection.nets) {
        row.points.sort_by_key(|p| p.x);
        sheet.load_wire(
            &row.points,
            (!name.is_empty()).then(|| (name.to_owned(), true)),
        );
    }
    finish(&sheet, &rows)
}

pub(super) fn finish(sheet: &Sheet, rows: &[Row]) -> Result<Document, String> {
    let actual = nets(sheet.document());
    if actual.len() != rows.len()
        || rows.iter().any(|row| {
            !actual.iter().any(|n| {
                n.pins.len() == row.pins.len() && n.pins.iter().all(|pin| row.pins.contains(pin))
            })
        })
    {
        return Err("Proteus terminal membership changed during conversion".into());
    }
    validate_write(sheet).map_err(|e| e.to_string())?;
    Ok(sheet.project_document())
}
