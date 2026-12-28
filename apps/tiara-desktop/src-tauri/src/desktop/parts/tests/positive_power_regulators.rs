use super::*;
use crate::{Edit, Editor};
use std::collections::BTreeSet;
use tiara_circuit::{
    library_symbol, netlist,
    schematic_document::{Part, Point},
};
use tiara_core::macro_file;

/// Pad number, short name, full name and electrical role of each 78xx terminal.
const POS_ROLES: [(&str, &str, &str, &str); 3] = [
    ("1", "VI", "IN", "power_in"),
    ("2", "GND", "GND", "power_in"),
    ("3", "VO", "OUT", "power_out"),
];

/// VI is left, GND is below and VO is right.
const POS_ORDER: [&str; 3] = ["1", "2", "3"];

const fn pos_label(full_names: bool, short: &'static str, full: &'static str) -> &'static str {
    if full_names { full } else { short }
}

fn pos_pad(part: &Part, number: &str) -> Result<Point, String> {
    part.pin_places()
        .into_iter()
        .find(|(n, _)| *n == number)
        .map(|(_, at)| at)
        .ok_or_else(|| format!("missing pad {number}"))
}

/// Exactly three pads, each with the expected embedded name and role.
fn pos_terminals(part: &Part, name: &str, full_names: bool) -> Result<(), String> {
    let pads = part.pin_places().len();
    if pads != 3 {
        return Err(format!("{name}: {pads} pads instead of 3"));
    }
    let body = library_symbol::embedded(part).ok_or_else(|| format!("{name}: lost symbol"))?;
    for (pad, short, full, role) in POS_ROLES {
        let label = pos_label(full_names, short, full);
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
fn pos_layout(part: &Part, name: &str) -> Result<[Point; 3], String> {
    let [input, ground, output] = [
        pos_pad(part, POS_ORDER[0])?,
        pos_pad(part, POS_ORDER[1])?,
        pos_pad(part, POS_ORDER[2])?,
    ];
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
const fn pos_stubs([input, ground, output]: [Point; 3]) -> [(Point, Point); 3] {
    [
        (input, Point::new(input.x - 4, input.y)),
        (ground, Point::new(ground.x, ground.y + 4)),
        (output, Point::new(output.x + 4, output.y)),
    ]
}

fn pos_reopen(
    editor: &mut Editor,
    name: &str,
    full_names: bool,
    pads: [Point; 3],
) -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("pos78.tsm");
    editor.save(&path)?;
    let doc = macro_file::read(&path)
        .map_err(|why| why.to_string())?
        .circuit;
    let parts = doc.parts();
    assert_eq!(parts.len(), 1, "{name}");
    let part = parts
        .first()
        .ok_or_else(|| format!("{name}: part lost on reopen"))?;
    pos_terminals(part, name, full_names)?;
    assert_eq!(
        pos_layout(part, name)?,
        pads,
        "{name}: pads moved on reopen"
    );
    for ((pad, end), number) in pos_stubs(pads).into_iter().zip(POS_ORDER) {
        let net =
            netlist::net_at(&doc, end).ok_or_else(|| format!("{name}: missing wire at {end:?}"))?;
        assert!(
            net.holds(pad),
            "{name}: wire at {end:?} misses pad {number}"
        );
        assert_eq!(
            net.pins,
            [(part.id, number.to_owned())],
            "{name}: wire at {end:?} should reach only pin {number}"
        );
    }
    Ok(())
}

fn check_pins(item: &Item, full_names: bool) -> Result<(), String> {
    let name = &item.name;
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(format!("{name}: not a symbol"));
    };
    assert_eq!(symbol.pins.len(), 3, "{name}");
    for (number, short, full, role) in POS_ROLES {
        let label = pos_label(full_names, short, full);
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
    pos_terminals(part, name, full_names)?;
    let pads = pos_layout(part, name)?;
    for (from, to) in pos_stubs(pads) {
        editor.edit(Edit::Wire { from, to })?;
    }
    pos_reopen(&mut editor, name, full_names, pads)
}

use Package::{Sot223H2, To220, To252, To263};

const THT: &str = "Package_TO_SOT_THT";
const SMD: &str = "Package_TO_SOT_SMD";
const L78: &str = "https://www.st.com/resource/en/datasheet/l78.pdf";
const LF: &str = "https://www.st.com/resource/en/datasheet/lfxx.pdf";
// LF47 is 4.75V and appears only in the legacy ST order table.
const OLD_LF: &str = "https://cdn.soselectronic.com/productdata/52/e9/ef09be00/lf-33-cpt.pdf";
const KF: &str = "https://www.st.com/resource/en/datasheet/kfxx.pdf";
const LM78: &str = "https://www.farnell.com/datasheets/94418.pdf";
const LM78M: &str = "https://www.ti.com/lit/ds/symlink/lm78m.pdf";
const MC78M: &str = "https://www.onsemi.com/download/data-sheet/pdf/mc78m00-d.pdf";
const KA78M: &str = "https://www.onsemi.com/download/data-sheet/pdf/mc78m05-d.pdf";
const LM341: &str = "https://www.ti.com/lit/ds/symlink/lm341.pdf";
const LM2931: &str = "https://www.ti.com/lit/ds/symlink/lm2931-n.pdf";
const LM2937: &str = "https://www.ti.com/lit/ds/symlink/lm2937.pdf";
const LP2950: &str = "https://www.onsemi.com/download/data-sheet/pdf/lp2950-d.pdf";
const SPX2920: &str = "https://datasheet.octopart.com/SPX2920T-3.3-Sipex-datasheet-180796530.pdf";
const AZ1117: &str = "https://www.diodes.com/assets/Datasheets/AZ1117C.pdf";

const ABS_35V: Option<&str> = Some("absolute maximum input 35V");
const ABS_40V: &str = "absolute maximum input 40V";
const HIGH_INPUT: &[&str] = &["L7824", "LM7824_TO220"];
const VERIFY_ORDER: &[&str] = &[
    "LM341T-12_TO220",
    "LM2931-3.3_TO220",
    "LF15_TO220",
    "LF18_TO220",
    "LF25_TO220",
    "LF47_TO220",
    "LF80_TO220",
    "LF85_TO220",
    "LF120_TO220",
    "LF47_TO252",
    "LF90_TO252",
];
// Stands for the rated output, such as 3.3V, inside a keyword template.
const OUTPUT: char = '%';

#[derive(Clone, Copy, PartialEq, Eq)]
enum Package {
    To220,
    To263,
    To252,
    Sot223H2,
}

impl Package {
    const fn label(self) -> &'static str {
        match self {
            Self::To220 => "TO-220",
            Self::To263 => "TO-263",
            Self::To252 => "TO-252",
            Self::Sot223H2 => "SOT-223 H2, ground tab",
        }
    }

    const fn filter(self) -> &'static str {
        match self {
            Self::To220 => "TO?220?3_*",
            Self::To263 => "TO?263?2",
            Self::To252 => "TO?252?2",
            Self::Sot223H2 => "SOT?223?3_TabPin2",
        }
    }

    const fn footprint(self) -> &'static str {
        match self {
            Self::To220 => "Package_TO_SOT_THT:TO-220-3_Vertical",
            Self::To263 => "Package_TO_SOT_SMD:TO-263-2",
            Self::To252 => "Package_TO_SOT_SMD:TO-252-2",
            Self::Sot223H2 => "Package_TO_SOT_SMD:SOT-223-3_TabPin2",
        }
    }
}

// TO-220-3 in any lead form, TO-263-2 and TO-252-2 with the tab on pad 2,
// SOT-223 with the tab on pin 2, never other lead counts or TO-220F.
const CANDIDATES: [(&str, &str, Option<Package>); 13] = [
    (THT, "TO-220-3_Vertical", Some(To220)),
    (THT, "TO-220-3_Horizontal_TabDown", Some(To220)),
    (THT, "TO-220-3_Horizontal_TabUp", Some(To220)),
    (THT, "TO-220-2_Vertical", None),
    (THT, "TO-220-4_Vertical", None),
    (THT, "TO-220F-3_Vertical", None),
    (SMD, "TO-263-2", Some(To263)),
    (SMD, "TO-263-2_TabPin1", None),
    (SMD, "TO-263-3_TabPin4", None),
    (SMD, "TO-252-2", Some(To252)),
    (SMD, "TO-252-2_TabPin1", None),
    (SMD, "SOT-223-3_TabPin2", Some(Sot223H2)),
    (SMD, "SOT-223-3_TabPin4", None),
];

struct Form {
    suffix: &'static str,
    packages: &'static [Package],
}

const ONLY_TO220: &[Form] = &[Form {
    suffix: "_TO220",
    packages: &[To220],
}];
const ONLY_TO252: &[Form] = &[Form {
    suffix: "_TO252",
    packages: &[To252],
}];
const TO220_AND_TO252: &[Form] = &[
    Form {
        suffix: "_TO220",
        packages: &[To220],
    },
    Form {
        suffix: "_TO252",
        packages: &[To252],
    },
];

struct Family {
    prefix: &'static str,
    codes: &'static [&'static str],
    forms: &'static [Form],
    tenths: bool,
    head: &'static str,
    rating: Option<&'static str>,
    keywords: &'static str,
    sheet: &'static str,
    full_names: bool,
    footprint: bool,
}

const FAMILIES: [Family; 13] = [
    Family {
        prefix: "L78",
        codes: &["05", "06", "08", "09", "12", "15", "18", "24", "85"],
        forms: &[Form {
            suffix: "",
            packages: &[To220, To263],
        }],
        tenths: false,
        head: "1.5A positive linear regulator",
        rating: ABS_35V,
        keywords: "Voltage Regulator 1.5A Positive",
        sheet: L78,
        full_names: true,
        footprint: false,
    },
    Family {
        prefix: "LM78",
        codes: &["05", "06", "08", "09", "10", "12", "15", "18", "24"],
        forms: ONLY_TO220,
        tenths: false,
        head: "1A positive linear regulator",
        rating: ABS_35V,
        keywords: "Voltage Regulator 1A Positive",
        sheet: LM78,
        full_names: false,
        footprint: true,
    },
    Family {
        prefix: "LM341T-",
        codes: &["05", "12", "15"],
        forms: ONLY_TO220,
        tenths: false,
        head: "500mA positive linear regulator",
        rating: ABS_35V,
        keywords: "Voltage Regulator 500mA Positive",
        sheet: LM341,
        full_names: false,
        footprint: true,
    },
    Family {
        prefix: "LM78M",
        codes: &["05"],
        forms: TO220_AND_TO252,
        tenths: false,
        head: "500mA positive linear regulator",
        rating: ABS_35V,
        keywords: "Voltage Regulator 500mA Positive",
        sheet: LM78M,
        full_names: false,
        footprint: true,
    },
    Family {
        prefix: "MC78M",
        codes: &["05"],
        forms: ONLY_TO252,
        tenths: false,
        head: "500mA positive linear regulator",
        rating: ABS_35V,
        keywords: "Voltage Regulator 500mA Positive",
        sheet: MC78M,
        full_names: false,
        footprint: true,
    },
    Family {
        prefix: "KA78M",
        codes: &["05"],
        forms: ONLY_TO252,
        tenths: false,
        head: "500mA positive linear regulator",
        rating: ABS_35V,
        keywords: "Voltage Regulator 500mA Positive",
        sheet: KA78M,
        full_names: false,
        footprint: true,
    },
    Family {
        prefix: "KF",
        codes: &["25", "33", "50", "80"],
        forms: &[Form {
            suffix: "BDT",
            packages: &[To252],
        }],
        tenths: true,
        head: "500mA low dropout regulator",
        rating: Some("maximum operating input 20V"),
        keywords: "Voltage Regulator 500mA Positive",
        sheet: KF,
        full_names: false,
        footprint: true,
    },
    Family {
        prefix: "LF",
        codes: &[
            "15", "18", "25", "33", "47", "50", "60", "80", "85", "90", "120",
        ],
        forms: TO220_AND_TO252,
        tenths: true,
        head: "500mA low dropout regulator",
        rating: None,
        keywords: "LDO regulator voltage",
        sheet: LF,
        full_names: false,
        footprint: true,
    },
    Family {
        prefix: "LM2931-",
        codes: &["3.3", "5.0"],
        forms: ONLY_TO220,
        tenths: false,
        head: "100mA low dropout regulator",
        rating: Some("maximum operating input 26V"),
        keywords: "Low Dropout Voltage Regulator 100mA Positive",
        sheet: LM2931,
        full_names: false,
        footprint: true,
    },
    Family {
        prefix: "LM2937xT",
        codes: &[""],
        forms: &[Form {
            suffix: "",
            packages: &[To220],
        }],
        tenths: false,
        head: "500mA low dropout regulator",
        rating: Some("maximum operating input 26V"),
        keywords: "Voltage Regulator Low Dropout Positive LDO",
        sheet: LM2937,
        full_names: false,
        footprint: true,
    },
    Family {
        prefix: "LP2950-",
        codes: &["3.0", "3.3", "5.0"],
        forms: ONLY_TO252,
        tenths: false,
        head: "100mA micropower regulator",
        rating: Some("absolute maximum input 30V"),
        keywords: "Micropower Voltage Regulator 100mA Positive",
        sheet: LP2950,
        full_names: false,
        footprint: true,
    },
    Family {
        prefix: "SPX2920U-",
        codes: &["3.3", "5.0"],
        forms: ONLY_TO220,
        tenths: false,
        head: "400mA low dropout regulator",
        rating: Some("absolute maximum input 20V"),
        keywords: "REGULATOR LDO %",
        sheet: SPX2920,
        full_names: false,
        footprint: true,
    },
    Family {
        prefix: "AZ1117CH2-",
        codes: &["1.2", "1.5", "1.8", "2.5", "3.3", "5.0"],
        forms: &[Form {
            suffix: "",
            packages: &[Sot223H2],
        }],
        tenths: false,
        head: "Low dropout regulator",
        rating: Some("maximum operating input 15V"),
        keywords: "low-dropout positive",
        sheet: AZ1117,
        full_names: true,
        footprint: true,
    },
];

// A name code in volts, or in tenths of a volt, without padding zeros.
fn volts(code: &str, tenths: bool) -> String {
    let (whole, fraction) = if tenths {
        code.split_at(code.len().saturating_sub(1))
    } else {
        code.split_once('.').unwrap_or((code, ""))
    };
    let whole = match whole.trim_start_matches('0') {
        "" => "0",
        digits => digits,
    };
    match fraction.trim_end_matches('0') {
        "" => whole.to_owned(),
        fraction => format!("{whole}.{fraction}"),
    }
}

fn output_text(name: &str, code: &str, tenths: bool) -> String {
    if code.is_empty() {
        "by suffix".to_owned()
    } else if name == "L7885" {
        "8.5V".to_owned()
    } else if name.starts_with("LF47_") {
        "4.75V".to_owned()
    } else {
        format!("{}V", volts(code, tenths))
    }
}

// L78 symbols cover TO-220 always, TO-263 except 8.5V and 18V, TO-252 at 5V.
fn packages_for(name: &str, form: &Form) -> &'static [Package] {
    if name == "L7805" {
        &[To220, To263, To252]
    } else if ["L7818", "L7885"].contains(&name) {
        &[To220]
    } else {
        form.packages
    }
}

fn check_item(item: &Item, family: &Family, form: &Form, code: &str) -> Result<(), String> {
    let name = item.name.as_str();
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(format!("{name} is not a symbol"));
    };
    assert_eq!(symbol.field("Reference"), "U", "{name}");
    assert_eq!(symbol.field("Value"), name, "{name}");
    check_pins(item, family.full_names)?;

    let output = output_text(name, code, family.tenths);
    let packages = packages_for(name, form);
    let package = packages
        .iter()
        .copied()
        .map(Package::label)
        .collect::<Vec<_>>()
        .join("/");
    let patterns = packages
        .iter()
        .copied()
        .map(Package::filter)
        .collect::<Vec<_>>()
        .join(" ");
    let rating = if HIGH_INPUT.contains(&name) {
        Some(ABS_40V)
    } else {
        family.rating
    };
    let rating = rating.map_or_else(String::new, |rating| format!("{rating}, "));
    let note = if VERIFY_ORDER.contains(&name) {
        ", verify order code"
    } else {
        ""
    };
    assert_eq!(
        symbol.field("Description"),
        format!(
            "{}, fixed output {output}, {rating}{package}{note}",
            family.head
        ),
        "{name}"
    );
    let sheet = if name.starts_with("LF47_") {
        OLD_LF
    } else {
        family.sheet
    };
    assert_eq!(symbol.field("Datasheet"), sheet, "{name}");
    assert_eq!(
        symbol.field("ki_keywords"),
        family.keywords.replace(OUTPUT, &output),
        "{name}"
    );
    let footprint = match packages {
        [only] if family.footprint => only.footprint(),
        _ => "",
    };
    assert_eq!(symbol.field("Footprint"), footprint, "{name}");

    assert_eq!(symbol.field("ki_fp_filters"), patterns, "{name}");
    let filters = FootprintFilters::parse(symbol.field("ki_fp_filters"))
        .map_err(|why| format!("{name}: {why}"))?;
    for (library, candidate, fit) in CANDIDATES {
        let accepted = fit.is_some_and(|fit| packages.contains(&fit));
        assert_eq!(
            filters.matches(library, candidate),
            accepted,
            "{name}: {library}:{candidate}"
        );
    }
    Ok(())
}

#[test]
fn positive_power_regulators_follow_family_datasheets() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Regulator_Linear.kicad_sym");
    let items = files::load(&path, None)?;
    let mut names = BTreeSet::new();
    for family in &FAMILIES {
        for form in family.forms {
            for &code in family.codes {
                let name = format!("{}{code}{}", family.prefix, form.suffix);
                let mut matches = items.iter().filter(|item| item.name == name);
                let item = matches.next().ok_or_else(|| format!("{name} is missing"))?;
                assert!(matches.next().is_none(), "{name} appears twice");
                assert!(names.insert(item.name.as_str()), "{name} listed twice");
                check_item(item, family, form, code)?;
            }
        }
    }
    assert_eq!(names.len(), 65);
    Ok(())
}
