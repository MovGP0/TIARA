use super::super::{Asset, Path, files};
use super::{Component, IEC_STYLE};
use std::collections::BTreeSet;

const INNER: i32 = 2_540_000;
const OUTER: i32 = 5_080_000;

// Drain current grades shared by the A, B and C suffixes.
const GRADES: [&str; 3] = ["2-6.5mA", "6-15mA", "12-25mA"];

// Part number, IDSS, gate cutoff voltage and on-resistance in ohms.
// Empty ratings are absent from the description.
type Part = (&'static str, &'static str, &'static str, &'static str);

struct Family {
    // Roles of pads 1, 2 and 3 in order.
    roles: &'static str,
    footprint: &'static str,
    maker: &'static str,
    sheet: &'static str,
    voltage: &'static str,
    // Test conditions for IDSS.
    bias: &'static str,
    parts: &'static [Part],
}

#[rustfmt::skip]
const FAMILIES: &[Family] = &[
    Family {
        roles: "DGS", footprint: "Package_TO_SOT_THT:TO-92_Inline", maker: "Central Semiconductor",
        sheet: "https://central.aeminc.com/datasheets/2N3819.PDF",
        voltage: "VDS 25V", bias: "VDS=15V",
        parts: &[("2N3819", "2-20mA", "magnitude 8V max", "")],
    },
    Family {
        roles: "DGS", footprint: "Package_TO_SOT_THT:TO-92_Inline", maker: "Fairchild",
        sheet: "https://www.qsl.net/on7pc/datasheet/transistors/BF244A.pdf",
        voltage: "VDG 30V", bias: "VDS=15V and VGS=0V",
        parts: &[
            ("BF244A", GRADES[0], "", ""),
            ("BF244B", GRADES[1], "", ""),
            ("BF244C", GRADES[2], "", ""),
        ],
    },
    Family {
        roles: "GSD", footprint: "Package_TO_SOT_THT:TO-92_Inline", maker: "onsemi",
        sheet: "https://www.onsemi.com/pdf/datasheet/bf245a-d.pdf",
        voltage: "VDS ±30V", bias: "VDS=15V and VGS=0V",
        parts: &[
            ("BF245A", GRADES[0], "", ""),
            ("BF245B", GRADES[1], "", ""),
            ("BF245C", GRADES[2], "", ""),
        ],
    },
    Family {
        roles: "SDG", footprint: "Package_TO_SOT_SMD:SOT-23", maker: "NXP",
        sheet: "https://www.nxp.com/docs/en/data-sheet/BF545A_BF545B_BF545C.pdf",
        voltage: "VDS ±30V", bias: "VDS=15V and VGS=0V",
        parts: &[
            ("BF545A", GRADES[0], "", ""),
            ("BF545B", GRADES[1], "", ""),
            ("BF545C", GRADES[2], "", ""),
        ],
    },
    Family {
        roles: "DSG", footprint: "Package_TO_SOT_SMD:SOT-23", maker: "NXP",
        sheet: "https://www.nxp.com/docs/en/data-sheet/BSR56_57_58.pdf",
        voltage: "VDS ±40V", bias: "VDS=15V and VGS=0V",
        parts: &[
            ("BSR56", ">50mA", "magnitude 4-10V", "<25"),
            ("BSR57", ">20mA and <100mA", "magnitude 2-6V", "<40"),
            ("BSR58", ">8mA and <80mA", "magnitude 0.8-4V", "<60"),
        ],
    },
    Family {
        roles: "DSG", footprint: "Package_TO_SOT_SMD:SOT-23", maker: "Fairchild",
        sheet: "https://www.onsemi.com/download/data-sheet/pdf/pn4393-d.pdf",
        voltage: "VDG 30V", bias: "VDS=20V and VGS=0V",
        parts: &[
            ("MMBF4391", "50-150mA", "-4 to -10V", "≤30"),
            ("MMBF4392", "25-75mA", "-2 to -5V", "≤60"),
            ("MMBF4393", "5-30mA", "-0.5 to -3V", "≤100"),
        ],
    },
    Family {
        roles: "DSG", footprint: "Package_TO_SOT_SMD:SOT-23", maker: "onsemi",
        sheet: "https://www.onsemi.com/pdf/datasheet/mmbfj113-d.pdf",
        voltage: "VDG 35V", bias: "VDS=15V and VGS=0V",
        parts: &[
            ("MMBFJ111", "≥20mA", "-3 to -10V", "≤30"),
            ("MMBFJ112", "≥5mA", "-1 to -5V", "≤50"),
            ("MMBFJ113", "≥2mA", "-0.5 to -3V", "≤100"),
        ],
    },
];

fn find(name: &str) -> Option<&'static Family> {
    FAMILIES
        .iter()
        .find(|family| family.parts.iter().any(|part| part.0 == name))
}

pub(super) fn contains(name: &str) -> bool {
    find(name).is_some()
}

pub(super) fn check(component: &Component, name: &str) {
    let Some(family) = find(name) else {
        panic!("{name} is not listed")
    };
    super::check_pads(component, name, family.roles);
    check_terminals(component, name);
    check_artwork(component, name, 1);
}

// Both styles share the same three pins, so their connections cannot differ.
pub(super) fn check_terminals(component: &Component, name: &str) {
    assert_eq!(component.pins.len(), 3, "{name} shared pins");
    for (role, at, angle, kind) in [
        ("G", [-OUTER, 0], 0, "input"),
        ("D", [INNER, OUTER], 270, "passive"),
        ("S", [INNER, -OUTER], 90, "passive"),
    ] {
        let pin = super::pin(component, name, role);
        assert_eq!((pin.unit, pin.style), (1, 0), "{name} pin {role}");
        assert_eq!(
            (pin.position_nm, pin.length_nm, pin.angle),
            (at, INNER, angle),
            "{name} pin {role}"
        );
        assert_eq!(pin.electrical, kind, "{name} pin {role}");
        assert_eq!(pin.shape, "line", "{name} pin {role}");
        assert!(!pin.hidden, "{name} pin {role} is hidden");
    }
}

// IEC 60617 05-05-09: gate and source meet the channel at the same height.
pub(super) fn check_artwork(component: &Component, name: &str, unit: u16) {
    let graphics = &component.artwork.graphics;
    assert!(
        graphics.iter().all(|g| g.unit != unit || g.style != 0),
        "{name} unexpected common graphics"
    );
    let count = graphics
        .iter()
        .filter(|g| g.style == IEC_STYLE && g.unit == unit)
        .count();
    let mut lines = super::iec_unit_lines(component, unit);
    assert_eq!((count, lines.len()), (5, 5), "{name} IEC graphics");

    // Each lead runs from the inner end of its pin to the channel at x = 0.
    // Removing the leads also keeps the source elbow, whose legs are equally
    // long, from being taken for an arrow.
    for (lead, path) in [
        ("gate", &[[-INNER, 0], [0, 0]][..]),
        ("drain", &[[0, INNER], [INNER, INNER]][..]),
        ("source", &[[0, 0], [INNER, 0], [INNER, -INNER]][..]),
    ] {
        let before = lines.len();
        lines.retain(|line| *line != path && !line.iter().eq(path.iter().rev()));
        assert_eq!(lines.len() + 1, before, "{name} {lead} lead");
    }

    assert!(
        lines.iter().any(|line| matches!(**line, [[0, a], [0, b]]
            if a.min(b) < 0 && a.max(b) > INNER)),
        "{name} continuous channel"
    );
    let (tip, direction) = super::open_arrow(&lines, name);
    assert_eq!(direction, [1, 0], "{name} gate arrow points inward");
    assert!(
        tip[1] == 0 && (-INNER..0).contains(&tip[0]),
        "{name} arrow tip lies on the gate lead"
    );
    assert!(
        lines.iter().any(|line| matches!(**line, [[x, y], _, [u, v]]
            if x == u && y == -v && y != 0 && x > -INNER && x < tip[0])),
        "{name} arrow barbs"
    );
}

#[test]
fn junction_fets_keep_package_grade_and_lifecycle() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Transistor_FET.kicad_sym");
    let items = files::load(&path, None)?;
    let mut descriptions = BTreeSet::new();
    for family in FAMILIES {
        let (_, pattern) = family.footprint.split_once(':').ok_or("missing library")?;
        let package = pattern.trim_end_matches("_Inline");
        let (ending, status_words) = if family.maker == "NXP" {
            (", obsolete (NXP)", " obsolete discontinued")
        } else {
            ("", "")
        };
        for &(name, idss, cutoff, ohms) in family.parts {
            let component = items
                .iter()
                .find_map(|item| match &item.asset {
                    Asset::Symbol(symbol) if item.name == name => Some(symbol),
                    _ => None,
                })
                .ok_or_else(|| format!("{name} is missing"))?;
            let switch = if ohms.is_empty() { "" } else { " switch" };
            let desc = component.field("Description");
            assert!(
                desc.contains(&format!("IDSS {idss} at {}", family.bias)),
                "{name} bias"
            );
            assert!(desc.contains(family.voltage), "{name} voltage");
            assert!(
                desc.ends_with(&format!("{package}{ending}")),
                "{name} lifecycle"
            );
            if !cutoff.is_empty() {
                assert!(
                    desc.contains(&format!("VGS(off) {cutoff}")),
                    "{name} cutoff"
                );
            }
            if !ohms.is_empty() {
                assert!(
                    desc.contains(&format!("RDS(on) {ohms}Ω")),
                    "{name} resistance"
                );
            }
            assert_eq!(component.body_styles, ["Standard", "IEC 60617"], "{name}");
            let maker = family.maker;
            for (field, expected) in [
                ("Value", name.to_owned()),
                ("Footprint", family.footprint.to_owned()),
                ("ki_fp_filters", format!("{}*", package.replace('-', "?"))),
                ("Datasheet", family.sheet.to_owned()),
                (
                    "ki_keywords",
                    format!(
                        "{maker} N-Channel JFET FET Transistor depletion {package}{switch}{status_words}"
                    ),
                ),
            ] {
                assert_eq!(component.field(field), expected, "{name} {field}");
            }
            assert!(
                descriptions.insert(component.field("Description")),
                "{name} repeats another grade"
            );
        }
    }
    assert_eq!(descriptions.len(), 19);
    Ok(())
}
