//! Check numbered connections on fixed regulators with enable and optional auxiliary or bypass.

use super::*;
use crate::{Edit, Editor};
use tiara_circuit::{
    library_symbol, netlist,
    schematic_document::{Part, Point},
};
use tiara_core::macro_file;

/// Pad number, pin name, electrical role and hidden flag.
type Pin = (&'static str, &'static str, &'static str, bool);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Left,
    Down,
    Right,
}

/// A wired visible pad, its placed endpoint and the side its stub leaves.
type Wired = (&'static str, Point, Side);

/// Raw pins, sorted ground pads and the visible pads around the body.
pub(super) struct Layout {
    pub(super) pins: &'static [Pin],
    pub(super) ground: &'static [&'static str],
    pub(super) input: &'static str,
    pub(super) enable: &'static str,
    pub(super) gnd: &'static str,
    pub(super) output: &'static str,
    pub(super) auxiliary: Option<&'static str>,
}

fn pad(part: &Part, number: &str) -> Result<Point, String> {
    part.pin_places()
        .into_iter()
        .find(|(n, _)| *n == number)
        .map(|(_, at)| at)
        .ok_or_else(|| format!("missing pad {number}"))
}

/// Every raw pin exactly once with its case-sensitive name, role and visibility.
fn import(item: &Item, layout: &Layout) -> Result<(), String> {
    let name = &item.name;
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(format!("{name}: not a symbol"));
    };
    if symbol.pins.len() != layout.pins.len() {
        return Err(format!(
            "{name}: {} pins instead of {}",
            symbol.pins.len(),
            layout.pins.len()
        ));
    }
    for &(number, label, role, hidden) in layout.pins {
        let mut found = symbol.pins.iter().filter(|pin| pin.number == number);
        let pin = found
            .next()
            .ok_or_else(|| format!("{name}: missing pin {number}"))?;
        if found.next().is_some() {
            return Err(format!("{name}: pin {number} repeated"));
        }
        let got = (pin.name.as_str(), pin.electrical.as_str(), pin.hidden);
        if got != (label, role, hidden) {
            return Err(format!(
                "{name}: pin {number} is {got:?}, expected {:?}",
                (label, role, hidden)
            ));
        }
    }
    Ok(())
}

/// Placement drops hidden NC pads and keeps every other pad, hidden GND included.
fn placed(part: &Part, name: &str, layout: &Layout) -> Result<(), String> {
    let body = library_symbol::embedded(part).ok_or_else(|| format!("{name}: lost symbol"))?;
    let places = part.pin_places();
    let mut kept = 0;
    for &(number, label, role, _) in layout.pins {
        let has_endpoint = places.iter().any(|(n, _)| *n == number);
        let pin = body.terminal(number);
        if role == "no_connect" {
            if has_endpoint || pin.is_some() {
                return Err(format!("{name}: NC pad {number} kept on placement"));
            }
            continue;
        }
        let pin = pin.ok_or_else(|| format!("{name}: missing terminal {number}"))?;
        if !has_endpoint {
            return Err(format!("{name}: pad {number} has no endpoint"));
        }
        if (pin.name.as_str(), pin.electrical.as_str()) != (label, role) {
            return Err(format!(
                "{name}: pad {number} is {} {}, expected {label} {role}",
                pin.name, pin.electrical
            ));
        }
        kept += 1;
    }
    if places.len() != kept {
        return Err(format!(
            "{name}: {} pads placed instead of {kept}",
            places.len()
        ));
    }
    Ok(())
}

/// Input and enable left, output and optional sense or bypass right, GND centred below with every
/// ground pad stacked on it. Schematic y grows downward.
fn geometry(part: &Part, name: &str, layout: &Layout) -> Result<Vec<Wired>, String> {
    let input = pad(part, layout.input)?;
    let enable = pad(part, layout.enable)?;
    let ground = pad(part, layout.gnd)?;
    let output = pad(part, layout.output)?;
    for number in layout.ground {
        if pad(part, number)? != ground {
            return Err(format!(
                "{name}: GND pad {number} not stacked on pad {}",
                layout.gnd
            ));
        }
    }
    let auxiliary = layout
        .auxiliary
        .map(|number| pad(part, number))
        .transpose()?;
    let reach = ground.x - input.x;
    if input.y != output.y
        || input.x != enable.x
        || enable.y <= input.y
        || ground.y <= enable.y
        || reach <= 0
        || output.x - ground.x != reach
        || auxiliary.is_some_and(|at| at != Point::new(output.x, enable.y))
    {
        return Err(format!(
            "{name}: input {input:?}, enable {enable:?}, GND {ground:?}, output {output:?}, auxiliary {auxiliary:?} out of place"
        ));
    }
    let mut wired = vec![
        (layout.input, input, Side::Left),
        (layout.enable, enable, Side::Left),
        (layout.gnd, ground, Side::Down),
        (layout.output, output, Side::Right),
    ];
    if let (Some(number), Some(at)) = (layout.auxiliary, auxiliary) {
        wired.push((number, at, Side::Right));
    }
    Ok(wired)
}

const fn stub_end(at: Point, side: Side) -> Point {
    match side {
        Side::Left => Point::new(at.x - 4, at.y),
        Side::Down => Point::new(at.x, at.y + 4),
        Side::Right => Point::new(at.x + 4, at.y),
    }
}

fn expected(layout: &Layout, number: &'static str) -> Vec<&'static str> {
    if number == layout.gnd {
        layout.ground.to_vec()
    } else {
        vec![number]
    }
}

fn reopen(editor: &mut Editor, name: &str, layout: &Layout, pads: &[Wired]) -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join(format!("{name}.tsm"));
    editor.save(&path)?;
    let doc = macro_file::read(&path)
        .map_err(|why| why.to_string())?
        .circuit;
    let parts = doc.parts();
    if parts.len() != 1 {
        return Err(format!("{name}: {} parts after reopen", parts.len()));
    }
    let part = parts
        .first()
        .ok_or_else(|| format!("{name}: part lost on reopen"))?;
    placed(part, name, layout)?;
    if geometry(part, name, layout)? != pads {
        return Err(format!("{name}: visible pad positions changed on reopen"));
    }
    for &(number, at, side) in pads {
        let end = stub_end(at, side);
        let net =
            netlist::net_at(&doc, end).ok_or_else(|| format!("{name}: no wire at {end:?}"))?;
        let mut got: Vec<&str> = net
            .pins
            .iter()
            .filter(|(id, _)| *id == part.id)
            .map(|(_, n)| n.as_str())
            .collect();
        got.sort_unstable();
        let want = expected(layout, number);
        if !net.holds(at) || got.len() != net.pins.len() || got != want {
            return Err(format!(
                "{name}: wire at {end:?} should reach exactly pins {want:?}, got {:?}",
                net.pins
            ));
        }
    }
    Ok(())
}

pub(super) fn check_pins(item: &Item, layout: &Layout) -> Result<(), String> {
    let name = item.name.as_str();
    import(item, layout)?;
    let entry = placement(item, 1, 1)?;
    let mut editor = Editor::default();
    let state = editor.place_model(&entry, Point::new(40, 40))?;
    let part = state
        .parts
        .first()
        .ok_or_else(|| format!("{name}: nothing placed"))?;
    placed(part, name, layout)?;
    let pads = geometry(part, name, layout)?;
    for &(_, from, side) in &pads {
        editor.edit(Edit::Wire {
            from,
            to: stub_end(from, side),
        })?;
    }
    reopen(&mut editor, name, layout, &pads)
}
