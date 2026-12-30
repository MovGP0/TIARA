//! Draw an editable ladder. All taps are wire endpoints, including those
//! carrying the two terminals of the voltage output marker.
use super::{
    Spec,
    math::{Branch, Design, Elements},
};
use crate::filter_report::Realisation;
use tiara_circuit::{
    draft_symbols,
    schematic_document::{
        Document, Id, NoteKind, Pin, Point, Rotation, Sheet, WireKind,
        virtual_connections::ConnectionEnd,
    },
};
use tiara_formats::numeric_format::format_display_value;

#[cfg(test)]
mod tests;

pub(super) fn build(spec: &Spec, design: &Design) -> Result<Document, String> {
    let coil = spec.coil()?;
    let rail = if coil.is_some() {
        24
    } else if design
        .ladder
        .iter()
        .any(|b| b.series && matches!(b.elements, Elements::Parallel { .. }))
    {
        14
    } else {
        6
    };
    let deep = design
        .ladder
        .iter()
        .any(|b| !b.series && matches!(b.elements, Elements::Series { .. }));
    let mut layout = Layout {
        coil,
        sheet: Sheet::default(),
        storage: (spec.realisation == Realisation::Active).then_some(spec.capacitance),
        auxiliary_row: rail + if deep { 44 } else { 28 },
        coils: 0,
        capacitors: 0,
    };
    let mut tap = layout.source(Point::new(5, rail), design.drive, spec.resistance)?;
    for &branch in &design.ladder {
        tap = layout.branch(tap, branch)?;
    }
    if layout.coil.is_some() && layout.coils == 0 {
        return Err(
            "This ladder has no inductors to implement with op-amps. Choose another first branch."
                .into(),
        );
    }
    layout.output(tap, design.load)?;
    layout.sheet.clear_selection();
    Ok(layout.sheet.project_document())
}

struct Layout {
    coil: Option<super::amplifier::Coil>,
    sheet: Sheet,
    storage: Option<f64>,
    auxiliary_row: i32,
    coils: u32,
    capacitors: u32,
}

#[derive(Clone, Copy)]
enum Reactance {
    Coil(f64),
    Capacitor(f64),
}

// The editor displays M for mega. Portable SPICE readers interpret M as milli.
fn value(quantity: f64) -> String {
    format_display_value(quantity, 10).replace('M', "meg")
}

impl Layout {
    fn part(
        &mut self,
        kind: &str,
        label: &str,
        at: Point,
        rotation: Rotation,
        text: &str,
    ) -> Result<Id, String> {
        let symbol = draft_symbols::definition(kind)
            .ok_or_else(|| format!("Filter Design needs the {kind} draft symbol."))?;
        let pins = symbol
            .pins
            .iter()
            .map(|pin| Pin::new(&pin.name, Point::new(pin.x, pin.y)))
            .collect();
        let id = self
            .sheet
            .place_with_pins(kind, at, rotation, false, label, pins);
        if !text.is_empty() {
            self.sheet.set_value(id, text);
        }
        Ok(id)
    }

    fn wire(&mut self, from: Point, to: Point) {
        self.sheet.draw_wire(from, to, WireKind::Wire);
    }

    fn ground(&mut self, from: Point, length: i32) -> Result<(), String> {
        let end = from.moved(0, length);
        self.wire(from, end);
        self.part("GND", "", end, Rotation::None, "")?;
        Ok(())
    }

    fn source(&mut self, start: Point, drive: f64, resistance: f64) -> Result<Point, String> {
        let source = start.moved(0, 12);
        self.part(
            "V",
            "V1",
            source,
            Rotation::None,
            &format!("DC 0 AC {}", value(drive)),
        )?;
        self.ground(source.moved(0, 3), 5)?;
        self.wire(source.moved(0, -3), start);
        let resistor = start.moved(9, 0);
        self.wire(start, resistor.moved(-3, 0));
        self.part("R", "R1", resistor, Rotation::None, &value(resistance))?;
        let tap = resistor.moved(7, 0);
        self.wire(resistor.moved(3, 0), tap);
        Ok(tap)
    }

    fn output(&mut self, tap: Point, load: f64) -> Result<(), String> {
        let top = tap.moved(6, 0);
        let bottom = top.moved(0, 14);
        self.wire(tap, top);
        self.part("R", "R2", top.moved(0, 9), Rotation::Quarter, &value(load))?;
        self.wire(top, top.moved(0, 6));
        self.wire(top.moved(0, 12), bottom);
        self.ground(bottom, 6)?;
        let signal = top.moved(11, 0);
        let reference = bottom.moved(11, 0);
        self.wire(top, signal);
        self.wire(bottom, reference);
        self.sheet
            .place_analysis_marker(NoteKind::Output, signal, reference)
            .ok_or("Could not place the filter output marker.")?;
        Ok(())
    }

    // A series arm runs along the rail. A shunt arm descends from a tap.
    // Parallel resonators occupy a second row or a second tap respectively.
    fn branch(&mut self, start: Point, branch: Branch) -> Result<Point, String> {
        let series = branch.series;
        let clearance = if self.coil.is_some() {
            14
        } else if self.storage.is_some() {
            10
        } else {
            5
        };
        let mut tap = start;
        if !series {
            tap = start.moved(clearance, 0);
            self.wire(start, tap);
        }
        let end = match branch.elements {
            Elements::L(l) => self.section(tap, series, Reactance::Coil(l))?,
            Elements::C(c) => self.section(tap, series, Reactance::Capacitor(c))?,
            Elements::Series { l, c } => {
                let middle = self.section(tap, series, Reactance::Coil(l))?;
                self.section(middle, series, Reactance::Capacitor(c))?
            }
            Elements::Parallel { l, c } => {
                let end = self.section(tap, series, Reactance::Coil(l))?;
                let offset = match (series, self.coil.is_some()) {
                    (true, true) => (0, -14),
                    (false, true) => (18, 0),
                    (true, false) => (0, -8),
                    (false, false) => (13, 0),
                };
                let other = tap.moved(offset.0, offset.1);
                self.wire(tap, other);
                let far = self.section(other, series, Reactance::Capacitor(c))?;
                self.wire(end, far);
                if !series {
                    tap = other;
                }
                end
            }
        };
        if series {
            return Ok(end);
        }
        self.ground(end, 2)?;
        let next = tap.moved(clearance, 0);
        self.wire(tap, next);
        Ok(next)
    }

    fn section(&mut self, start: Point, series: bool, element: Reactance) -> Result<Point, String> {
        let half = if self.coil.is_some() {
            if series { 16 } else { 14 }
        } else if series {
            if self.storage.is_some() { 11 } else { 7 }
        } else {
            9
        };
        let along = |d| {
            if series {
                start.moved(d, 0)
            } else {
                start.moved(0, d)
            }
        };
        let at = along(half);
        let rotation = if series {
            Rotation::None
        } else {
            Rotation::Quarter
        };
        if let Reactance::Coil(l) = element
            && let Some(coil) = &self.coil
        {
            let (a, b) = coil.place(&mut self.sheet, start, series, l)?;
            self.coils += 1;
            let end = along(2 * half);
            self.wire(start, a);
            self.wire(b, end);
            return Ok(end);
        }
        self.wire(start, along(half - 3));
        match element {
            Reactance::Coil(l) => {
                self.coils += 1;
                if let Some(cap) = self.storage {
                    self.gyrator(at, rotation, l, cap)?;
                } else {
                    self.part("L", &format!("L{}", self.coils), at, rotation, &value(l))?;
                }
            }
            Reactance::Capacitor(c) => self.capacitor(at, rotation, c)?,
        }
        let end = along(2 * half);
        self.wire(along(half + 3), end);
        Ok(end)
    }

    fn capacitor(&mut self, at: Point, rotation: Rotation, cap: f64) -> Result<(), String> {
        self.capacitors += 1;
        self.part(
            "C",
            &format!("C{}", self.capacitors),
            at,
            rotation,
            &value(cap),
        )?;
        Ok(())
    }

    fn connect(&mut self, id: Id, pin: usize, target: &str, offset: Point) -> Result<(), String> {
        self.sheet
            .add_virtual_label(ConnectionEnd { id, pin: Some(pin) }, target, offset)?;
        Ok(())
    }

    // The lower transconductor charges a grounded C with gm * (Va - Vb).
    // The upper one draws gm * Vc from a to b, so Z(s) = s C / gm².
    // Pin addresses keep both terminals floating for series resonators.
    fn gyrator(
        &mut self,
        at: Point,
        rotation: Rotation,
        inductance: f64,
        cap: f64,
    ) -> Result<(), String> {
        let gain = (cap / inductance).sqrt();
        if !gain.is_finite() || gain <= 0. {
            return Err("Filter transconductance is outside the supported range.".into());
        }
        let gm = value(gain);
        let upper = format!("G{}", 2 * self.coils - 1);
        let lower = format!("G{}", 2 * self.coils);
        let main = self.part("G", &upper, at, rotation, &gm)?;
        let (offset, negative) = if rotation == Rotation::None {
            (Point::new(0, 2), at.moved(1, 3))
        } else {
            (Point::new(-1, 0), at.moved(-3, 1))
        };
        self.connect(main, 3, &format!("{lower}.2"), offset)?;
        self.ground(negative, 2)?;

        let aux = Point::new(at.x - 4, self.auxiliary_row);
        let feedback = self.part("G", &lower, aux, Rotation::None, &gm)?;
        self.connect(feedback, 3, &format!("{upper}.1"), Point::new(-1, 4))?;
        self.connect(feedback, 4, &format!("{upper}.2"), Point::new(1, 4))?;
        let left = aux.moved(-6, 0);
        self.wire(aux.moved(-3, 0), left);
        self.ground(left, 3)?;
        let right = aux.moved(7, 0);
        self.wire(aux.moved(3, 0), right);
        self.wire(right, right.moved(0, 9));
        self.capacitor(right.moved(0, 12), Rotation::Quarter, cap)?;
        self.ground(right.moved(0, 15), 2)
    }
}
