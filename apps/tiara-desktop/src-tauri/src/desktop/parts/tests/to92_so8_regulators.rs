use super::*;
use crate::{Edit, Editor};
use tiara_circuit::{
    library_symbol, netlist,
    schematic_document::{Part, Point},
};
use tiara_core::macro_file;

/// Pad number, pin name, electrical role and hidden flag.
type Mc78Role = (&'static str, &'static str, &'static str, bool);

const MC78_SO8: [Mc78Role; 8] = [
    ("1", "OUT", "power_out", false),
    ("2", "GND", "passive", true),
    ("3", "GND", "passive", true),
    ("4", "NC", "no_connect", true),
    ("5", "NC", "no_connect", true),
    ("6", "GND", "passive", true),
    ("7", "GND", "power_in", false),
    ("8", "IN", "power_in", false),
];
const MC78_TO92: [Mc78Role; 3] = [
    ("1", "VO", "power_out", false),
    ("2", "GND", "power_in", false),
    ("3", "VI", "power_in", false),
];
const MC78_SO8_GROUND: &[&str] = &["2", "3", "6", "7"];
const MC78_TO92_GROUND: &[&str] = &["2"];

const fn mc78_roles(so8: bool) -> &'static [Mc78Role] {
    if so8 { &MC78_SO8 } else { &MC78_TO92 }
}

/// Input pad, ground pads (sorted) and output pad.
const fn mc78_io(so8: bool) -> (&'static str, &'static [&'static str], &'static str) {
    if so8 {
        ("8", MC78_SO8_GROUND, "1")
    } else {
        ("3", MC78_TO92_GROUND, "1")
    }
}

fn mc78_pad(part: &Part, number: &str) -> Result<Point, String> {
    part.pin_places()
        .into_iter()
        .find(|(n, _)| *n == number)
        .map(|(_, at)| at)
        .ok_or_else(|| format!("missing pad {number}"))
}

/// Check every imported pad with its name, role and visibility.
fn mc78_import(item: &Item, so8: bool) -> Result<(), String> {
    let name = &item.name;
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(format!("{name}: not a symbol"));
    };
    let expected = mc78_roles(so8);
    if symbol.pins.len() != expected.len() {
        return Err(format!(
            "{name}: {} pins instead of {}",
            symbol.pins.len(),
            expected.len()
        ));
    }
    for &(number, label, role, hidden) in expected {
        let pin = symbol
            .pins
            .iter()
            .find(|pin| pin.number == number)
            .ok_or_else(|| format!("{name}: missing pin {number}"))?;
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

/// Placement drops NC pads and keeps the remaining names and roles.
fn mc78_placed(part: &Part, name: &str, so8: bool) -> Result<(), String> {
    let body = library_symbol::embedded(part).ok_or_else(|| format!("{name}: lost symbol"))?;
    let places = part.pin_places();
    let mut wired = 0;
    for &(number, label, role, _) in mc78_roles(so8) {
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
        wired += 1;
    }
    if places.len() != wired {
        return Err(format!(
            "{name}: {} pads placed instead of {wired}",
            places.len()
        ));
    }
    Ok(())
}

/// IN left, OUT right on one row, GND below and centred, all at equal reach.
/// Ground pads are stacked on one endpoint. Schematic y grows downward.
fn mc78_layout(part: &Part, name: &str, so8: bool) -> Result<[Point; 3], String> {
    let (input_pad, ground_pads, output_pad) = mc78_io(so8);
    let input = mc78_pad(part, input_pad)?;
    let output = mc78_pad(part, output_pad)?;
    let ground = mc78_pad(part, "2")?;
    for number in ground_pads {
        if mc78_pad(part, number)? != ground {
            return Err(format!("{name}: GND pad {number} not stacked on pad 2"));
        }
    }
    let reach = ground.x - input.x;
    if input.y != output.y
        || reach <= 0
        || output.x - ground.x != reach
        || ground.y - input.y != reach
    {
        return Err(format!(
            "{name}: IN {input:?}, GND {ground:?}, OUT {output:?} not left, below and right at equal reach"
        ));
    }
    Ok([input, ground, output])
}

/// Short wire stubs leading away from IN (left), GND (down) and OUT (right).
const fn mc78_stubs([input, ground, output]: [Point; 3]) -> [(Point, Point); 3] {
    [
        (input, Point::new(input.x - 4, input.y)),
        (ground, Point::new(ground.x, ground.y + 4)),
        (output, Point::new(output.x + 4, output.y)),
    ]
}

fn mc78_reopen(editor: &mut Editor, name: &str, so8: bool, pads: [Point; 3]) -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture
        .0
        .join(if so8 { "mc78_so8.tsm" } else { "mc78_to92.tsm" });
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
    mc78_placed(part, name, so8)?;
    if mc78_layout(part, name, so8)? != pads {
        return Err(format!("{name}: IN/GND/OUT positions changed on reopen"));
    }
    let (input, ground, output) = mc78_io(so8);
    let input = [input];
    let output = [output];
    let expected: [&[&str]; 3] = [&input, ground, &output];
    for ((at, end), numbers) in mc78_stubs(pads).into_iter().zip(expected) {
        let net =
            netlist::net_at(&doc, end).ok_or_else(|| format!("{name}: no wire at {end:?}"))?;
        let mut got: Vec<&str> = net
            .pins
            .iter()
            .filter(|(id, _)| *id == part.id)
            .map(|(_, n)| n.as_str())
            .collect();
        got.sort_unstable();
        if !net.holds(at) || got.len() != net.pins.len() || got != numbers {
            return Err(format!(
                "{name}: wire at {end:?} should reach exactly pins {numbers:?}, got {:?}",
                net.pins
            ));
        }
    }
    Ok(())
}

fn check_pins(item: &Item, so8: bool) -> Result<(), String> {
    let name = item.name.as_str();
    mc78_import(item, so8)?;
    let entry = placement(item, 1, 1)?;
    let mut editor = Editor::default();
    let state = editor.place_model(&entry, Point::new(40, 40))?;
    let part = state
        .parts
        .first()
        .ok_or_else(|| format!("{name}: nothing placed"))?;
    mc78_placed(part, name, so8)?;
    let pads = mc78_layout(part, name, so8)?;
    for (from, to) in mc78_stubs(pads) {
        editor.edit(Edit::Wire { from, to })?;
    }
    mc78_reopen(&mut editor, name, so8, pads)
}

const THT: &str = "Package_TO_SOT_THT";
const SMD: &str = "Package_TO_SOT_SMD";
const SO: &str = "Package_SO";
const SOIC8: &str = "SOIC-8_3.9x4.9mm_P1.27mm";
const TO92: &[&str] = &["TO-92_Inline", "TO-92_Inline_Wide"];
const SO8: &[&str] = &[SOIC8];
const BOTH: &[bool] = &[false, true];
const TENTHS: &[&str] = &["3.0", "3.3", "5.0"];
const POSITIVE: &str = "Voltage Regulator 100mA Positive";
const LINEAR: &str = "positive linear regulator";
const LDO: &str = "low dropout regulator";
const ST: &str = "https://www.st.com/resource/en/datasheet/l78l.pdf";
const ON: &str = "https://www.onsemi.com/download/data-sheet/pdf/mc78l00a-d.pdf";
const TI_78L: &str = "https://www.ti.com/lit/ds/symlink/lm78l.pdf";
const TI_2931: &str = "https://www.ti.com/lit/ds/symlink/lm2931-n.pdf";
const TI_2936: &str = "https://www.ti.com/lit/ds/symlink/lm2936.pdf";
const TI_2950: &str = "https://www.ti.com/lit/ds/symlink/lp2950.pdf";

// Packages absent from the ordering tables keep their symbols but state no rating.
const VERIFY: [&str; 8] = [
    "L78L10_SO8",
    "L78L10_TO92",
    "L78L18_TO92",
    "MC78L06_SO8",
    "MC78L06_TO92",
    "MC78L18_SO8",
    "MC78L24_SO8",
    "LM2936-3.0_TO92",
];
const OBSOLETE: &str = "LM2931AZ-5.0_TO92";

// Lookalikes with the wrong lead form, lead count, body, exposed pad or removed pin.
const CANDIDATES: [(&str, &str); 14] = [
    (THT, "TO-92"),
    (THT, "TO-92-2"),
    (THT, "TO-92L_Inline"),
    (THT, "TO-92_Inline"),
    (THT, "TO-92_Inline_Wide"),
    (THT, "TO-92_Inline_Horizontal1"),
    (THT, "TO-92_Wide"),
    (SMD, "SOT-23"),
    (SMD, "SOT-89-3"),
    (SO, SOIC8),
    (SO, "SOIC-8-1EP_3.9x4.9mm_P1.27mm_EP2.29x3mm"),
    (SO, "SOIC-8-N7_3.9x4.9mm_P1.27mm"),
    (SO, "SOIC-8_5.3x5.3mm_P1.27mm"),
    (SO, "SOIC-14_3.9x8.7mm_P1.27mm"),
];

#[derive(Clone, Copy)]
enum Rating {
    Absolute { onsemi: bool },
    Operating(u32),
}

// Name stem, datasheet, mA, type, rating, keywords, output codes, SO-8 flags.
struct Family(
    &'static str,
    &'static str,
    u32,
    &'static str,
    Rating,
    &'static str,
    &'static [&'static str],
    &'static [bool],
);

const FAMILIES: [Family; 7] = [
    Family(
        "L78L",
        ST,
        100,
        LINEAR,
        Rating::Absolute { onsemi: false },
        POSITIVE,
        &["05", "06", "08", "09", "10", "12", "15", "18", "24", "33"],
        BOTH,
    ),
    Family(
        "MC78L",
        ON,
        100,
        LINEAR,
        Rating::Absolute { onsemi: true },
        POSITIVE,
        &["05", "06", "08", "12", "15", "18", "24"],
        BOTH,
    ),
    Family(
        "LM78L",
        TI_78L,
        100,
        LINEAR,
        Rating::Operating(30),
        POSITIVE,
        &["05", "12"],
        BOTH,
    ),
    Family(
        "LP2950-",
        TI_2950,
        100,
        "micropower regulator",
        Rating::Operating(30),
        "Micropower Voltage Regulator 100mA Positive",
        TENTHS,
        &[false],
    ),
    Family(
        "LM2936-",
        TI_2936,
        50,
        "ultra-low quiescent current LDO",
        Rating::Operating(40),
        "linear regulator ldo fixed positive",
        TENTHS,
        &[false],
    ),
    Family(
        "LM2931-",
        TI_2931,
        100,
        LDO,
        Rating::Operating(26),
        POSITIVE,
        &["5.0"],
        &[true],
    ),
    Family(
        "LM2931AZ-",
        TI_2931,
        100,
        LDO,
        Rating::Operating(26),
        "REGULATOR LDO 5V",
        &["5.0"],
        &[false],
    ),
];

fn rating(rating: Rating, code: &str) -> Result<String, String> {
    let limit = match (rating, code) {
        (Rating::Operating(limit), _) => {
            return Ok(format!("maximum operating input {limit}V"));
        }
        (Rating::Absolute { .. }, "33" | "05" | "06" | "08" | "09") => 30,
        (Rating::Absolute { .. }, "12" | "15") | (Rating::Absolute { onsemi: true }, "18") => 35,
        (Rating::Absolute { .. }, "18" | "24") => 40,
        _ => return Err(format!("no absolute maximum for output {code}")),
    };
    Ok(format!("absolute maximum input {limit}V"))
}

// Returns whether the symbol is one whose package needs its order code verified.
fn check_symbol(items: &[Item], family: &Family, code: &str, so8: bool) -> Result<bool, String> {
    let &Family(stem, sheet, current, kind, limit, keywords, _, _) = family;
    let (package, body, footprint, accepted) = if so8 {
        ("SO8", "SO-8", format!("{SO}:{SOIC8}"), SO8)
    } else {
        ("TO92", "TO-92", format!("{THT}:TO-92_Inline"), TO92)
    };
    let filter = if so8 {
        "SOIC?8_3.9x4.9mm_P1.27mm"
    } else {
        "TO?92_Inline TO?92_Inline_Wide"
    };
    let name = format!("{stem}{code}_{package}");
    let mut matches = items.iter().filter(|item| item.name == name);
    let item = matches.next().ok_or_else(|| format!("{name} is missing"))?;
    assert!(matches.next().is_none(), "{name} appears twice");
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(format!("{name} is not a symbol"));
    };
    for (field, expected) in [
        ("Reference", "U"),
        ("Value", name.as_str()),
        ("Footprint", footprint.as_str()),
        ("Datasheet", sheet),
        ("ki_keywords", keywords),
        ("ki_fp_filters", filter),
    ] {
        assert_eq!(symbol.field(field), expected, "{name} {field}");
    }
    check_pins(item, so8)?;

    let volts = match code {
        "33" => "3.3",
        "5.0" if sheet == TI_2931 => "5",
        other => other.trim_start_matches('0'),
    };
    let head = format!("{current}mA {kind}, fixed output {volts}V");
    let unordered = VERIFY.contains(&name.as_str());
    let description = if unordered {
        format!("{head}, {body}, verify order code")
    } else {
        let note = if name == OBSOLETE {
            ", obsolete /NOPB"
        } else {
            ""
        };
        format!("{head}, {}, {body}{note}", rating(limit, code)?)
    };
    assert_eq!(symbol.field("Description"), description, "{name}");

    let filters = FootprintFilters::parse(symbol.field("ki_fp_filters"))
        .map_err(|why| format!("{name}: {why}"))?;
    for (library, candidate) in CANDIDATES {
        assert_eq!(
            filters.matches(library, candidate),
            accepted.contains(&candidate),
            "{name}: {library}:{candidate}"
        );
    }
    Ok(unordered)
}

#[test]
fn to92_and_so8_regulators_follow_family_datasheets() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Regulator_Linear.kicad_sym");
    let items = files::load(&path, None)?;
    let (mut checked, mut unordered) = (0, 0);
    for family @ Family(_, _, _, _, _, _, codes, packages) in &FAMILIES {
        for &code in *codes {
            for &so8 in *packages {
                if check_symbol(&items, family, code, so8)? {
                    unordered += 1;
                }
                checked += 1;
            }
        }
    }
    assert_eq!((checked, unordered), (46, VERIFY.len()));
    Ok(())
}
