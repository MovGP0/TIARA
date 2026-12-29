//! Synthesize a sum of products as a wired, editable timing draft.
//! Every branch is an explicit wire endpoint. Rail crossings are not junctions.
use crate::{
    ddb_device::Facing::{Left, Right},
    schematic_document::{Document, Pin, Point, Rotation, Sheet},
    schematic_file::digital::{self, Device, GateModel, PulseSequence},
};

/// Build a timing circuit from a cover of cubes in A..E order.
///
/// Each character uses the input directly (1), inverted (0) or not at
/// all (-). Pulse sources count in binary with A most significant and
/// a microsecond per truth row.
///
/// # Errors
/// Rejects unsupported widths and malformed or oversized covers.
pub fn synthesize(variables: u8, cover: &[String]) -> Result<Document, &'static str> {
    if !(2..=5).contains(&variables) {
        return Err("Logic Design schematics require two to five variables.");
    }
    if cover.len() > 1 << variables
        || cover.iter().any(|cube| {
            cube.len() != usize::from(variables)
                || !cube.bytes().all(|bit| matches!(bit, b'0' | b'1' | b'-'))
        })
    {
        return Err("Invalid Logic Design product term.");
    }
    let mut layout = Layout::default();
    let mut rails = layout.inputs(variables, cover);
    let mut row = 10 + 7 * i32::from(variables);
    let output = if cover.is_empty() || cover.iter().any(|cube| cube.bytes().all(|b| b == b'-')) {
        let at = Point::new(6, row);
        layout.pulse(at, "Constant", vec![(0., !cover.is_empty())]);
        at
    } else {
        let mut products = Vec::new();
        for cube in cover {
            let mut taps = Vec::new();
            for (bit, pair) in cube.bytes().zip(&mut rails) {
                if bit == b'-' {
                    continue;
                }
                let rail = &mut pair[usize::from(bit == b'0')];
                let tap = Point::new(rail.x, row);
                layout.sheet.load_wire(&[*rail, tap], None);
                *rail = tap;
                taps.push(tap);
                row += 4;
            }
            products.push(layout.reduce(&taps, Operation::And));
            row += 5;
        }
        layout.reduce(&products, Operation::Or)
    };
    let probe = Point::new(output.x.max(layout.last_rail) + 10, output.y);
    layout.sheet.load_wire(&[output, probe], None);
    layout.probe(probe, "Fout");
    Ok(layout.sheet.project_document())
}

#[derive(Clone, Copy)]
enum Operation {
    And,
    Or,
}

#[derive(Default)]
struct Layout {
    sheet: Sheet,
    gates: u32,
    last_rail: i32,
}

impl Layout {
    fn pulse(&mut self, at: Point, label: &str, values: Vec<(f64, bool)>) {
        let rows = values
            .into_iter()
            .map(|(time, bit)| (time, bit.into()))
            .collect();
        let id = self
            .sheet
            .load_part("PSG", at, Rotation::None, false, label, "");
        self.sheet.load_native_identity(
            id,
            digital::SINGLE_PULSE,
            vec![Pin::new("1", Point::default()).facing(Right)],
            true,
        );
        self.sheet.load_native_digital(
            id,
            Ok(Device::Pulse(PulseSequence {
                rows,
                repeat_from: 0,
            })),
        );
    }

    fn probe(&mut self, at: Point, label: &str) {
        let id = self
            .sheet
            .load_part("Output", at, Rotation::None, false, label, "");
        self.sheet.load_native_identity(
            id,
            0x201 + crate::stock_components::VOLTAGE_PIN,
            vec![Pin::new("1", Point::default()).facing(Left)],
            true,
        );
    }

    /// Probe every variable, even those eliminated by minimization. A shared
    /// inverter feeds one extra distribution rail per complemented variable.
    fn inputs(&mut self, variables: u8, cover: &[String]) -> Vec<[Point; 2]> {
        let probe_x = 14 + i32::from(variables) * 3;
        self.last_rail = probe_x;
        let mut rails = Vec::new();
        for index in 0..variables {
            let name = char::from(b'A' + index);
            let step = 1_u32 << (variables - 1 - index);
            let values = (0..1_u32 << variables)
                .filter(|word| word % step == 0)
                .map(|word| (f64::from(word) * 1e-6, word & step != 0))
                .collect();
            let y = 7 + i32::from(index) * 7;
            let source = Point::new(6, y);
            let rail = Point::new(11 + i32::from(index) * 3, y);
            self.pulse(source, &format!("Stim_{name}"), values);
            let mut inverted = Point::default();
            if cover
                .iter()
                .any(|cube| cube.as_bytes()[usize::from(index)] == b'0')
            {
                let split = Point::new(probe_x - 3, y);
                let probe = Point::new(probe_x, y - 3);
                self.sheet
                    .load_wire(&[source, rail, split, split.moved(0, -3), probe], None);
                self.probe(probe, &name.to_string());
                let at = Point::new(probe_x + 9, y);
                self.sheet.load_wire(&[split, at.moved(-3, 0)], None);
                self.gate(
                    at,
                    "NOT",
                    digital::INVERTER,
                    GateModel::Sn7404,
                    vec![
                        Pin::new("1", Point::new(-3, 0)).facing(Left),
                        Pin::new("2", Point::new(3, 0)).facing(Right),
                    ],
                );
                self.last_rail = self.last_rail.max(at.x + 3) + 3;
                inverted = Point::new(self.last_rail, y);
                self.sheet.load_wire(&[at.moved(3, 0), inverted], None);
            } else {
                let probe = Point::new(probe_x, y);
                self.sheet.load_wire(&[source, rail, probe], None);
                self.probe(probe, &name.to_string());
            }
            rails.push([rail, inverted]);
        }
        rails
    }

    fn gate(&mut self, at: Point, kind: &str, class: u16, model: GateModel, pins: Vec<Pin>) {
        self.gates += 1;
        let id = self.sheet.load_part(
            kind,
            at,
            Rotation::None,
            false,
            format!("U{}", self.gates),
            model.part_number().unwrap_or_default(),
        );
        self.sheet.load_native_identity(id, class, pins, true);
        self.sheet.load_native_digital(id, Ok(Device::Gate(model)));
    }

    // Subtrees occupy disjoint bands. Placing the parent to the right of
    // both keeps even an unbalanced tree free of wire/gate intersections.
    fn reduce(&mut self, taps: &[Point], operation: Operation) -> Point {
        if let [tap] = taps {
            return *tap;
        }
        let (upper, lower) = taps.split_at(taps.len().div_ceil(2));
        let a = self.reduce(upper, operation);
        let b = self.reduce(lower, operation);
        let at = Point::new(
            a.x.max(b.x).max(self.last_rail) + 10,
            i32::midpoint(a.y, b.y),
        );
        for (start, offset) in [(a, -2), (b, 2)] {
            let pin = at.moved(-3, offset);
            let bend = Point::new(at.x - 6, start.y);
            self.sheet
                .load_wire(&[start, bend, Point::new(bend.x, pin.y), pin], None);
        }
        let (kind, class, model) = match operation {
            Operation::And => ("AND", digital::AND, GateModel::Sn7408),
            Operation::Or => ("OR", digital::OR, GateModel::Sn7432),
        };
        self.gate(
            at,
            kind,
            class,
            model,
            vec![
                Pin::new("1", Point::new(-3, -2)).facing(Left),
                Pin::new("2", Point::new(-3, 2)).facing(Left),
                Pin::new("3", Point::new(3, 0)).facing(Right),
            ],
        );
        at.moved(3, 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::netlist;
    use std::collections::BTreeMap;

    #[test]
    fn refuses_invalid_terms_before_layout() {
        for (width, pattern) in [(1, "1"), (6, "000000"), (3, "01"), (3, "1X0"), (3, "1é")] {
            assert!(synthesize(width, &[pattern.into()]).is_err());
        }
        assert!(synthesize(2, &vec!["00".into(); 5]).is_err());
    }

    #[test]
    fn shared_rails_connect_at_branches_and_leave_no_loose_ends() -> Result<(), &'static str> {
        let draft = synthesize(3, &["01-".into(), "0-1".into()])?;
        // /A drives both products. Neither B nor C joins /A at a crossing.
        let nets = netlist::nets(&draft);
        assert_eq!(nets.len(), 3 + 1 + 2 + 1);
        let parts = draft.parts();
        let inverters: Vec<_> = parts.iter().filter(|part| part.kind == "NOT").collect();
        assert_eq!(inverters.len(), 1);
        let inverted = nets
            .iter()
            .find(|net| net.pins.contains(&(inverters[0].id, "2".into())))
            .ok_or("Missing complemented input")?;
        assert_eq!(inverted.pins.len(), 3);
        for gate in parts.iter().filter(|part| part.kind == "AND") {
            assert!(inverted.pins.contains(&(gate.id, "1".into())));
        }
        let mut contacts = BTreeMap::<Point, u32>::new();
        for wire in draft.wires() {
            assert_ne!(wire.from, wire.to);
            assert!(wire.from.x == wire.to.x || wire.from.y == wire.to.y);
            for point in [wire.from, wire.to] {
                *contacts.entry(point).or_default() += 1;
            }
        }
        for part in parts {
            for (_, point) in part.pin_places() {
                *contacts.entry(point).or_default() += 1;
            }
        }
        for (point, count) in contacts {
            assert!(count >= 2, "Dangling endpoint at {point:?}");
        }
        Ok(())
    }
}
