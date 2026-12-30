use super::super::{Asset, Path, files};
use super::Component;
use std::collections::BTreeSet;

// The only part here with opposed clamp diodes between gate and source.
const CLAMPED: &str = "Si2371EDS";

// Name, datasheet, VDS, ID with its condition, then maximum RDS(on) with the
// gate voltage and drain current of that test.
type Part = (
    &'static str,
    &'static str,
    &'static str,
    (&'static str, &'static str),
    (&'static str, &'static str, &'static str),
);

#[rustfmt::skip]
const MAKERS: &[(&str, &[Part])] = &[
    ("Vishay Siliconix", &[
        ("TP0610T", "https://eeshop.unl.edu/pdf/VP0610L.pdf",
            "-60V", ("-0.12A", "Ta=25°C"), ("10Ohm", "-10V", "-0.2A")),
        ("VP0610T", "https://eeshop.unl.edu/pdf/VP0610L.pdf",
            "-60V", ("-0.12A", "Ta=25°C"), ("10Ohm", "-10V", "-0.2A")),
        ("TP0610L", "https://eeshop.unl.edu/pdf/VP0610L.pdf",
            "-60V", ("-0.18A", "Ta=25°C"), ("10Ohm", "-10V", "-0.2A")),
        ("VP0610L", "https://eeshop.unl.edu/pdf/VP0610L.pdf",
            "-60V", ("-0.18A", "Ta=25°C"), ("10Ohm", "-10V", "-0.2A")),
        ("Si2319CDS", "https://www.vishay.com/docs/66709/si2319cd.pdf",
            "-40V", ("-3.1A", "Ta=25°C, 5s"), ("77mOhm", "-10V", "-3.1A")),
        (CLAMPED, "https://www.vishay.com/docs/63924/si2371eds.pdf",
            "-30V", ("-3.7A", "Ta=25°C, 5s"), ("45mOhm", "-10V", "-3.7A")),
    ]),
    ("Infineon", &[
        ("BSS83P", "https://www.farnell.com/datasheets/1835997.pdf",
            "-60V", ("-0.33A", "Ta=25°C"), ("2Ohm", "-10V", "-0.33A")),
    ]),
    ("Infineon International Rectifier", &[
        ("IRLML5203", "https://www.infineon.com/assets/row/public/documents/24/49/infineon-irlml5203-datasheet-en.pdf",
            "-30V", ("-3A", "Ta=25°C"), ("98mOhm", "-10V", "-3A")),
        ("IRLML6401", "https://www.infineon.com/assets/row/public/documents/24/49/infineon-irlml6401-datasheet-en.pdf",
            "-12V", ("-4.3A", "Ta=25°C"), ("50mOhm", "-4.5V", "-4.3A")),
        ("IRLML6402", "https://www.infineon.com/assets/row/public/documents/24/49/infineon-irlml6402-datasheet-en.pdf",
            "-20V", ("-3.7A", "Ta=25°C"), ("65mOhm", "-4.5V", "-3.7A")),
        ("IRLML9301", "https://www.infineon.com/assets/row/public/documents/24/49/infineon-irlml9301-datasheet-en.pdf",
            "-30V", ("-3.6A", "Ta=25°C"), ("64mOhm", "-10V", "-3.6A")),
    ]),
    ("Nexperia NXP", &[
        ("BSS84", "https://assets.nexperia.com/documents/data-sheet/BSS84.pdf",
            "-50V", ("-0.13A", "Tsp=25°C, VGS=-10V"), ("10Ohm", "-10V", "-0.13A")),
    ]),
    ("Alpha Omega", &[
        ("AO3401A", "https://www.aosmd.com/res/datasheets/AO3401A.pdf",
            "-30V", ("-4A", "Ta=25°C"), ("50mOhm", "-10V", "-4A")),
    ]),
    ("Diodes Incorporated", &[
        ("DMG2301L", "https://www.diodes.com/assets/Datasheets/DMG2301L.pdf",
            "-20V", ("-3A", "Ta=25°C"), ("120mOhm", "-4.5V", "-2.8A")),
    ]),
    ("onsemi", &[
        ("FDN340P", "https://www.onsemi.com/pdf/datasheet/fdn340p-d.pdf",
            "-20V", ("-2A", "Ta=25°C"), ("70mOhm", "-4.5V", "-2A")),
        ("NTR2101P", "https://www.onsemi.com/pdf/datasheet/ntr2101p-d.pdf",
            "-8V", ("-3.7A", "Ta=25°C, t≤5s"), ("52mOhm", "-4.5V", "-3.5A")),
    ]),
    ("Taiwan Semiconductor", &[
        ("TSM2301ACX", "https://jm.pl/gfx-base/s_1/orgs/18/TSM2301ACX.pdf",
            "-20V", ("-2.8A", "Tc=25°C, package limit"), ("130mOhm", "-4.5V", "-2.8A")),
    ]),
];

pub(super) fn contains(name: &str) -> bool {
    MAKERS
        .iter()
        .any(|(_, parts)| parts.iter().any(|part| part.0 == name))
}

pub(super) fn avalanche(name: &str) -> bool {
    matches!(name, "BSS83P" | "IRLML6401" | "IRLML6402")
}

// Package, roles of pads 1, 2 and 3 in order, and footprint.
fn package(name: &str) -> (&'static str, &'static str, &'static str) {
    if matches!(name, "TP0610L" | "VP0610L") {
        ("TO-92", "SGD", "Package_TO_SOT_THT:TO-92_Inline")
    } else {
        ("SOT-23", "GSD", "Package_TO_SOT_SMD:SOT-23")
    }
}

// The end of the description and the matching search keywords.
fn lifecycle(name: &str) -> (&'static str, &'static str) {
    if name.starts_with("IRLML") {
        (", discontinued (EOL)", " HEXFET discontinued obsolete EOL")
    } else if name == "BSS84" {
        (", not recommended for new designs (NRND)", " NRND")
    } else {
        ("", "")
    }
}

pub(super) fn check(component: &Component, name: &str) {
    assert!(contains(name), "{name} is not listed");
    let graphics = &component.artwork.graphics;
    assert!(
        graphics.iter().all(|g| g.style != 0),
        "{name} unexpected common graphics"
    );
    let (_, roles, _) = package(name);
    super::check_pads(component, name, roles);
    super::jfet::check_terminals(component, name);
    super::check_standard_polarity(component, name, -1);
    // This also rejects a gate clamp on every part except Si2371EDS, and
    // requires the cathode hook only on the avalanche-rated parts.
    super::check_mosfet(component, name, 1, -1);
    if name == CLAMPED {
        super::vishay::check_gate_clamp(component, name);
        super::directfet::check_rails(component, name, 1);
    } else {
        check_split_rails(component, name);
    }
}

// On the unclamped template the diode loop joins the two rails at the
// pin ends. Each rail must also cross its outer channel segment.
fn check_split_rails(component: &Component, name: &str) {
    let lines = super::iec_lines(component);
    let height = 2_540_000;
    let channel = 635_000;
    let terminal = 2_540_000;
    let diode = 3_302_000;
    assert!(
        lines.contains(&[[0, -height], [0, height]].as_slice()),
        "{name} gate plate"
    );
    for y in [height, -height] {
        assert!(
            lines.contains(&[[channel, y], [terminal, y]].as_slice()),
            "{name} missing rail at {y}"
        );
        assert!(
            lines.iter().any(|line| matches!(**line, [[x, a], [end, b]]
                if x == channel && end == channel && a.min(b) < y && y < a.max(b))),
            "{name} channel must cross the rail at {y}"
        );
    }
    let path = [
        [terminal, height],
        [diode, height],
        [diode, -height],
        [terminal, -height],
    ];
    assert!(lines.contains(&path.as_slice()), "{name} diode loop");
    assert!(
        lines.iter().any(|line| matches!(**line, [a, _, tip, end]
            if a == end && tip[0] == diode && tip[1].abs() < height)),
        "{name} body diode must meet the loop"
    );
}

fn check_ratings(component: &Component, part: &Part) {
    let &(name, _, voltage, (current, condition), (resistance, gate, load)) = part;
    let description = component.field("Description");
    assert!(
        description.starts_with(&format!("P-Channel MOSFET, {voltage} VDS, ")),
        "{name} voltage: {description}"
    );
    for rating in [
        format!(", {current} ID ({condition}), "),
        format!(", {resistance} max RDS(on) at VGS={gate} and ID={load}, "),
    ] {
        assert!(
            description.contains(&rating),
            "{name} needs {rating:?}: {description}"
        );
    }
    assert_eq!(
        description.contains(", gate ESD protection, "),
        name == CLAMPED,
        "{name} gate protection"
    );
    if let Some(threshold) = match name {
        "TP0610T" | "TP0610L" => Some("-2.4V"),
        "VP0610T" | "VP0610L" => Some("-3.5V"),
        _ => None,
    } {
        assert!(
            description.contains(&format!("VGS(th) -1 to {threshold} at ID=-250µA")),
            "{name} threshold"
        );
    }
    let (case, ..) = package(name);
    let (ending, _) = lifecycle(name);
    assert!(
        description.ends_with(&format!(", {case}{ending}")),
        "{name} package and lifecycle: {description}"
    );
}

#[test]
fn small_pmos_parts_keep_package_ratings_and_lifecycle() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Transistor_FET.kicad_sym");
    let items = files::load(&path, None)?;
    let mut names = BTreeSet::new();
    for &(maker, parts) in MAKERS {
        for part in parts {
            let &(name, sheet, ..) = part;
            assert!(names.insert(name), "{name} listed twice");
            let component = items
                .iter()
                .find_map(|item| match &item.asset {
                    Asset::Symbol(symbol) if item.name == name => Some(symbol),
                    _ => None,
                })
                .ok_or_else(|| format!("{name} is missing"))?;
            let (case, _, footprint) = package(name);
            let (_, status) = lifecycle(name);
            let rated = if avalanche(name) { " avalanche" } else { "" };
            let esd = if name == CLAMPED { " ESD" } else { "" };
            for (field, expected) in [
                ("Value", name.to_owned()),
                ("Footprint", footprint.to_owned()),
                ("ki_fp_filters", format!("{}*", case.replace('-', "?"))),
                ("Datasheet", sheet.to_owned()),
                (
                    "ki_keywords",
                    format!("{maker} P-Channel PMOS MOSFET {case}{rated}{esd}{status}"),
                ),
            ] {
                assert_eq!(component.field(field), expected, "{name} {field}");
            }
            assert_eq!(component.body_styles, ["Standard", "IEC 60617"], "{name}");
            check_ratings(component, part);
        }
    }
    assert_eq!(names.len(), 17);
    Ok(())
}
