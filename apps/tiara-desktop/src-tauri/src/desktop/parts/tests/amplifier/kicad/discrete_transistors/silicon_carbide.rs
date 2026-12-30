use super::super::{Asset, Path, files};
use super::{Component, Geometry, IEC_STYLE};
use std::collections::BTreeSet;

const INNER: i32 = 2_540_000;
const OUTER: i32 = 5_080_000;

#[derive(Clone, Copy)]
enum Status {
    Active,
    NotForNewDesigns,
    LastTimeBuy,
    Obsolete,
}

impl Status {
    /// Endings of the description and of the keywords.
    const fn endings(self) -> (&'static str, &'static str) {
        match self {
            Self::Active => ("", ""),
            Self::NotForNewDesigns => (", not recommended for new designs (NRND)", " NRND"),
            Self::LastTimeBuy => (", last time buy (LTB)", " LTB last time buy"),
            Self::Obsolete => (", obsolete", " obsolete"),
        }
    }
}

use Status::{Active, LastTimeBuy, NotForNewDesigns, Obsolete};

// Part number, [Vds, Id at Tc=25 C, typical and maximum Rds(on) in mOhm,
// Vgs, test Id], avalanche evidence and manufacturer lifecycle.
type Part = (&'static str, [f64; 6], bool, Status);

struct Package {
    footprint: &'static str,
    label: &'static str,
    // Roles of pads 1, 2, ... in order. DS is the driver source.
    roles: &'static [&'static str],
    parts: &'static [Part],
}

#[rustfmt::skip]
const PACKAGES: &[Package] = &[
    Package { footprint: "TIARA:Wolfspeed_TO-247-3_Vertical", label: "TO-247-3", roles: &["G", "D", "S"], parts: &[
        ("C2M0025120D", [1200.0, 63.0, 25.0, 34.0, 20.0, 50.0], true, Obsolete),
        ("C2M0040120D", [1200.0, 55.0, 44.0, 52.0, 20.0, 40.0], false, Obsolete),
        ("C2M0045170D", [1700.0, 75.0, 40.0, 70.0, 20.0, 50.0], false, Obsolete),
        ("C2M0080120D", [1200.0, 36.0, 80.0, 98.0, 20.0, 20.0], true, Obsolete),
        ("C2M0160120D", [1200.0, 18.0, 160.0, 196.0, 20.0, 10.0], true, Obsolete),
        ("C2M0280120D", [1200.0, 11.0, 320.0, 370.0, 20.0, 6.0], false, Obsolete),
        ("C2M1000170D", [1700.0, 5.0, 800.0, 1400.0, 20.0, 2.0], false, Obsolete),
        ("C3M0065090D", [900.0, 36.0, 65.0, 78.0, 15.0, 20.0], true, NotForNewDesigns),
        ("C3M0120090D", [900.0, 23.0, 120.0, 155.0, 15.0, 15.0], false, Obsolete),
        ("C3M0280090D", [900.0, 10.2, 320.0, 360.0, 15.0, 7.5], false, Obsolete),
    ] },
    Package { footprint: "TIARA:Wolfspeed_TO-263-7_J_TabPin8", label: "TO-263-7", roles: &["G", "DS", "S", "S", "S", "S", "S", "D"], parts: &[
        ("C2M1000170J", [1700.0, 5.6, 800.0, 1400.0, 20.0, 2.0], false, Obsolete),
        ("C3M0065090J", [900.0, 35.0, 65.0, 78.0, 15.0, 20.0], true, NotForNewDesigns),
        ("C3M0065100J", [1000.0, 32.0, 65.0, 78.0, 15.0, 20.0], true, LastTimeBuy),
        ("C3M0075120J", [1200.0, 30.0, 75.0, 90.0, 15.0, 20.0], false, Active),
        ("C3M0120090J", [900.0, 22.0, 120.0, 155.0, 15.0, 15.0], false, Obsolete),
        ("C3M0120100J", [1000.0, 22.0, 120.0, 155.0, 15.0, 15.0], false, Obsolete),
        ("C3M0280090J", [900.0, 11.0, 320.0, 360.0, 15.0, 7.5], false, Obsolete),
    ] },
    Package { footprint: "TIARA:Wolfspeed_TO-247-4_Vertical", label: "TO-247-4", roles: &["D", "S", "DS", "G"], parts: &[
        ("C3M0030090K", [900.0, 73.0, 30.0, 39.0, 15.0, 35.0], false, Obsolete),
        ("C3M0065100K", [1000.0, 32.0, 65.0, 78.0, 15.0, 20.0], true, LastTimeBuy),
        ("C3M0075120K", [1200.0, 31.0, 75.0, 90.0, 15.0, 20.0], false, Active),
        ("C3M0120100K", [1000.0, 22.0, 120.0, 155.0, 15.0, 15.0], false, Obsolete),
    ] },
    Package { footprint: "TIARA:ST_PowerFLAT_HV-5_8x8mm_TypeA", label: "PowerFLAT 8x8 HV", roles: &["G", "DS", "S", "S", "D"], parts: &[
        ("SCTL35N65G2V", [650.0, 40.0, 45.0, 67.0, 20.0, 20.0], false, Active),
    ] },
];

fn find(name: &str) -> Option<(&'static Package, &'static Part)> {
    PACKAGES
        .iter()
        .find_map(|package| Some((package, package.parts.iter().find(|part| part.0 == name)?)))
}

pub(super) fn contains(name: &str) -> bool {
    find(name).is_some()
}

pub(super) fn avalanche(name: &str) -> bool {
    find(name).is_some_and(|(_, part)| part.2)
}

pub(super) fn three_lead(name: &str) -> bool {
    find(name).is_some_and(|(package, _)| package.roles.len() == 3)
}

/// Stacked power sources. The driver source is a separate terminal.
pub(super) fn connected_pads(name: &str) -> Option<&'static [&'static [&'static str]]> {
    match find(name)?.0.roles.len() {
        8 => Some(&[&["3", "4", "5", "6", "7"]]),
        5 => Some(&[&["3", "4"]]),
        _ => None,
    }
}

pub(super) fn check(component: &Component, name: &str) {
    let Some((package, _)) = find(name) else {
        panic!("{name} is not listed")
    };
    assert!(
        component.artwork.graphics.iter().all(|g| g.style != 0),
        "{name} unexpected common graphics"
    );
    assert_eq!(component.field("TIARA_Bonds"), "", "{name}");
    check_terminals(component, name, package.roles);
    super::check_standard_polarity(component, name, 1);
    super::check_mosfet(component, name, 1, 1);
    check_rails(component, name);
    for style in [1, IEC_STYLE] {
        check_driver_return(component, name, style);
    }
}

fn check_terminals(component: &Component, name: &str, roles: &[&str]) {
    let mut pins: Vec<_> = component.pins.iter().collect();
    pins.sort_unstable_by(|a, b| a.number.cmp(&b.number));
    assert_eq!(pins.len(), roles.len(), "{name} pad count");
    let mut sources = Vec::new();
    for (index, (pin, role)) in pins.into_iter().zip(roles).enumerate() {
        let number = (index + 1).to_string();
        assert_eq!(pin.number, number, "{name}");
        assert_eq!(pin.name, *role, "{name} pad {number}");
        let (at, angle, kind) = match *role {
            "G" => ([-OUTER, 0], 0, "input"),
            "DS" => ([-OUTER, -INNER], 0, "passive"),
            "D" => ([INNER, OUTER], 270, "passive"),
            _ => ([INNER, -OUTER], 90, "passive"),
        };
        assert_eq!((pin.unit, pin.style), (1, 0), "{name} pad {number}");
        assert_eq!(
            (pin.position_nm, pin.length_nm, pin.angle),
            (at, INNER, angle),
            "{name} pad {number}"
        );
        assert_eq!(
            pin.hidden,
            *role == "S" && !sources.is_empty(),
            "{name} pad {number} visibility"
        );
        assert_eq!(pin.shape, "line", "{name} pad {number}");
        assert_eq!(pin.electrical, kind, "{name} pad {number}");
        if *role == "S" {
            sources.push(number);
        }
    }
    let group = super::connected_pads(name, 1).map_or_else(Vec::new, <[&[&str]]>::concat);
    if sources.len() > 1 {
        assert_eq!(group, sources, "{name} stacked sources");
    } else {
        assert!(group.is_empty(), "{name} has one source pad");
    }
}

fn check_rails(component: &Component, name: &str) {
    let mut lines = super::iec_unit_lines(component, 1);
    let channel = if three_lead(name) { 1_016_000 } else { 635_000 };
    // Drain and source rails join through the body diode at x = 3.302 mm.
    let rail = [
        [channel, INNER],
        [3_302_000, INNER],
        [3_302_000, -INNER],
        [channel, -INNER],
    ];
    assert!(
        lines
            .iter()
            .any(|line| **line == rail || line.iter().eq(rail.iter().rev())),
        "{name} drain and source rails"
    );
    if !three_lead(name) {
        assert!(
            lines.iter().any(|line| **line == [[0, -INNER], [0, INNER]]),
            "{name} gate bar"
        );
    }
    // The clearance helper would take a separate gate bar for the channel.
    lines.retain(|line| !matches!(**line, [[0, _], [0, _]]));
    let (tip, _) = super::open_arrow(&lines, name);
    super::avalanche::check_arrow_clearance(&lines, tip, name);
}

// The return runs below the gate and lands partway along the source pin.
fn check_driver_return(component: &Component, name: &str, style: u16) {
    let count = component
        .artwork
        .graphics
        .iter()
        .filter(|graphic| {
            graphic.style == style
                && matches!(&graphic.geometry, Geometry::Polyline { points }
                    if matches!(points.as_slice(), [lead, elbow, end]
                        if *lead == [-INNER, -INNER]
                            && *elbow == [lead[0], end[1]]
                            && end[0] == INNER
                            && end[1] < -INNER
                            && end[1] > -OUTER))
        })
        .count();
    let expected = usize::from(!three_lead(name));
    assert_eq!(count, expected, "{name} style {style} driver return");
}

#[test]
fn silicon_carbide_parts_keep_package_rating_and_lifecycle() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Transistor_FET.kicad_sym");
    let items = files::load(&path, None)?;
    let mut names = BTreeSet::new();
    for package in PACKAGES {
        let found: BTreeSet<_> = items
            .iter()
            .filter_map(|item| match &item.asset {
                Asset::Symbol(symbol) if symbol.field("Footprint") == package.footprint => {
                    Some(item.name.as_str())
                }
                _ => None,
            })
            .collect();
        assert_eq!(
            found,
            package.parts.iter().map(|p| p.0).collect(),
            "{}",
            package.footprint
        );
        let label = package.label;
        let (_, pattern) = package.footprint.split_once(':').ok_or("missing library")?;
        for &(name, [voltage, current, typ, max, drive, test], rugged, status) in package.parts {
            assert!(names.insert(name), "{name} listed twice");
            let component = items
                .iter()
                .find_map(|item| match &item.asset {
                    Asset::Symbol(symbol) if item.name == name => Some(symbol),
                    _ => None,
                })
                .ok_or_else(|| format!("{name} is missing"))?;
            let st = name == "SCTL35N65G2V";
            let (maker, limit) = if st {
                ("STMicroelectronics", ", package limit")
            } else {
                ("Wolfspeed Cree", "")
            };
            let (kelvin, kelvin_words) = if three_lead(name) {
                ("", "")
            } else {
                ("Kelvin source, ", " Kelvin driver source")
            };
            let (ending, status_words) = status.endings();
            let avalanche_word = if rugged { " avalanche" } else { "" };
            let issue = if name == "C3M0075120K" {
                "2023/08"
            } else {
                "2024/01"
            };
            let sheet = if st {
                "https://www.st.com/resource/en/datasheet/sctl35n65g2v.pdf".to_owned()
            } else {
                format!(
                    "https://assets.wolfspeed.com/uploads/{issue}/Wolfspeed_{name}_data_sheet.pdf"
                )
            };
            for (field, expected) in [
                ("Value", name.to_owned()),
                ("Footprint", package.footprint.to_owned()),
                ("ki_fp_filters", pattern.replace('_', "?")),
                ("Datasheet", sheet),
                (
                    "Description",
                    format!(
                        "N-Channel SiC MOSFET, {voltage}V Vds, {current}A Id (Tc=25°C{limit}), {typ}mOhm typ and {max}mOhm max Rds(on) at Vgs={drive}V and Id={test}A, {kelvin}{label}{ending}"
                    ),
                ),
                (
                    "ki_keywords",
                    format!(
                        "{maker} N-Channel NMOS SiC MOSFET silicon carbide {label}{kelvin_words}{avalanche_word}{status_words}"
                    ),
                ),
            ] {
                assert_eq!(component.field(field), expected, "{name} {field}");
            }
            assert_eq!(component.body_styles, ["Standard", "IEC 60617"], "{name}");
        }
    }
    assert_eq!(names.len(), 22);
    Ok(())
}
