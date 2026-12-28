use super::*;
use crate::{Edit, Editor};
use tiara_circuit::{
    library_symbol, netlist,
    schematic_document::{Part, Point},
};
use tiara_core::macro_file;

type NegRole = (&'static str, &'static str, &'static str);

/// Pad number, pin name and electrical role of each 79xx TO-220 terminal.
const NEG_ROLES: [NegRole; 3] = [
    ("1", "GND", "power_in"),
    ("2", "VI", "power_in"),
    ("3", "VO", "power_out"),
];

/// VI is left, GND is above and VO is right.
const NEG_ORDER: [&str; 3] = ["2", "1", "3"];

fn neg_pad(part: &Part, number: &str) -> Result<Point, String> {
    part.pin_places()
        .into_iter()
        .find(|(n, _)| *n == number)
        .map(|(_, at)| at)
        .ok_or_else(|| format!("missing pad {number}"))
}

/// Exactly three pads, each with the expected embedded name and role.
fn neg_terminals(part: &Part, name: &str) -> Result<(), String> {
    let pads = part.pin_places().len();
    if pads != 3 {
        return Err(format!("{name}: {pads} pads instead of 3"));
    }
    let body = library_symbol::embedded(part).ok_or_else(|| format!("{name}: lost symbol"))?;
    for (pad, label, role) in NEG_ROLES {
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

/// VI left and VO right on one row, GND above and between them.
/// Schematic coordinates grow downward. Returns VI, GND, VO.
fn neg_layout(part: &Part, name: &str) -> Result<[Point; 3], String> {
    let [input, ground, output] = [
        neg_pad(part, NEG_ORDER[0])?,
        neg_pad(part, NEG_ORDER[1])?,
        neg_pad(part, NEG_ORDER[2])?,
    ];
    if input.y != output.y || input.x >= output.x {
        return Err(format!(
            "{name}: VI {input:?} is not level with and left of VO {output:?}"
        ));
    }
    if ground.y >= input.y || ground.x <= input.x || ground.x >= output.x {
        return Err(format!(
            "{name}: GND {ground:?} is not above and between VI {input:?} and VO {output:?}"
        ));
    }
    Ok([input, ground, output])
}

/// Short wire stubs leading away from VI (left), GND (up) and VO (right).
const fn neg_stubs([input, ground, output]: [Point; 3]) -> [(Point, Point); 3] {
    [
        (input, Point::new(input.x - 4, input.y)),
        (ground, Point::new(ground.x, ground.y - 4)),
        (output, Point::new(output.x + 4, output.y)),
    ]
}

fn neg_reopen(editor: &mut Editor, name: &str, pads: [Point; 3]) -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("neg79.tsm");
    editor.save(&path)?;
    let doc = macro_file::read(&path)
        .map_err(|why| why.to_string())?
        .circuit;
    let parts = doc.parts();
    assert_eq!(parts.len(), 1, "{name}");
    let part = parts
        .first()
        .ok_or_else(|| format!("{name}: part lost on reopen"))?;
    neg_terminals(part, name)?;
    if neg_layout(part, name)? != pads {
        return Err(format!("{name}: VI/GND/VO pads moved on reopen"));
    }
    for ((pad, end), number) in neg_stubs(pads).into_iter().zip(NEG_ORDER) {
        let net =
            netlist::net_at(&doc, end).ok_or_else(|| format!("{name}: missing wire at {end:?}"))?;
        if !net.holds(pad) || net.pins != [(part.id, number.to_owned())] {
            return Err(format!(
                "{name}: wire at {end:?} should reach only pin {number}, got {:?}",
                net.pins
            ));
        }
    }
    Ok(())
}

fn check_pins(item: &Item) -> Result<(), String> {
    let name = &item.name;
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(name.clone());
    };
    assert_eq!(symbol.pins.len(), 3, "{name}");
    for (number, label, role) in NEG_ROLES {
        let pin = symbol
            .pins
            .iter()
            .find(|pin| pin.number == number)
            .ok_or_else(|| format!("{name}: missing pin {number}"))?;
        assert_eq!(
            (pin.name.as_str(), pin.electrical.as_str(), pin.hidden),
            (label, role, false),
            "{name} pin {number}"
        );
    }
    let entry = placement(item, 1, 1)?;
    let mut editor = Editor::default();
    let state = editor.place_model(&entry, Point::new(40, 40))?;
    let part = state
        .parts
        .first()
        .ok_or_else(|| format!("{name}: nothing placed"))?;
    neg_terminals(part, name)?;
    let pads = neg_layout(part, name)?;
    for (from, to) in neg_stubs(pads) {
        editor.edit(Edit::Wire { from, to })?;
    }
    neg_reopen(&mut editor, name, pads)
}

use std::collections::BTreeSet;

const THT: &str = "Package_TO_SOT_THT";
const SMD: &str = "Package_TO_SOT_SMD";
const ST: &str = "https://www.st.com/resource/en/datasheet/l79.pdf";
const ONSEMI: &str = "https://www.onsemi.com/download/data-sheet/pdf/mc7900-d.pdf";
const ONSEMI_M: &str = "https://www.onsemi.com/download/data-sheet/pdf/mc79m00-d.pdf";
// Fairchild LM79XX covers all nine LM79 outputs, including -5V.
const FAIRCHILD: &str = "https://www.microelectronicash.com/downloads/LM7909T.pdf";
const TI_M: &str = "https://www.mouser.com/datasheet/2/282/snos553c-71195.pdf";
const TO220_FILTER: &str = "TO?220?3_*";
const TO220_TO263_FILTER: &str = "TO?220?3_* TO?263?2";
const D2PAK: &[&str] = &[
    "L7905", "L7912", "MC7905", "MC7908", "MC7912", "MC7915", "MC7924",
];
const VERIFY_ORDER: &[&str] = &["MC7905.2", "MC7908", "MC7924"];
const DISCONTINUED: &[&str] = &["MC79M05_TO220", "MC79M08_TO220"];

enum Fit {
    Tab,
    D2pak,
    Never,
}

// TO-220-3 in any lead form, TO-263-2 only for D2PAK codes, never other
// lead counts, tab pads or the insulated TO-220F body.
const CANDIDATES: [(&str, &str, Fit); 9] = [
    (THT, "TO-220-3_Vertical", Fit::Tab),
    (THT, "TO-220-3_Horizontal_TabDown", Fit::Tab),
    (THT, "TO-220-3_Horizontal_TabUp", Fit::Tab),
    (THT, "TO-220-2_Vertical", Fit::Never),
    (THT, "TO-220-4_Vertical", Fit::Never),
    (THT, "TO-220F-3_Vertical", Fit::Never),
    (SMD, "TO-263-2", Fit::D2pak),
    (SMD, "TO-263-2_TabPin1", Fit::Never),
    (SMD, "TO-263-3_TabPin4", Fit::Never),
];

struct Family {
    prefix: &'static str,
    suffix: &'static str,
    codes: &'static [&'static str],
    current: &'static str,
    sheet: &'static str,
}

const FAMILIES: [Family; 5] = [
    Family {
        prefix: "L79",
        suffix: "",
        codes: &["05", "08", "12", "15"],
        current: "1.5A",
        sheet: ST,
    },
    Family {
        prefix: "LM79",
        suffix: "_TO220",
        codes: &["05", "06", "08", "09", "10", "12", "15", "18", "24"],
        current: "1A",
        sheet: FAIRCHILD,
    },
    Family {
        prefix: "LM79M",
        suffix: "_TO220",
        codes: &["05", "12", "15"],
        current: "500mA",
        sheet: TI_M,
    },
    Family {
        prefix: "MC79",
        suffix: "",
        codes: &["05", "05.2", "06", "08", "12", "15", "18", "24"],
        current: "1A",
        sheet: ONSEMI,
    },
    Family {
        prefix: "MC79M",
        suffix: "_TO220",
        codes: &["05", "08", "12", "15"],
        current: "500mA",
        sheet: ONSEMI_M,
    },
];

fn input_limit(name: &str) -> &'static str {
    match name {
        "MC7924" => "-40V",
        "LM79M05_TO220" => "-25V",
        "LM7905_TO220" => "-35V (Fairchild) or -25V (TI)",
        _ => "-35V",
    }
}

fn order_note(name: &str) -> &'static str {
    if VERIFY_ORDER.contains(&name) {
        ", verify order code"
    } else if DISCONTINUED.contains(&name) {
        ", discontinued TO-220 codes"
    } else {
        ""
    }
}

fn check_item(item: &Item, family: &Family, code: &str) -> Result<(), String> {
    let name = item.name.as_str();
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(format!("{name} is not a symbol"));
    };
    assert_eq!(symbol.field("Reference"), "U", "{name}");
    assert_eq!(symbol.field("Value"), name, "{name}");
    check_pins(item)?;

    let volts = code.trim_start_matches('0');
    let d2pak = D2PAK.contains(&name);
    let (package, filter) = if d2pak {
        ("TO-220/TO-263", TO220_TO263_FILTER)
    } else {
        ("TO-220", TO220_FILTER)
    };
    let current = family.current;
    let limit = input_limit(name);
    let note = order_note(name);
    assert_eq!(
        symbol.field("Description"),
        format!(
            "{current} negative linear regulator, fixed output -{volts}V, absolute maximum input {limit}, {package}{note}"
        ),
        "{name}"
    );
    assert_eq!(symbol.field("Datasheet"), family.sheet, "{name}");
    assert_eq!(
        symbol.field("ki_keywords"),
        format!("Voltage Regulator {current} Negative"),
        "{name}"
    );
    let footprint = if family.suffix.is_empty() {
        String::new()
    } else {
        format!("{THT}:TO-220-3_Vertical")
    };
    assert_eq!(symbol.field("Footprint"), footprint, "{name}");

    assert_eq!(symbol.field("ki_fp_filters"), filter, "{name}");
    let filters = FootprintFilters::parse(symbol.field("ki_fp_filters"))
        .map_err(|why| format!("{name}: {why}"))?;
    for (library, candidate, fit) in CANDIDATES {
        let accepted = match fit {
            Fit::Tab => true,
            Fit::D2pak => d2pak,
            Fit::Never => false,
        };
        assert_eq!(
            filters.matches(library, candidate),
            accepted,
            "{name}: {library}:{candidate}"
        );
    }
    Ok(())
}

#[test]
fn negative_power_regulators_follow_family_datasheets() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Regulator_Linear.kicad_sym");
    let items = files::load(&path, None)?;
    let mut names = BTreeSet::new();
    for family in &FAMILIES {
        for &code in family.codes {
            let name = format!("{}{code}{}", family.prefix, family.suffix);
            let mut matches = items.iter().filter(|item| item.name == name);
            let item = matches.next().ok_or_else(|| format!("{name} is missing"))?;
            assert!(matches.next().is_none(), "{name} appears twice");
            assert!(names.insert(item.name.as_str()), "{name} listed twice");
            check_item(item, family, code)?;
        }
    }
    assert_eq!(names.len(), 28);
    Ok(())
}
