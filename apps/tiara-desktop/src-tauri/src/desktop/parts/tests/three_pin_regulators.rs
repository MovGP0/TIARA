//! Shared checks for three-terminal regulator symbols.
//!
//! Every symbol is drawn with VI on the left, VO on the right and GND below,
//! whatever its pad numbering. Pin names and roles, placement, the embedded
//! symbol, a save and reopen, and numbered nets on wire stubs from every pad
//! are checked through one table per layout in visual order (VI, GND, VO).

use super::*;
use crate::{Edit, Editor};
use tiara_circuit::{
    library_symbol, netlist,
    schematic_document::{Part, Point},
};
use tiara_core::macro_file;

/// Pad number, displayed name and electrical role of one terminal.
type Terminal = (&'static str, &'static str, &'static str);

/// Pad numbering and naming of a three-pin regulator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Layout {
    /// 1 VI, 2 GND, 3 VO.
    InputFirst,
    /// 1 IN, 2 GND, 3 OUT.
    FullNames,
    /// 1 GND, 2 VO, 3 VI.
    OutputTab,
}

/// Visual place of each terminal, in table order.
const PLACES: [&str; 3] = ["VI", "GND", "VO"];

const INPUT_FIRST: [Terminal; 3] = [
    ("1", "VI", "power_in"),
    ("2", "GND", "power_in"),
    ("3", "VO", "power_out"),
];

const FULL_NAMES: [Terminal; 3] = [
    ("1", "IN", "power_in"),
    ("2", "GND", "power_in"),
    ("3", "OUT", "power_out"),
];

const OUTPUT_TAB: [Terminal; 3] = [
    ("3", "VI", "power_in"),
    ("1", "GND", "power_in"),
    ("2", "VO", "power_out"),
];

impl Layout {
    /// VI is on the left, GND is below and VO is on the right.
    const fn terminals(self) -> &'static [Terminal; 3] {
        match self {
            Self::InputFirst => &INPUT_FIRST,
            Self::FullNames => &FULL_NAMES,
            Self::OutputTab => &OUTPUT_TAB,
        }
    }
}

fn pad_at(part: &Part, number: &str) -> Result<Point, String> {
    part.pin_places()
        .into_iter()
        .find(|(n, _)| *n == number)
        .map(|(_, at)| at)
        .ok_or_else(|| format!("missing pad {number}"))
}

/// Exactly three pads, each with the expected embedded name and role.
fn check_terminals(part: &Part, name: &str, layout: Layout) -> Result<(), String> {
    let pads = part.pin_places().len();
    if pads != 3 {
        return Err(format!("{name}: {pads} pads instead of 3"));
    }
    let body = library_symbol::embedded(part).ok_or_else(|| format!("{name}: lost symbol"))?;
    for &(pad, label, role) in layout.terminals() {
        let pin = body
            .terminal(pad)
            .ok_or_else(|| format!("{name}: missing terminal {pad}"))?;
        if (pin.name.as_str(), pin.electrical.as_str()) != (label, role) {
            return Err(format!(
                "{name}: pad {pad} is {} {}, expected {label} {role}",
                pin.name, pin.electrical
            ));
        }
    }
    Ok(())
}

/// VI left and VO right on one row, GND below and between them.
/// Schematic coordinates grow downward. Returns VI, GND, VO.
fn check_layout(part: &Part, name: &str, layout: Layout) -> Result<[Point; 3], String> {
    let [vi, gnd, vo] = layout.terminals().map(|(pad, _, _)| pad);
    let input = pad_at(part, vi).map_err(|why| format!("{name}: VI {why}"))?;
    let ground = pad_at(part, gnd).map_err(|why| format!("{name}: GND {why}"))?;
    let output = pad_at(part, vo).map_err(|why| format!("{name}: VO {why}"))?;
    if input.y != output.y || input.x >= output.x {
        return Err(format!(
            "{name}: VI {input:?} is not level with and left of VO {output:?}"
        ));
    }
    if ground.y <= input.y || ground.x <= input.x || ground.x >= output.x {
        return Err(format!(
            "{name}: GND {ground:?} is not below and between VI {input:?} and VO {output:?}"
        ));
    }
    Ok([input, ground, output])
}

/// Short wire stubs leading away from VI (left), GND (down) and VO (right).
const fn stubs([input, ground, output]: [Point; 3]) -> [(Point, Point); 3] {
    [
        (input, Point::new(input.x - 4, input.y)),
        (ground, Point::new(ground.x, ground.y + 4)),
        (output, Point::new(output.x + 4, output.y)),
    ]
}

/// Saves, reopens and checks that the part, its pads and every stub's
/// numbered net survive the roundtrip.
fn reopen(editor: &mut Editor, name: &str, layout: Layout, pads: [Point; 3]) -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("regulator.tsm");
    editor.save(&path)?;
    let doc = macro_file::read(&path)
        .map_err(|why| why.to_string())?
        .circuit;
    let parts = doc.parts();
    if parts.len() != 1 {
        return Err(format!(
            "{name}: {} parts after reopen, expected 1",
            parts.len()
        ));
    }
    let part = parts
        .first()
        .ok_or_else(|| format!("{name}: part lost on reopen"))?;
    check_terminals(part, name, layout)?;
    let moved = check_layout(part, name, layout)?;
    if moved != pads {
        return Err(format!(
            "{name}: pads moved on reopen from {pads:?} to {moved:?}"
        ));
    }
    for (((pad, end), &(number, _, _)), place) in
        stubs(pads).into_iter().zip(layout.terminals()).zip(PLACES)
    {
        let net = netlist::net_at(&doc, end)
            .ok_or_else(|| format!("{name}: missing {place} wire at {end:?}"))?;
        if !net.holds(pad) {
            return Err(format!(
                "{name}: {place} wire at {end:?} misses pad {number}"
            ));
        }
        if net.pins != [(part.id, number.to_owned())] {
            return Err(format!(
                "{name}: {place} wire at {end:?} reaches {:?}, expected only pin {number}",
                net.pins
            ));
        }
    }
    Ok(())
}

/// Checks pin names, roles and visibility, the placed drawing, wire stubs
/// from every pad and a save and reopen for one three-pin regulator.
pub(super) fn check_pins(item: &Item, layout: Layout) -> Result<(), String> {
    let name = &item.name;
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(format!("{name}: not a symbol"));
    };
    if symbol.pins.len() != 3 {
        return Err(format!("{name}: {} pins instead of 3", symbol.pins.len()));
    }
    for (&(number, label, role), place) in layout.terminals().iter().zip(PLACES) {
        let pin = symbol
            .pins
            .iter()
            .find(|pin| pin.number == number)
            .ok_or_else(|| format!("{name}: missing {place} pin {number}"))?;
        if (pin.name.as_str(), pin.electrical.as_str(), pin.hidden) != (label, role, false) {
            return Err(format!(
                "{name}: pin {number} is {} {} hidden={}, expected visible {label} {role}",
                pin.name, pin.electrical, pin.hidden
            ));
        }
    }
    let entry = placement(item, 1, 1)?;
    let mut editor = Editor::default();
    let state = editor.place_model(&entry, Point::new(40, 40))?;
    let part = state
        .parts
        .first()
        .ok_or_else(|| format!("{name}: nothing placed"))?;
    check_terminals(part, name, layout)?;
    let pads = check_layout(part, name, layout)?;
    for (from, to) in stubs(pads) {
        editor.edit(Edit::Wire { from, to })?;
    }
    reopen(&mut editor, name, layout, pads)
}
