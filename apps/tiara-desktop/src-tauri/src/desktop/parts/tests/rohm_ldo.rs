//! ROHM GA3, GA5 and FC0 fixed regulators and the TO252-5 land pattern.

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
struct Layout {
    pins: &'static [Pin],
    ground: &'static [&'static str],
    input: &'static str,
    enable: &'static str,
    gnd: &'static str,
    output: &'static str,
    sense: Option<&'static str>,
}

/// GA3/GA5 HTSOP-J8: sense pin and four hidden passive GND pads.
static GA: Layout = Layout {
    pins: &[
        ("1", "VO", "power_out", false),
        ("2", "Vo_s", "input", false),
        ("3", "GND", "power_in", false),
        ("4", "GND", "passive", true),
        ("5", "EN", "input", false),
        ("6", "GND", "passive", true),
        ("7", "GND", "passive", true),
        ("8", "VCC", "power_in", false),
        ("9", "GND", "passive", true),
    ],
    ground: &["3", "4", "6", "7", "9"],
    input: "8",
    enable: "5",
    gnd: "3",
    output: "1",
    sense: Some("2"),
};

/// FC0WEFJ HTSOP-J8: four hidden NC pads and a hidden passive GND tab.
static EFJ: Layout = Layout {
    pins: &[
        ("1", "VO", "power_out", false),
        ("2", "NC", "no_connect", true),
        ("3", "GND", "power_in", false),
        ("4", "NC", "no_connect", true),
        ("5", "EN", "input", false),
        ("6", "NC", "no_connect", true),
        ("7", "NC", "no_connect", true),
        ("8", "VCC", "power_in", false),
        ("9", "GND", "passive", true),
    ],
    ground: &["3", "9"],
    input: "8",
    enable: "5",
    gnd: "3",
    output: "1",
    sense: None,
};

/// FC0WFP TO-252-4: one hidden NC pad.
static FP: Layout = Layout {
    pins: &[
        ("1", "EN", "input", false),
        ("2", "VCC", "power_in", false),
        ("3", "GND", "power_in", false),
        ("4", "VO", "power_out", false),
        ("5", "NC", "no_connect", true),
    ],
    ground: &["3"],
    input: "2",
    enable: "1",
    gnd: "3",
    output: "4",
    sense: None,
};

fn pin_layout(name: &str) -> Result<&'static Layout, String> {
    if name.contains("FC0WFP") {
        Ok(&FP)
    } else if name.contains("FC0WEFJ") {
        Ok(&EFJ)
    } else if name.contains("GA3") || name.contains("GA5") {
        Ok(&GA)
    } else {
        Err(format!("{name}: no GA3/GA5, FC0WEFJ or FC0WFP layout"))
    }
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

/// Input and enable left, output and sense right, GND centred below with every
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
    let sense = layout.sense.map(|number| pad(part, number)).transpose()?;
    let reach = ground.x - input.x;
    if input.y != output.y
        || input.x != enable.x
        || enable.y <= input.y
        || ground.y <= enable.y
        || reach <= 0
        || output.x - ground.x != reach
        || sense.is_some_and(|at| at != Point::new(output.x, enable.y))
    {
        return Err(format!(
            "{name}: input {input:?}, enable {enable:?}, GND {ground:?}, output {output:?}, sense {sense:?} out of place"
        ));
    }
    let mut wired = vec![
        (layout.input, input, Side::Left),
        (layout.enable, enable, Side::Left),
        (layout.gnd, ground, Side::Down),
        (layout.output, output, Side::Right),
    ];
    if let (Some(number), Some(at)) = (layout.sense, sense) {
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

fn check_pins(item: &Item) -> Result<(), String> {
    let name = item.name.as_str();
    let layout = pin_layout(name)?;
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

const ROHM_KEYWORDS: &str =
    "linear regulator fixed positive LDO enable overcurrent protection thermal shutdown";
const ROHM_TO252: &str = "ROHM_TO252-5_TabPin3_P1.27mm";
const ROHM_HTSOP: &str = "Package_SO:HTSOP-8-1EP_3.9x4.9mm_P1.27mm_EP2.4x3.2mm";
const ROHM_HTSOP_FILTER: &str = "HTSOP?8?1EP_3.9x4.9mm_P1.27mm_EP2.4x3.2mm*";
const ALL_FOUR: &[&str] = &["FC0WEFJ", "FC0WFP", "GA3WEFJ", "GA5WEFJ"];
const GA_ONLY: &[&str] = &["GA3WEFJ", "GA5WEFJ"];
// Order code to output volts: 15..90 are tenths, J0=10, J2=12, J5=15.
const ROHM_CODES: [(&str, &str, &[&str]); 13] = [
    ("15", "1.5", GA_ONLY),
    ("18", "1.8", GA_ONLY),
    ("25", "2.5", GA_ONLY),
    ("30", "3", ALL_FOUR),
    ("33", "3.3", ALL_FOUR),
    ("50", "5", ALL_FOUR),
    ("60", "6", ALL_FOUR),
    ("70", "7", ALL_FOUR),
    ("80", "8", ALL_FOUR),
    ("90", "9", ALL_FOUR),
    ("J0", "10", ALL_FOUR),
    ("J2", "12", ALL_FOUR),
    ("J5", "15", &["FC0WEFJ", "FC0WFP"]),
];
const HTSOP_CANDIDATES: &[(&str, &str, bool)] = &[
    (
        "Package_SO",
        "HTSOP-8-1EP_3.9x4.9mm_P1.27mm_EP2.4x3.2mm",
        true,
    ),
    (
        "Package_SO",
        "HTSOP-8-1EP_3.9x4.9mm_P1.27mm_EP2.4x3.2mm_ThermalVias",
        true,
    ),
    (
        "Package_SO",
        "HTSOP-8-1EP_3.9x4.9mm_P0.65mm_EP2.4x3.2mm",
        false,
    ),
    (
        "Package_SO",
        "HTSOP-10-1EP_3.9x4.9mm_P1.27mm_EP2.4x3.2mm",
        false,
    ),
    (
        "Package_SO",
        "HTSOP-8-1EP_3.9x4.9mm_P1.27mm_EP2.95x4.9mm",
        false,
    ),
    ("TIARA", ROHM_TO252, false),
];
const TO252_CANDIDATES: &[(&str, &str, bool)] = &[
    ("TIARA", ROHM_TO252, true),
    ("TIARA", "ROHM_TO252-5_TabPin3_P1.14mm", false),
    ("TIARA", "ROHM_TO252-3_TabPin2_P1.27mm", false),
    ("Package_TO_SOT_SMD", "TO-252-4", false),
    ("Package_TO_SOT_SMD", "TO-252-5_TabPin3", false),
    (
        "Package_SO",
        "HTSOP-8-1EP_3.9x4.9mm_P1.27mm_EP2.4x3.2mm",
        false,
    ),
];

struct RohmVariant {
    suffix: &'static str,
    current: &'static str,
    supply: &'static str,
    package: &'static str,
    sheet: &'static str,
    footprint: &'static str,
    filter: &'static str,
    candidates: &'static [(&'static str, &'static str, bool)],
}

const ROHM_VARIANTS: [RohmVariant; 4] = [
    RohmVariant {
        suffix: "GA3WEFJ",
        current: "300mA",
        supply: "4.5V to 14V",
        package: "HTSOP-J8 with output sense",
        sheet: "https://fscdn.rohm.com/en/products/databook/datasheet/ic/power/linear_regulator/bdxxga3wefj-e.pdf",
        footprint: ROHM_HTSOP,
        filter: ROHM_HTSOP_FILTER,
        candidates: HTSOP_CANDIDATES,
    },
    RohmVariant {
        suffix: "GA5WEFJ",
        current: "500mA",
        supply: "4.5V to 14V",
        package: "HTSOP-J8 with output sense",
        sheet: "https://fscdn.rohm.com/en/products/databook/datasheet/ic/power/linear_regulator/bdxxga5wefj-e.pdf",
        footprint: ROHM_HTSOP,
        filter: ROHM_HTSOP_FILTER,
        candidates: HTSOP_CANDIDATES,
    },
    RohmVariant {
        suffix: "FC0WEFJ",
        current: "1A",
        supply: "VOUT + 1V to 26.5V",
        package: "HTSOP-J8",
        sheet: "https://fscdn.rohm.com/en/products/databook/datasheet/ic/power/linear_regulator/bdxxfc0wefj-e.pdf",
        footprint: ROHM_HTSOP,
        filter: ROHM_HTSOP_FILTER,
        candidates: HTSOP_CANDIDATES,
    },
    RohmVariant {
        suffix: "FC0WFP",
        current: "1A",
        supply: "VOUT + 1V to 26.5V",
        package: "TO252-5, 1.27mm pitch, grounded fin",
        sheet: "https://fscdn.rohm.com/en/products/databook/datasheet/ic/power/linear_regulator/bdxxfc0wefj-e.pdf",
        footprint: "TIARA:ROHM_TO252-5_TabPin3_P1.27mm",
        filter: ROHM_TO252,
        candidates: TO252_CANDIDATES,
    },
];

fn rohm_variant(suffix: &str) -> Result<&'static RohmVariant, String> {
    ROHM_VARIANTS
        .iter()
        .find(|variant| variant.suffix == suffix)
        .ok_or_else(|| format!("unknown ROHM variant {suffix}"))
}

fn check_rohm_metadata(item: &Item, volts: &str, want: &RohmVariant) -> Result<(), String> {
    let name = item.name.as_str();
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(format!("{name} is not a symbol"));
    };
    let description = format!(
        "{} LDO, {volts}V fixed output, {} input, enable, overcurrent protection and thermal shutdown, {}",
        want.current, want.supply, want.package
    );
    let fields = [
        ("Reference", "U"),
        ("Value", name),
        ("Footprint", want.footprint),
        ("Datasheet", want.sheet),
        ("Description", description.as_str()),
        ("ki_keywords", ROHM_KEYWORDS),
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

#[test]
fn rohm_ga_and_fc0_ldos_keep_ratings_sheets_and_package_filters() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Regulator_Linear.kicad_sym");
    let items = files::load(&path, None)?;
    let mut seen = std::collections::HashSet::new();
    for (code, volts, suffixes) in ROHM_CODES {
        for suffix in suffixes {
            let name = format!("BD{code}{suffix}");
            if !seen.insert(name.clone()) {
                return Err(format!("{name} is expected twice"));
            }
            let mut matches = items.iter().filter(|item| item.name == name);
            let item = matches.next().ok_or_else(|| format!("{name} is missing"))?;
            if matches.next().is_some() {
                return Err(format!("{name} appears twice"));
            }
            check_rohm_metadata(item, volts, rohm_variant(suffix)?)?;
            // HTSOP-J8 NC pins 4, 6 and 7 stay stacked on GND, which ROHM permits.
            check_pins(item)?;
        }
    }
    if seen.len() != 44 {
        return Err(format!("expected 44 ROHM LDOs, listed {}", seen.len()));
    }
    Ok(())
}

#[test]
fn rohm_to252_5_top_view_follows_rohm_land_pattern() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/TIARA.pretty")
        .join(format!("{ROHM_TO252}.kicad_mod"));
    let items = files::load(&path, None)?;
    let Asset::Footprint(model) = &items.first().ok_or("missing ROHM TO252-5")?.asset else {
        return Err("expected ROHM TO252-5 footprint".into());
    };
    let pads: Vec<_> = model
        .pads
        .iter()
        .filter(|pad| !pad.number.trim().is_empty())
        .collect();
    if pads.len() != 5 {
        return Err(format!("expected 5 numbered pads, found {}", pads.len()));
    }
    // KiCad y grows downwards: leads at the bottom, pin 1 lower left. Copper
    // spans 11mm: 7mm fin, 1.5mm gap, 2.5mm leads, centred on its extents.
    // Lead 3 is trimmed and NC, so pad 3 is the grounded fin alone.
    let expected = [
        ("1", [-2.54, 4.25], [0.76, 2.5]),
        ("2", [-1.27, 4.25], [0.76, 2.5]),
        ("3", [0.0, -2.0], [7.0, 7.0]),
        ("4", [1.27, 4.25], [0.76, 2.5]),
        ("5", [2.54, 4.25], [0.76, 2.5]),
    ];
    for (number, at, size) in expected {
        let mut found = pads.iter().filter(|pad| pad.number == number);
        let pad = found
            .next()
            .ok_or_else(|| format!("missing pad {number}"))?;
        if found.next().is_some() {
            return Err(format!("pad {number} appears twice"));
        }
        if pad.shape != "rect"
            || !pad.layers.iter().any(|layer| layer == "F.Cu")
            || !pad.layers.iter().any(|layer| layer == "F.Mask")
            || pad.layers.iter().any(|layer| layer == "F.Paste") != (number != "3")
        {
            return Err(format!("pad {number} has unexpected shape or layers"));
        }
        let actual = [
            pad.position_mm[0],
            pad.position_mm[1],
            pad.size_mm[0],
            pad.size_mm[1],
        ];
        let wanted = [at[0], at[1], size[0], size[1]];
        if actual
            .iter()
            .zip(wanted)
            .any(|(got, want)| (got - want).abs() > 1e-6)
        {
            return Err(format!("pad {number}: {actual:?} != {wanted:?}"));
        }
    }
    Ok(())
}
