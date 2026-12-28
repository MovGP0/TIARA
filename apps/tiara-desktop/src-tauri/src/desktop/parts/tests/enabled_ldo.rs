//! Check numbered connections on fixed regulators with enable and optional auxiliary or bypass.

use super::*;
use crate::{Edit, Editor};
use tiara_circuit::{
    library_symbol, netlist,
    schematic_document::{Part, Point},
};
use tiara_core::macro_file;

/// Pad number, pin name, electrical role and hidden flag.
pub(super) type Pin = (&'static str, &'static str, &'static str, bool);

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

pub(super) fn pad(part: &Part, number: &str) -> Result<Point, String> {
    part.pin_places()
        .into_iter()
        .find(|(n, _)| *n == number)
        .map(|(_, at)| at)
        .ok_or_else(|| format!("missing pad {number}"))
}

/// Every raw pin exactly once with its case-sensitive name, role and visibility.
pub(super) fn import(item: &Item, pins: &[Pin]) -> Result<(), String> {
    let name = &item.name;
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(format!("{name}: not a symbol"));
    };
    if symbol.pins.len() != pins.len() {
        return Err(format!(
            "{name}: {} pins instead of {}",
            symbol.pins.len(),
            pins.len()
        ));
    }
    for &(number, label, role, hidden) in pins {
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
pub(super) fn placed(part: &Part, name: &str, pins: &[Pin]) -> Result<(), String> {
    let body = library_symbol::embedded(part).ok_or_else(|| format!("{name}: lost symbol"))?;
    let places = part.pin_places();
    let mut kept = 0;
    for &(number, label, role, _) in pins {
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
    placed(part, name, layout.pins)?;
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
    import(item, layout.pins)?;
    let entry = placement(item, 1, 1)?;
    let mut editor = Editor::default();
    let state = editor.place_model(&entry, Point::new(40, 40))?;
    let part = state
        .parts
        .first()
        .ok_or_else(|| format!("{name}: nothing placed"))?;
    placed(part, name, layout.pins)?;
    let pads = geometry(part, name, layout)?;
    for &(_, from, side) in &pads {
        editor.edit(Edit::Wire {
            from,
            to: stub_end(from, side),
        })?;
    }
    reopen(&mut editor, name, layout, &pads)
}

pub(super) const SOT: &str = "Package_TO_SOT_SMD";
pub(super) type Candidates = &'static [(&'static str, &'static str, bool)];

pub(super) const SOT23: Candidates = &[
    (SOT, "SOT-23-5", true),
    (SOT, "SOT-23-5_HandSoldering", true),
    (SOT, "TSOT-23-5", false),
    (SOT, "SOT-23-6", false),
    (SOT, "SOT-23-3", false),
    (SOT, "SOT-353_SC-70-5", false),
    (SOT, "SOT-553", false),
];
pub(super) struct Case<L: 'static = Layout> {
    pub(super) name: String,
    pub(super) sheet: &'static str,
    pub(super) footprint: &'static str,
    pub(super) description: String,
    pub(super) keywords: &'static str,
    pub(super) filter: &'static str,
    pub(super) candidates: Candidates,
    pub(super) layout: &'static L,
}

fn check_metadata<L>(item: &Item, want: &Case<L>) -> Result<(), String> {
    let name = want.name.as_str();
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(format!("{name} is not a symbol"));
    };
    let fields = [
        ("Reference", "U"),
        ("Value", name),
        ("Footprint", want.footprint),
        ("Datasheet", want.sheet),
        ("Description", want.description.as_str()),
        ("ki_keywords", want.keywords),
        ("ki_fp_filters", want.filter),
    ];
    for (field, value) in fields {
        let actual = symbol.field(field);
        if actual != value {
            return Err(format!("{name} {field}: {actual:?} != {value:?}"));
        }
    }
    let filters = FootprintFilters::parse(symbol.field("ki_fp_filters"))
        .map_err(|why| format!("{name}: {why}"))?;
    for &(library, candidate, accepted) in want.candidates {
        if filters.matches(library, candidate) != accepted {
            return Err(format!(
                "{name}: {library}:{candidate} should be accepted={accepted}"
            ));
        }
    }
    Ok(())
}

pub(super) fn check_cases(expected: &[Case], count: usize) -> Result<(), String> {
    check_cases_with(expected, count, check_pins)
}

pub(super) fn check_cases_with<L>(
    expected: &[Case<L>],
    count: usize,
    check_layout: fn(&Item, &L) -> Result<(), String>,
) -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Regulator_Linear.kicad_sym");
    let items = files::load(&path, None)?;
    if expected.len() != count {
        return Err(format!("expected {count} cases, built {}", expected.len()));
    }
    let mut seen = std::collections::HashSet::new();
    for want in expected {
        if !seen.insert(want.name.as_str()) {
            return Err(format!("{} is expected twice", want.name));
        }
        let mut matches = items.iter().filter(|item| item.name == want.name);
        let item = matches
            .next()
            .ok_or_else(|| format!("{} is missing", want.name))?;
        if matches.next().is_some() {
            return Err(format!("{} appears twice", want.name));
        }
        check_metadata(item, want)?;
        check_layout(item, want.layout)?;
    }
    Ok(())
}
