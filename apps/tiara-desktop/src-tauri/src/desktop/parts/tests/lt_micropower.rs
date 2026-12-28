//! Positive and negative LT regulators with separate feedback and bypass terminals.

use super::enabled_ldo::{Candidates, Case, Pin, SOT, check_cases_with, import, pad, placed};
use super::*;
use crate::{Edit, Editor};
use tiara_circuit::{
    netlist,
    schematic_document::{Part, Point},
};
use tiara_core::macro_file;

/// Pad number with its column and row in 2.54 mm steps from the body centre, rows counted upward.
type Place = (&'static str, i64, i64);

/// A wired visible pad, its placed endpoint and the far end of its outward stub.
type Wired = (&'static str, Point, Point);

/// Raw pins as imported and the grid place of every visible pad.
struct Pins {
    raw: &'static [Pin],
    grid: &'static [Place],
}

const POWER_IN: &str = "power_in";
const POWER_OUT: &str = "power_out";
const INPUT: &str = "input";
const PASSIVE: &str = "passive";
const SHDN: &str = "~{SHDN}";

/// A visible raw pin with its number, case-sensitive name and electrical role.
const fn shown(number: &'static str, name: &'static str, role: &'static str) -> Pin {
    (number, name, role, false)
}

/// A hidden NC pad that placement must drop.
const fn nc(number: &'static str) -> Pin {
    (number, "NC", "no_connect", true)
}

/// LT1761 fixed outputs with SHDN left and BYP right.
static LT1761_FIXED: Pins = Pins {
    raw: &[
        shown("1", "VIN", POWER_IN),
        shown("2", "GND", POWER_IN),
        shown("3", SHDN, INPUT),
        shown("4", "BYP", PASSIVE),
        shown("5", "VOUT", POWER_OUT),
    ],
    grid: &[
        ("1", -4, 1),
        ("2", 0, -3),
        ("3", -4, 0),
        ("4", 4, 0),
        ("5", 4, 1),
    ],
};

/// LT1761-SD and `LT3014xS5` with SHDN left and ADJ right two rows below the power pads.
static LT1761_SD: Pins = Pins {
    raw: &[
        shown("1", "VIN", POWER_IN),
        shown("2", "GND", POWER_IN),
        shown("3", SHDN, INPUT),
        shown("4", "ADJ", INPUT),
        shown("5", "VOUT", POWER_OUT),
    ],
    grid: &[
        ("1", -4, 1),
        ("2", 0, -3),
        ("3", -4, -1),
        ("4", 4, -1),
        ("5", 4, 1),
    ],
};

/// LT1761-BYP without shutdown and with VOUT, BYP and ADJ stacked on the right.
static LT1761_BYP: Pins = Pins {
    raw: &[
        shown("1", "VIN", POWER_IN),
        shown("2", "GND", POWER_IN),
        shown("3", "BYP", PASSIVE),
        shown("4", "ADJ", INPUT),
        shown("5", "VOUT", POWER_OUT),
    ],
    grid: &[
        ("1", -4, 1),
        ("2", 0, -3),
        ("3", 4, 0),
        ("4", 4, -1),
        ("5", 4, 1),
    ],
};

/// MSOP-8 places shared by the adjustable and fixed LT1762 and LT1962.
const MSOP_GRID: &[Place] = &[
    ("1", 4, 2),
    ("2", 4, 1),
    ("3", 4, -1),
    ("4", 0, -3),
    ("5", -4, -1),
    ("8", -4, 2),
];

/// Adjustable MSOP-8 with ADJ on pad 2 and hidden NC pads 6 and 7.
static MSOP_ADJ: Pins = Pins {
    raw: &[
        shown("1", "OUT", POWER_OUT),
        shown("2", "ADJ", INPUT),
        shown("3", "BYP", PASSIVE),
        shown("4", "GND", POWER_IN),
        shown("5", SHDN, INPUT),
        nc("6"),
        nc("7"),
        shown("8", "IN", POWER_IN),
    ],
    grid: MSOP_GRID,
};

/// Fixed MSOP-8 with SENSE on pad 2 and hidden NC pads 6 and 7.
static MSOP_SENSE: Pins = Pins {
    raw: &[
        shown("1", "OUT", POWER_OUT),
        shown("2", "SENSE", INPUT),
        shown("3", "BYP", PASSIVE),
        shown("4", "GND", POWER_IN),
        shown("5", SHDN, INPUT),
        nc("6"),
        nc("7"),
        shown("8", "IN", POWER_IN),
    ],
    grid: MSOP_GRID,
};

/// LT1964-5 with GND above and the negative power pads on the lowest row.
static LT1964_FIXED: Pins = Pins {
    raw: &[
        shown("1", "GND", POWER_IN),
        shown("2", "VIN", POWER_IN),
        shown("3", "BYP", PASSIVE),
        shown("4", SHDN, INPUT),
        shown("5", "VOUT", POWER_OUT),
    ],
    grid: &[
        ("1", 0, 3),
        ("2", -4, -1),
        ("3", 4, 0),
        ("4", -4, 0),
        ("5", 4, -1),
    ],
};

/// LT1964-SD with GND above, SHDN left and ADJ right above the power pads.
static LT1964_SD: Pins = Pins {
    raw: &[
        shown("1", "GND", POWER_IN),
        shown("2", "VIN", POWER_IN),
        shown("3", SHDN, INPUT),
        shown("4", "ADJ", INPUT),
        shown("5", "VOUT", POWER_OUT),
    ],
    grid: &[
        ("1", 0, 3),
        ("2", -4, -1),
        ("3", -4, 0),
        ("4", 4, 0),
        ("5", 4, -1),
    ],
};

/// LT1964-BYP with GND above and ADJ, BYP and VOUT stacked downward on the right.
static LT1964_BYP: Pins = Pins {
    raw: &[
        shown("1", "GND", POWER_IN),
        shown("2", "VIN", POWER_IN),
        shown("3", "BYP", PASSIVE),
        shown("4", "ADJ", INPUT),
        shown("5", "VOUT", POWER_OUT),
    ],
    grid: &[
        ("1", 0, 3),
        ("2", -4, -1),
        ("3", 4, 0),
        ("4", 4, 1),
        ("5", 4, -1),
    ],
};

/// The stub leaves left, right, down or up away from the body side its pad sits on.
const fn stub_end(at: Point, col: i64, row: i64) -> Point {
    match (col.signum(), row.signum()) {
        (-1, _) => Point::new(at.x - 4, at.y),
        (1, _) => Point::new(at.x + 4, at.y),
        (_, -1) => Point::new(at.x, at.y + 4),
        _ => Point::new(at.x, at.y - 4),
    }
}

/// Every visible pad sits on its grid place at one common pitch with schematic y growing downward.
fn geometry(part: &Part, name: &str, layout: &Pins) -> Result<Vec<Wired>, String> {
    let count = part.pin_places().len();
    if count != layout.grid.len() {
        return Err(format!(
            "{name}: {count} pads placed instead of {}",
            layout.grid.len()
        ));
    }
    let at = layout
        .grid
        .iter()
        .map(|&(number, col, row)| pad(part, number).map(|point| (number, point, col, row)))
        .collect::<Result<Vec<_>, String>>()?;
    let (&(_, home, home_col, home_row), rest) = at
        .split_first()
        .ok_or_else(|| format!("{name}: no visible pads"))?;
    let pitch = rest
        .iter()
        .find(|&&(_, _, col, _)| col != home_col)
        .map_or(0, |&(_, point, col, _)| {
            (i64::from(point.x) - i64::from(home.x)) / (col - home_col)
        });
    if pitch <= 0 {
        return Err(format!("{name}: pads {at:?} share no common pitch"));
    }
    at.iter()
        .map(|&(number, point, col, row)| {
            let want = (
                i64::from(home.x) + pitch * (col - home_col),
                i64::from(home.y) - pitch * (row - home_row),
            );
            if (i64::from(point.x), i64::from(point.y)) == want {
                Ok((number, point, stub_end(point, col, row)))
            } else {
                Err(format!(
                    "{name}: pad {number} at {point:?}, expected {want:?}"
                ))
            }
        })
        .collect()
}

/// Saved and reopened, each stub reaches exactly its own pad on an independent net.
fn reopen(editor: &mut Editor, name: &str, layout: &Pins, pads: &[Wired]) -> Result<(), String> {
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
    placed(part, name, layout.raw)?;
    if geometry(part, name, layout)? != pads {
        return Err(format!("{name}: visible pad positions changed on reopen"));
    }
    for &(number, at, end) in pads {
        let net =
            netlist::net_at(&doc, end).ok_or_else(|| format!("{name}: no wire at {end:?}"))?;
        if !net.holds(at) || net.pins != [(part.id, number.to_owned())] {
            return Err(format!(
                "{name}: wire at {end:?} should reach only pin {number}, got {:?}",
                net.pins
            ));
        }
    }
    Ok(())
}

fn check_lt(item: &Item, layout: &Pins) -> Result<(), String> {
    let name = item.name.as_str();
    import(item, layout.raw)?;
    let entry = placement(item, 1, 1)?;
    let mut editor = Editor::default();
    let state = editor.place_model(&entry, Point::new(40, 40))?;
    let part = state
        .parts
        .first()
        .ok_or_else(|| format!("{name}: nothing placed"))?;
    placed(part, name, layout.raw)?;
    let pads = geometry(part, name, layout)?;
    for &(_, from, to) in &pads {
        editor.edit(Edit::Wire { from, to })?;
    }
    reopen(&mut editor, name, layout, &pads)
}

const SO: &str = "Package_SO";
const URL_1761: &str =
    "https://www.analog.com/media/en/technical-documentation/data-sheets/1761sff.pdf";
const URL_1762: &str =
    "https://www.analog.com/media/en/technical-documentation/data-sheets/LT1762.pdf";
const URL_1962: &str =
    "https://www.analog.com/media/en/technical-documentation/data-sheets/1962fb.pdf";
const URL_1964: &str =
    "https://www.analog.com/media/en/technical-documentation/data-sheets/1964fb.pdf";
const URL_3014: &str =
    "https://www.analog.com/media/en/technical-documentation/data-sheets/3014fd.pdf";

// TSOT-23-5 only, six-lead, plain SOT-23-5, wrong pitch and MSOP outlines are refused
const TSOT: Candidates = &[
    (SOT, "TSOT-23-5", true),
    (SOT, "TSOT-23-5_HandSoldering", true),
    (SOT, "TSOT-23-6", false),
    (SOT, "SOT-23-5", false),
    (SOT, "SOT-353_SC-70-5", false),
    (SO, "MSOP-8-1EP_3x3mm_P0.65mm_EP1.68x1.88mm", false),
    (SO, "MSOP-10_3x3mm_P0.5mm", false),
];
// plain MSOP-8 only, exposed pad, ten-lead, wrong pitch and SOT outlines are refused
const MSOP: Candidates = &[
    (SO, "MSOP-8_3x3mm_P0.65mm", true),
    (SO, "MSOP-8_3x3mm_P0.5mm", false),
    (SO, "MSOP-8-1EP_3x3mm_P0.65mm_EP1.68x1.88mm", false),
    (SO, "MSOP-10_3x3mm_P0.5mm", false),
    (SO, "SOIC-8_3.9x4.9mm_P1.27mm", false),
    (SOT, "TSOT-23-6", false),
    (SOT, "SOT-23-5", false),
    (SOT, "TSOT-23-5", false),
];

struct Package {
    name: &'static str,
    footprint: &'static str,
    filter: &'static str,
    candidates: Candidates,
}

static TSOT_PACKAGE: Package = Package {
    name: "TSOT-23-5",
    footprint: "Package_TO_SOT_SMD:TSOT-23-5",
    filter: "TSOT?23?5*",
    candidates: TSOT,
};
static MSOP_PACKAGE: Package = Package {
    name: "MSOP-8",
    footprint: "Package_SO:MSOP-8_3x3mm_P0.65mm",
    filter: "MSOP-8_3x3mm_P0.65mm",
    candidates: MSOP,
};

struct Family {
    current: u32,
    kind: &'static str,
    sheet: &'static str,
    package: &'static Package,
}

static LT1761: Family = Family {
    current: 100,
    kind: "low-noise",
    sheet: URL_1761,
    package: &TSOT_PACKAGE,
};
static LT1762: Family = Family {
    current: 150,
    kind: "low-noise",
    sheet: URL_1762,
    package: &MSOP_PACKAGE,
};
static LT1962: Family = Family {
    current: 300,
    kind: "low-noise",
    sheet: URL_1962,
    package: &MSOP_PACKAGE,
};
static LT1964: Family = Family {
    current: 200,
    kind: "low-noise negative",
    sheet: URL_1964,
    package: &TSOT_PACKAGE,
};
static LT3014: Family = Family {
    current: 20,
    kind: "high-voltage",
    sheet: URL_3014,
    package: &TSOT_PACKAGE,
};

// The suffix is the output voltage for these positive fixed regulators.
const LT1761_VOLTS: &[&str] = &["1.2", "1.5", "1.8", "2", "2.5", "2.8", "3", "3.3", "5"];
const LT1762_VOLTS: &[&str] = &["2.5", "3", "3.3", "5"];
const LT1962_VOLTS: &[&str] = &["1.5", "1.8", "2.5", "3", "3.3", "5"];

const POSITIVE_ADJ: &str = "1.22V to 20V adjustable output";
const NEGATIVE_ADJ: &str = "-1.22V to -20V adjustable output";
const HIGH_VOLTAGE_ADJ: &str = "1.22V to 60V adjustable output";
const BYPASS_SHUTDOWN: &str = "bypass and shutdown";
const SENSE_BYPASS_SHUTDOWN: &str = "remote sense, bypass and shutdown";
const REFERENCE_BYPASS: &str = "reference bypass";
const SHUTDOWN: &str = "shutdown";
const BYPASS_NEAR_GROUND: &str = "bypass and shutdown near ground";
const NEAR_GROUND: &str = "shutdown near ground";
const HIGH_VOLTAGE_FEATURES: &str = "3V to 80V input, shutdown";

const KEYS_1761_FIXED: &str = "100mA LDO regulator positive fixed bypass shutdown";
const KEYS_1761_BYP: &str = "100mA LDO regulator positive adjustable bypass";
const KEYS_1761_SD: &str = "100mA LDO regulator positive adjustable shutdown";
const KEYS_1762_ADJ: &str = "150mA LDO regulator positive adjustable bypass shutdown";
const KEYS_1762_FIXED: &str = "150mA LDO regulator positive fixed sense bypass shutdown";
const KEYS_1962_ADJ: &str = "300mA LDO regulator positive adjustable bypass shutdown";
const KEYS_1962_FIXED: &str = "300mA LDO regulator positive fixed sense bypass shutdown";
const KEYS_1964_FIXED: &str = "200mA LDO regulator negative fixed bypass shutdown";
const KEYS_1964_BYP: &str = "200mA LDO regulator negative adjustable bypass";
const KEYS_1964_SD: &str = "200mA LDO regulator negative adjustable shutdown";
const KEYS_3014: &str = "20mA LDO regulator positive adjustable shutdown";

fn fixed(volts: &str) -> String {
    format!("{volts}V fixed output")
}

fn build(
    family: &Family,
    layout: &'static Pins,
    name: String,
    output: &str,
    features: &str,
    keywords: &'static str,
) -> Case<Pins> {
    let current = family.current;
    let kind = family.kind;
    let package = family.package;
    let description = format!(
        "{current}mA {kind} LDO, {output}, {features}, {}",
        package.name
    );
    Case {
        layout,
        name,
        sheet: family.sheet,
        footprint: package.footprint,
        description,
        keywords,
        filter: package.filter,
        candidates: package.candidates,
    }
}

fn add_negative(out: &mut Vec<Case<Pins>>) {
    out.push(build(
        &LT1964,
        &LT1964_FIXED,
        "LT1964-5".to_owned(),
        &fixed("-5"),
        BYPASS_NEAR_GROUND,
        KEYS_1964_FIXED,
    ));
    out.push(build(
        &LT1964,
        &LT1964_BYP,
        "LT1964-BYP".to_owned(),
        NEGATIVE_ADJ,
        REFERENCE_BYPASS,
        KEYS_1964_BYP,
    ));
    out.push(build(
        &LT1964,
        &LT1964_SD,
        "LT1964-SD".to_owned(),
        NEGATIVE_ADJ,
        NEAR_GROUND,
        KEYS_1964_SD,
    ));
}

fn cases() -> Vec<Case<Pins>> {
    let mut out = Vec::with_capacity(27);
    for &volts in LT1761_VOLTS {
        out.push(build(
            &LT1761,
            &LT1761_FIXED,
            format!("LT1761-{volts}"),
            &fixed(volts),
            BYPASS_SHUTDOWN,
            KEYS_1761_FIXED,
        ));
    }
    out.push(build(
        &LT1761,
        &LT1761_BYP,
        "LT1761-BYP".to_owned(),
        POSITIVE_ADJ,
        REFERENCE_BYPASS,
        KEYS_1761_BYP,
    ));
    out.push(build(
        &LT1761,
        &LT1761_SD,
        "LT1761-SD".to_owned(),
        POSITIVE_ADJ,
        SHUTDOWN,
        KEYS_1761_SD,
    ));
    out.push(build(
        &LT1762,
        &MSOP_ADJ,
        "LT1762".to_owned(),
        POSITIVE_ADJ,
        BYPASS_SHUTDOWN,
        KEYS_1762_ADJ,
    ));
    for &volts in LT1762_VOLTS {
        out.push(build(
            &LT1762,
            &MSOP_SENSE,
            format!("LT1762-{volts}"),
            &fixed(volts),
            SENSE_BYPASS_SHUTDOWN,
            KEYS_1762_FIXED,
        ));
    }
    out.push(build(
        &LT1962,
        &MSOP_ADJ,
        "LT1962".to_owned(),
        POSITIVE_ADJ,
        BYPASS_SHUTDOWN,
        KEYS_1962_ADJ,
    ));
    for &volts in LT1962_VOLTS {
        out.push(build(
            &LT1962,
            &MSOP_SENSE,
            format!("LT1962-{volts}"),
            &fixed(volts),
            SENSE_BYPASS_SHUTDOWN,
            KEYS_1962_FIXED,
        ));
    }
    add_negative(&mut out);
    out.push(build(
        &LT3014,
        &LT1761_SD,
        "LT3014xS5".to_owned(),
        HIGH_VOLTAGE_ADJ,
        HIGH_VOLTAGE_FEATURES,
        KEYS_3014,
    ));
    out
}

#[test]
fn lt_micropower_ldos_keep_ratings_pins_and_packages() -> Result<(), String> {
    check_cases_with(&cases(), 27, check_lt)
}
