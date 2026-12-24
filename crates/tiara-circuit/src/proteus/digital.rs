//! One gate per row. The terminal spans are identical for installed and
//! TIARA-owned symbols. Check every pin before relying on that geometry.
use super::{GatePreview, Inspection, routing::Row};
use crate::schematic_document::{Point, Sheet};
use crate::schematic_file::{
    digital::{Device, GateModel, HighLowSwitch},
    digital_create,
};
use crate::symbol_library::SymbolLibrary;
use std::collections::BTreeSet;

pub(super) fn model(name: &str) -> Option<GateModel> {
    match name {
        "AND" => Some(GateModel::Sn7408),
        "OR" => Some(GateModel::Sn7432),
        "XOR" => Some(GateModel::Sn7486),
        _ => None,
    }
}

fn label<'a>(inspection: &'a Inspection<'_>, gate: &GatePreview, i: usize) -> Option<&'a str> {
    let net = gate.nets[i];
    inspection
        .devices
        .iter()
        .find(|d| matches!(&d.pins[..],[pin] if pin.net == Some(net)))
        .map(|d| d.reference)
}

fn labels(inspection: &Inspection<'_>, gate: &GatePreview) -> [String; 4] {
    let name = inspection.devices[gate.device].reference;
    let endpoint = |i, suffix| {
        label(inspection, gate, i)
            .filter(|s| !s.is_empty())
            .map_or_else(|| format!("{name}_{suffix}"), str::to_owned)
    };
    [
        name.to_owned(),
        endpoint(0, "D0"),
        endpoint(1, "D1"),
        endpoint(2, "Q"),
    ]
}

pub(super) fn resolve(inspection: &mut Inspection<'_>) {
    let mut names = BTreeSet::new();
    for gate in &inspection.gates {
        if labels(inspection, gate).iter().any(|name| {
            name.is_empty()
                || name.len() > 256
                || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                || !names.insert(name.to_ascii_uppercase())
        }) {
            inspection
                .issues
                .push("Digital references must be unique and use letters, digits or underscores");
            return;
        }
    }
    for d in &mut inspection.devices {
        d.model = match d.device {
            "LOGICSTATE" => Ok("High/low switch"),
            "LOGICPROBE" => Ok("Logic indicator"),
            name => model(name)
                .and_then(GateModel::part_number)
                .ok_or("Unsupported gate"),
        };
    }
}

pub(super) fn route(
    sheet: &mut Sheet,
    symbols: &mut SymbolLibrary,
    inspection: &Inspection<'_>,
    rows: &mut [Row],
) -> Result<(), String> {
    for (index, gate) in inspection.gates.iter().enumerate() {
        let y = 10 + 16 * i32::try_from(index).map_err(|_| "Too many gates")?;
        let name = inspection.devices[gate.device].device;
        let gate_model = model(name).ok_or("Unsupported gate")?;
        let names = labels(inspection, gate);
        let mut place =
            |device, i: usize, at, pins: &[(&str, Point, usize)]| -> Result<(), String> {
                let id = digital_create::place(sheet, symbols, device, &names[i], at)
                    .map_err(|e| e.to_string())?;
                let actual = sheet
                    .document()
                    .parts()
                    .last()
                    .ok_or("Missing digital component")?
                    .pin_places();
                if actual.len() != pins.len() {
                    return Err(format!("{} has an unexpected pin count", names[i]));
                }
                for &(pin, point, net) in pins {
                    if !actual.iter().any(|&(n, p)| n == pin && p == point) {
                        return Err(format!("{} has incompatible pin {pin}", names[i]));
                    }
                    let row = &mut rows[gate.nets[net]];
                    row.pins.insert((id, pin.to_owned()));
                    row.points.push(point);
                }
                Ok(())
            };
        place(
            Device::Gate(gate_model),
            0,
            Point::new(22, y),
            &[
                ("0", Point::new(22, y + 1), 0),
                ("1", Point::new(22, y + 3), 1),
                ("2", Point::new(28, y + 2), 2),
            ],
        )?;
        for (i, dy) in [(0, -2), (1, 6)] {
            place(
                Device::HighLowSwitch(HighLowSwitch {
                    high: gate.inputs[i],
                    high_volts: 5.,
                    low_volts: 0.,
                }),
                i + 1,
                Point::new(4, y + dy - 1),
                &[("3", Point::new(10, y + dy), i)],
            )?;
        }
        let probe = Point::new(38, y - 1);

        place(
            Device::LogicIndicator2 { option: false },
            3,
            probe,
            &[("1", probe, 2)],
        )?;
        // Rows are stably sorted by x before they are emitted. Keep each bend in routing order.
        for (i, dy, entrance) in [(0, -2, 1), (1, 6, 3)] {
            rows[gate.nets[i]]
                .points
                .extend([Point::new(16, y + dy), Point::new(16, y + entrance)]);
        }
        rows[gate.nets[2]]
            .points
            .insert(1, Point::new(probe.x, y + 2));
    }
    Ok(())
}
