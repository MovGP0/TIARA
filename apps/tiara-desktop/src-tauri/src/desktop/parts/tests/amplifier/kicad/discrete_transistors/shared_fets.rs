//! Dual MOSFETs whose two channels share a drain or a source terminal.

use super::{Component, Geometry, IEC_STYLE, Point};

const COMMON_DRAIN: &str = "DMG9926UDM";
const COMMON_SOURCE: &str = "DMN32D2LDF";

/// A position in nanometres.
type At = (i64, i64);
type Wire = (At, At);

pub(super) fn contains(name: &str) -> bool {
    [COMMON_DRAIN, COMMON_SOURCE].contains(&name)
}

pub(super) fn check(component: &Component, name: &str) {
    assert!(contains(name), "{name} is not a shared-terminal MOSFET");
    check_pads(component, name);
    for iec in [false, true] {
        let drawing = Drawing::new(component, name, iec);
        if name == COMMON_DRAIN {
            check_common_drain(&drawing, iec);
        } else {
            check_common_source(&drawing, iec);
        }
    }
}

/// Source drawings are exact to a micrometre, so integers express them.
const fn um(x: i64, y: i64) -> At {
    (x * 1_000, y * 1_000)
}

fn xy(point: Point) -> At {
    (i64::from(point[0]), i64::from(point[1]))
}

fn on(point: At, (start, end): Wire) -> bool {
    let cross = (end.0 - start.0) * (point.1 - start.1) - (end.1 - start.1) * (point.0 - start.0);
    cross == 0
        && (start.0.min(end.0)..=start.0.max(end.0)).contains(&point.0)
        && (start.1.min(end.1)..=start.1.max(end.1)).contains(&point.1)
}

struct Drawing {
    view: String,
    lines: Vec<Vec<At>>,
    dots: Vec<At>,
}

impl Drawing {
    fn new(component: &Component, name: &str, iec: bool) -> Self {
        let style = if iec { IEC_STYLE } else { 1 };
        let mut lines = Vec::new();
        let mut dots = Vec::new();
        for graphic in &component.artwork.graphics {
            if graphic.style != style || (graphic.unit != 0 && graphic.unit != 1) {
                continue;
            }
            match &graphic.geometry {
                Geometry::Polyline { points } => {
                    lines.push(points.iter().copied().map(xy).collect());
                }
                Geometry::Circle { center, .. } => dots.push(xy(*center)),
                _ => {}
            }
        }
        let view = format!("{name} {}", if iec { "IEC" } else { "standard" });
        Self { view, lines, dots }
    }

    fn wires(&self) -> Vec<Wire> {
        self.lines
            .iter()
            .flat_map(|line| line.windows(2).map(|pair| (pair[0], pair[1])))
            .collect()
    }

    /// Wires meet where one ends on the other. A crossing needs a junction.
    fn touch(&self, one: Wire, two: Wire) -> bool {
        on(one.0, two)
            || on(one.1, two)
            || on(two.0, one)
            || on(two.1, one)
            || self.dots.iter().any(|dot| on(*dot, one) && on(*dot, two))
    }

    /// Everything joined to `start` once the wires in `cuts` are removed.
    fn net(&self, start: At, cuts: &[Wire]) -> Vec<Wire> {
        let (mut net, mut loose): (Vec<Wire>, Vec<Wire>) = self
            .wires()
            .into_iter()
            .filter(|wire| !cuts.contains(wire) && !cuts.contains(&(wire.1, wire.0)))
            .partition(|wire| on(start, *wire));
        let mut cursor = 0;
        while let Some(&wire) = net.get(cursor) {
            let (near, far): (Vec<Wire>, Vec<Wire>) = loose
                .into_iter()
                .partition(|other| self.touch(wire, *other));
            net.extend(near);
            loose = far;
            cursor += 1;
        }
        net
    }

    /// With the diode wires cut, each terminal reaches its own contacts and
    /// none of the others. This covers both wiring and gate insulation.
    fn check_nets(&self, nets: &[(At, Vec<At>)], diodes: &[Wire]) {
        let view = &self.view;
        let wires = self.wires();
        for diode in diodes {
            assert!(
                wires.contains(diode) || wires.contains(&(diode.1, diode.0)),
                "{view} diode wire {diode:?} is missing"
            );
        }
        for (index, (start, _)) in nets.iter().enumerate() {
            let net = self.net(*start, diodes);
            for (other, (_, contacts)) in nets.iter().enumerate() {
                for contact in contacts {
                    assert_eq!(
                        net.iter().any(|wire| on(*contact, *wire)),
                        index == other,
                        "{view} contact between {start:?} and {contact:?}"
                    );
                }
            }
        }
    }

    fn check_line(&self, what: &str, points: &[At]) {
        assert!(
            self.lines
                .iter()
                .any(|line| line.as_slice() == points || line.iter().eq(points.iter().rev())),
            "{} {what} {points:?} is missing",
            self.view
        );
    }

    fn check_triangle(&self, what: &str, [tip, left, right]: [At; 3]) {
        self.check_line(what, &[tip, left, right, tip]);
    }

    fn check_dots(&self, expected: &[At]) {
        assert_eq!(self.dots.len(), expected.len(), "{} junctions", self.view);
        for dot in expected {
            assert!(self.dots.contains(dot), "{} junction {dot:?}", self.view);
        }
    }
}

fn check_pads(component: &Component, name: &str) {
    let pads = if name == COMMON_DRAIN {
        vec![
            ("S1", um(0, 10_160), 270, false),
            ("D1/D2", um(2_540, 0), 180, false),
            ("S2", um(0, -10_160), 90, false),
            ("G2", um(-7_620, -5_080), 0, false),
            ("D1/D2", um(2_540, 0), 180, true),
            ("G1", um(-7_620, 5_080), 0, false),
        ]
    } else {
        vec![
            ("G1", um(5_080, 7_620), 270, false),
            ("S", um(0, -5_080), 90, false),
            ("G2", um(-5_080, 7_620), 270, false),
            ("D2", um(-10_160, 0), 0, false),
            ("D1", um(10_160, 0), 180, false),
        ]
    };
    assert_eq!(component.pins.len(), pads.len(), "{name} pad count");
    for (index, (role, position, angle, hidden)) in pads.into_iter().enumerate() {
        let number = (index + 1).to_string();
        let pad = component
            .pins
            .iter()
            .find(|pad| pad.number == number)
            .unwrap_or_else(|| panic!("{name} pad {number} is missing"));
        let kind = if role.starts_with('G') {
            "input"
        } else {
            "passive"
        };
        assert_eq!(pad.name, role, "{name} pad {number} terminal");
        assert_eq!((pad.unit, pad.style), (1, 0), "{name} pad {number} view");
        assert_eq!(
            xy(pad.position_nm),
            position,
            "{name} pad {number} position"
        );
        assert_eq!(pad.length_nm, 2_540_000, "{name} pad {number} length");
        assert_eq!(pad.angle, angle, "{name} pad {number} rotation");
        assert_eq!(pad.electrical, kind, "{name} pad {number} type");
        assert_eq!(pad.shape, "line", "{name} pad {number} style");
        assert_eq!(pad.hidden, hidden, "{name} pad {number} visibility");
    }
}

fn check_common_drain(drawing: &Drawing, iec: bool) {
    let mut nets = Vec::new();
    let mut drain = Vec::new();
    let mut diodes = Vec::new();
    let mut dots = vec![um(0, 0)];
    for side in [1, -1] {
        let at = |x: i64, y: i64| um(x, side * y);
        for (low, high) in [(6_350, 7_366), (4_572, 5_588), (2_794, 3_810)] {
            drawing.check_line("channel", &[at(-1_778, low), at(-1_778, high)]);
        }
        // An N-channel substrate arrow points at the channel.
        let tip = at(-1_397, 5_080);
        if iec {
            drawing.check_line("substrate arrow", &[at(-635, 5_461), tip, at(-635, 4_699)]);
        } else {
            drawing.check_triangle("substrate arrow", [tip, at(-508, 5_461), at(-508, 4_699)]);
        }
        // The body diode conducts from source to drain.
        drawing.check_triangle(
            "body diode",
            [at(1_270, 4_572), at(635, 5_588), at(1_905, 5_588)],
        );
        drawing.check_line("body cathode", &[at(635, 4_572), at(1_905, 4_572)]);

        let (anode, cathode) = (at(1_270, 6_858), at(1_270, 3_302));
        diodes.push((anode, cathode));
        nets.push((
            at(0, 7_620),
            vec![at(-1_778, 7_366), at(-1_778, 5_588), anode],
        ));
        nets.push((
            at(-5_080, 5_080),
            vec![at(-2_540, 6_858), at(-2_540, 3_302)],
        ));
        drain.extend([at(-1_778, 3_810), cathode]);
        dots.extend([at(0, 6_858), at(0, 3_302)]);
    }
    nets.push((um(0, 0), drain));
    drawing.check_nets(&nets, &diodes);
    drawing.check_dots(&dots);
}

fn check_common_source(drawing: &Drawing, iec: bool) {
    let mut nets = Vec::new();
    let mut source = Vec::new();
    let mut diodes = Vec::new();
    let mut dots = vec![um(0, 0)];
    for side in [1, -1] {
        let at = |x: i64, y: i64| um(side * x, y);
        for (outer, inner) in [(6_731, 6_096), (5_461, 4_699), (4_064, 3_429)] {
            drawing.check_line("channel", &[at(outer, 1_905), at(inner, 1_905)]);
        }
        let (tip, left, right) = (at(5_080, 1_651), at(5_461, 762), at(4_699, 762));
        if iec {
            drawing.check_line("substrate arrow", &[left, tip, right]);
        } else {
            drawing.check_triangle("substrate arrow", [tip, left, right]);
        }
        drawing.check_triangle(
            "body diode",
            [at(5_461, -1_270), at(4_699, -762), at(4_699, -1_778)],
        );
        drawing.check_line("body cathode", &[at(5_461, -762), at(5_461, -1_778)]);
        check_clamp(drawing, side, iec);

        let (anode, cathode) = (at(3_810, -1_270), at(6_350, -1_270));
        let (clamp_gate, clamp_source) = (at(2_286, 4_064), at(2_286, 0));
        diodes.extend([(anode, cathode), (clamp_gate, clamp_source)]);
        nets.push((at(7_620, 0), vec![at(6_731, 1_905), cathode]));
        nets.push((
            at(5_080, 5_080),
            vec![at(3_810, 2_540), at(6_350, 2_540), clamp_gate],
        ));
        source.extend([at(4_699, 1_905), at(3_429, 1_905), anode, clamp_source]);
        let gate_dot = at(if iec { 3_810 } else { 5_080 }, 4_064);
        dots.extend([at(6_350, 0), at(3_810, 0), clamp_source, gate_dot]);
    }
    nets.push((um(0, -2_540), source));
    drawing.check_nets(&nets, &diodes);
    drawing.check_dots(&dots);
}

/// Two gate protection diodes face each other across one bent cathode bar.
fn check_clamp(drawing: &Drawing, side: i64, iec: bool) {
    let at = |x: i64, y: i64| um(side * x, y);
    for base in [2_794, 1_270] {
        drawing.check_triangle(
            "gate clamp",
            [at(2_286, 2_032), at(2_794, base), at(1_778, base)],
        );
    }
    let cathode = if iec {
        // The IEC bar keeps its handedness on both sides.
        let (left, right) = (side * 2_286 - 508, side * 2_286 + 508);
        [
            um(left, 2_286),
            um(left, 2_032),
            um(right, 2_032),
            um(right, 1_778),
        ]
    } else {
        [
            at(2_921, 2_286),
            at(2_794, 2_032),
            at(1_778, 2_032),
            at(1_651, 1_778),
        ]
    };
    drawing.check_line("clamp cathode", &cathode);
}
