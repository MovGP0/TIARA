//! One column per logic depth. Use a vertical trunk per signal in each gap,
//! with a separate horizontal lane below the parts for each longer connection.
use super::{
    LogicPart, Projection, digital, inspect,
    routing::{Row, finish},
};
use crate::{
    schematic_document::{Document, Point, Sheet},
    schematic_file::{
        digital::{Device, HighLowSwitch},
        digital_create, new_document,
    },
    symbol_library::SymbolLibrary,
};
use std::collections::{BTreeMap, BTreeSet};
use tiara_format_pdsprj::Schematic;

#[derive(Default)]
struct Signal {
    row: Row,
    gaps: BTreeMap<usize, Vec<Point>>,
}

fn place(
    sheet: &mut Sheet,
    symbols: &mut SymbolLibrary,
    signals: &mut [Signal],
    part: &LogicPart<'_>,
    kind: &str,
    at: Point,
) -> Result<(), String> {
    let stage = part.stage;
    let (device, pins) = match part.projection {
        Projection::Switch { net, high } => (
            Device::HighLowSwitch(HighLowSwitch {
                high,
                high_volts: 5.,
                low_volts: 0.,
            }),
            vec![("3", at.moved(6, 1), net, stage)],
        ),
        Projection::Gate {
            inputs: [a, b],
            output,
        } => (
            Device::Gate(digital::model(kind).ok_or("Unsupported gate")?),
            vec![
                ("0", at.moved(0, 1), a, stage - 1),
                ("1", at.moved(0, 3), b, stage - 1),
                ("2", at.moved(6, 2), output, stage),
            ],
        ),
        Projection::Indicator { net, .. } => (
            Device::LogicIndicator2 { option: false },
            vec![("1", at, net, stage - 1)],
        ),
    };
    let id =
        digital_create::place(sheet, symbols, device, &part.name, at).map_err(|e| e.to_string())?;
    let actual = sheet
        .document()
        .parts()
        .last()
        .filter(|p| p.id == id)
        .ok_or("Missing digital component")?
        .pin_places();
    if actual.len() != pins.len()
        || pins
            .iter()
            .any(|&(name, pos, _, _)| !actual.contains(&(name, pos)))
    {
        return Err(format!("{} has incompatible native pins", part.name));
    }
    for (name, pos, net, gap) in pins {
        let signal = &mut signals[net];
        signal.row.pins.insert((id, name.to_owned()));
        signal.gaps.entry(gap).or_default().push(pos);
    }
    Ok(())
}

fn connect(sheet: &mut Sheet, signal: &Signal, columns: &mut [i32], below: &mut i32, name: &str) {
    let mut bypass = Vec::new();
    let mut label = (!name.is_empty()).then(|| (name.to_owned(), true));
    for (&gap, pins) in &signal.gaps {
        let x = columns[gap] + 10;
        columns[gap] += 2;
        let mut ys = BTreeSet::new();
        for &pos in pins {
            sheet.load_wire(&[pos, Point::new(x, pos.y)], label.take());
            ys.insert(pos.y);
        }
        if signal.gaps.len() > 1 {
            ys.insert(*below);
            bypass.push(Point::new(x, *below));
        }
        if ys.len() > 1 {
            sheet.load_wire(
                &ys.into_iter().map(|y| Point::new(x, y)).collect::<Vec<_>>(),
                None,
            );
        }
    }
    if bypass.len() > 1 {
        sheet.load_wire(&bypass, None);
        *below += 2;
    }
}

/// Make a separate editable logic circuit, replacing grounded LEDs with
/// digital indicators. Call only when the user requests this substitution.
///
/// # Errors
/// Returns an error for unverified devices, feedback, unsupported terminals,
/// changed connectivity or an unrepresentable native drawing.
pub fn to_logic_drawing(
    source: &Schematic,
    symbols: &mut SymbolLibrary,
) -> Result<Document, String> {
    let report = inspect(source).map_err(|e| e.to_string())?;
    let drawing = report.drawing.ok_or("No verified logic-only mapping")?;
    let mut sheet = Sheet::holding(new_document().map_err(|e| e.to_string())?);
    let mut signals: Vec<_> = report.nets.iter().map(|_| Signal::default()).collect();
    let mut columns = vec![0; drawing.parts.len()];
    let mut counts = vec![0; drawing.parts.len()];
    for part in &drawing.parts {
        counts[part.stage] += 1;
    }
    let height = counts.iter().copied().max().ok_or("No devices")?;
    let mut x = 5;
    for (i, column) in columns.iter_mut().enumerate() {
        *column = x;
        // A gap can contain one output per device and two inputs per successor.
        x += 16 + 2 * (counts[i] + 2 * counts.get(i + 1).copied().unwrap_or(0));
    }
    let mut slots = vec![0; columns.len()];
    for part in &drawing.parts {
        let stage = part.stage;
        let dy = match part.projection {
            Projection::Gate { .. } => 0,
            Projection::Switch { .. } => 1,
            Projection::Indicator { .. } => 5,
        };
        let y = 6 + (height - counts[stage]) * 6 + slots[stage] * 12 + dy;
        slots[stage] += 1;
        place(
            &mut sheet,
            symbols,
            &mut signals,
            part,
            report.devices[part.device].device,
            Point::new(columns[stage], y),
        )?;
    }
    let mut below = height * 12 + 10;
    let mut rows = Vec::new();
    for (i, signal) in signals.into_iter().enumerate() {
        if i != drawing.ground {
            connect(
                &mut sheet,
                &signal,
                &mut columns,
                &mut below,
                report.nets[i],
            );
            rows.push(signal.row);
        }
    }
    finish(&sheet, &rows)
}
