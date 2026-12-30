use super::super::{Asset, Path, files};
use super::avalanche::covers_window;
use std::collections::BTreeSet;

// Name, Id (A), Vds (V), Rds(on) at 10 V and at 4.5 V (mOhm, empty when
// unrated), Qgd (nC), and gate charge test current (A).
type Part = (
    &'static str,
    u32,
    u32,
    &'static str,
    &'static str,
    &'static str,
    u32,
);

// Centre and size in mm. Rows with y > 0 also stand for their mirror at -y.
type Rect = ([f64; 2], [f64; 2]);

struct Package {
    footprint: &'static str,
    label: &'static str,
    // Test current for Rds(on) at 4.5 V.
    logic_id: u32,
    parts: &'static [Part],
    pitch: f64,
    lead_x: f64,
    lead_size: [f64; 2],
    drain: &'static [Rect],
    windows: &'static [Rect],
}

const PACKAGES: &[Package] = &[
    Package {
        footprint: "Vishay_PowerPAK_8x8L_BWL_P2mm",
        label: "BWL",
        logic_id: 20,
        parts: &[
            ("SQJQ112E", 296, 100, "2.53", "", "37", 20),
            ("SQJQ114EL", 136, 100, "5.5", "6.2", "14", 20),
            ("SQJQ116EL", 61, 100, "9.2", "10.3", "12", 20),
            ("SQJQ130EL", 445, 30, "0.52", "0.7", "56", 30),
            ("SQJQ140E", 701, 40, "0.53", "", "41", 40),
            ("SQJQ142E", 345, 40, "1.24", "", "20.1", 20),
            ("SQJQ144AE", 575, 40, "0.9", "", "25", 30),
            ("SQJQ146E", 487, 40, "0.7", "", "33", 40),
            ("SQJQ148E", 375, 40, "1.6", "", "24", 30),
            ("SQJQ150E", 233, 40, "1.9", "", "17", 20),
            ("SQJQ160E", 602, 60, "0.85", "", "42", 50),
            ("SQJQ160EL", 461, 60, "0.8", "1.1", "31", 50),
            ("SQJQ184E", 430, 80, "1.4", "", "36", 50),
            ("SQJQ186E", 245, 80, "2.3", "", "26", 50),
        ],
        pitch: 2.0,
        lead_x: -3.745,
        lead_size: [1.3, 1.28],
        drain: &[
            ([1.08, 0.0], [3.85, 6.82]),
            ([3.35, 3.028], [1.09, 0.534]),
            ([4.045, 2.175], [0.7, 4.05]),
            ([4.045, 2.075], [0.7, 3.85]),
        ],
        windows: &[
            ([-0.17, 0.825], [1.05, 1.4]),
            ([-0.17, 2.475], [1.05, 1.4]),
            ([1.08, 0.825], [1.05, 1.4]),
            ([1.08, 2.475], [1.05, 1.4]),
            ([2.33, 0.825], [1.05, 1.4]),
            ([2.33, 2.475], [1.05, 1.4]),
            ([4.045, 1.1], [0.5, 1.45]),
            ([4.045, 2.8], [0.5, 1.45]),
        ],
    },
    Package {
        footprint: "Vishay_PowerPAK_8x8L_Single_P2.03mm",
        label: "Single",
        logic_id: 10,
        parts: &[
            ("SQJQ100E", 200, 40, "1.5", "", "13", 10),
            ("SQJQ100EL", 200, 40, "1.2", "1.5", "20", 10),
            ("SQJQ402E", 200, 40, "1.7", "2", "29", 40),
            ("SQJQ404E", 200, 40, "1.72", "", "27", 40),
            ("SQJQ410EL", 135, 100, "3.4", "4", "20", 10),
            ("SQJQ466E", 200, 60, "1.9", "", "14", 10),
            ("SQJQ480E", 150, 80, "3", "", "21", 10),
        ],
        pitch: 2.03,
        lead_x: -3.64,
        lead_size: [0.82, 1.15],
        drain: &[
            ([1.755, 0.0], [4.59, 6.9]),
            ([3.8, 0.0], [0.5, 8.0]),
            ([-0.865, 3.59], [0.85, 1.07]),
        ],
        windows: &[
            ([0.31, 0.85], [1.4, 1.35]),
            ([0.31, 2.55], [1.4, 1.35]),
            ([2.06, 0.85], [1.4, 1.35]),
            ([2.06, 2.55], [1.4, 1.35]),
            ([3.82, 0.975], [0.34, 1.6]),
            ([3.82, 2.925], [0.34, 1.6]),
            ([-0.915, 3.59], [0.55, 0.75]),
        ],
    },
];

pub(in super::super) fn contains(name: &str) -> bool {
    PACKAGES
        .iter()
        .any(|package| package.parts.iter().any(|part| part.0 == name))
}

// Gate charge is specified at half the rated Vds. Every 200 A rating in this
// group is a package limit.
fn description(package: &Package, part: Part) -> String {
    let (name, amps, vds, ron, logic_ron, charge, charge_id) = part;
    let limit = if amps == 200 { "package limited, " } else { "" };
    let ron_id = if name == "SQJQ466E" { 10 } else { 20 };
    let logic = if logic_ron.is_empty() {
        String::new()
    } else {
        format!(
            "{logic_ron}mOhm max at Vgs=4.5V and Id={}A, ",
            package.logic_id
        )
    };
    let charge_vds = vds / 2;
    let label = package.label;
    format!(
        "{amps}A Id ({limit}Tc=25°C), {vds}V Vds, N-Channel TrenchFET MOSFET, \
         {ron}mOhm Rds(on) max at Vgs=10V and Id={ron_id}A, {logic}\
         Qgd {charge}nC typ at Vgs=10V, Vds={charge_vds}V, Id={charge_id}A, \
         -55 to 175°C, PowerPAK 8x8L {label}"
    )
}

#[test]
fn powerpak_parts_keep_package_and_rating_conditions() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Transistor_FET.kicad_sym");
    let items = files::load(&path, None)?;
    let mut names = BTreeSet::new();
    for package in PACKAGES {
        let footprint = format!("TIARA:{}", package.footprint);
        let mut found = BTreeSet::new();
        for item in &items {
            if let Asset::Symbol(component) = &item.asset
                && component.field("Footprint") == footprint
            {
                found.insert(item.name.as_str());
            }
        }
        let mut listed: BTreeSet<_> = package.parts.iter().map(|part| part.0).collect();
        listed.extend(super::vishay::parts_on(&footprint));
        assert_eq!(found, listed, "{footprint}");

        for &part in package.parts {
            let name = part.0;
            assert!(names.insert(name), "{name} listed twice");
            let item = items
                .iter()
                .find(|item| item.name == name)
                .ok_or_else(|| name.to_owned())?;
            let Asset::Symbol(component) = &item.asset else {
                panic!("{name}")
            };
            assert_eq!(component.body_styles, ["Standard", "IEC 60617"], "{name}");
            assert_eq!(
                component.field("Description"),
                description(package, part),
                "{name}"
            );
            assert_eq!(
                component.field("ki_fp_filters"),
                format!("{}*", package.footprint),
                "{name}"
            );
            assert!(
                component
                    .field("Datasheet")
                    .starts_with("https://www.vishay.com/docs/"),
                "{name}"
            );
            assert!(
                component
                    .field("ki_keywords")
                    .split_ascii_whitespace()
                    .any(|keyword| keyword == "avalanche"),
                "{name}"
            );
        }
    }
    assert_eq!(names.len(), 21);
    Ok(())
}

pub(super) const LEAD: &[&str] = &["F.Cu", "F.Paste", "F.Mask"];
pub(super) const DRAIN: &[&str] = &["F.Cu", "F.Mask"];
pub(super) const STENCIL: &[&str] = &["F.Paste"];

fn mirrored(rects: &[Rect]) -> impl Iterator<Item = Rect> {
    rects.iter().flat_map(|&([x, y], size)| {
        let mirror = (y > 0.0).then_some(([x, -y], size));
        std::iter::once(([x, y], size)).chain(mirror)
    })
}

pub(super) fn close(actual: [f64; 2], expected: [f64; 2]) -> bool {
    actual
        .into_iter()
        .zip(expected)
        .all(|(a, b)| (a - b).abs() < 1e-6)
}

pub(super) fn on_layers(pad: &tiara_parts::Pad, layers: &[&str]) -> bool {
    LEAD.iter()
        .all(|layer| pad.layers.iter().any(|l| l == layer) == layers.contains(layer))
}

#[test]
fn powerpak_land_patterns_keep_three_sources_gate_and_drain() -> Result<(), String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries/kicad/TIARA.pretty");
    // Vishay 63818 specifies larger lands than the older AN913 drawing.
    // The drain rectangles overlap. Paste windows are TIARA's initial layout.
    let so8l = Package {
        footprint: "Vishay_PowerPAK_SO-8L_Single_P1.27mm",
        label: "SO-8L",
        logic_id: 0,
        parts: &[],
        pitch: 1.27,
        lead_x: -2.715,
        lead_size: [0.82, 0.41],
        drain: &[
            ([1.055, 0.0], [4.14, 4.061]),
            ([2.87, 0.0], [0.51, 5.0]),
            ([0.0, 0.0], [0.61, 5.251]),
        ],
        windows: &[
            ([0.075, 0.0], [1.05, 1.15]),
            ([0.075, 1.35], [1.05, 1.15]),
            ([1.325, 0.0], [1.05, 1.15]),
            ([1.325, 1.35], [1.05, 1.15]),
            ([2.87, 0.6], [0.4, 1.0]),
            ([2.87, 1.8], [0.4, 1.0]),
            ([0.0, 2.328], [0.4, 0.4]),
        ],
    };
    for package in PACKAGES.iter().chain([&so8l]) {
        let name = package.footprint;
        let items = files::load(&dir.join(format!("{name}.kicad_mod")), None)?;
        let Asset::Footprint(model) = &items.first().ok_or("missing footprint")?.asset else {
            panic!("{name}")
        };
        let mut expected = Vec::new();
        for (number, row) in ["1", "2", "3", "4"].into_iter().zip([-1.5, -0.5, 0.5, 1.5]) {
            let centre = [package.lead_x, row * package.pitch];
            expected.push((number, LEAD, centre, package.lead_size));
        }
        expected.extend(mirrored(package.drain).map(|(at, size)| ("5", DRAIN, at, size)));
        expected.extend(mirrored(package.windows).map(|(at, size)| ("", STENCIL, at, size)));

        assert_eq!(model.pads.len(), expected.len(), "{name} pad count");
        for (number, layers, at, size) in expected {
            let count = model
                .pads
                .iter()
                .filter(|pad| {
                    pad.number == number
                        && on_layers(pad, layers)
                        && close(pad.position_mm, at)
                        && close(pad.size_mm, size)
                })
                .count();
            assert_eq!(count, 1, "{name} pad {number:?} at {at:?}");
        }
        for window in model.pads.iter().filter(|pad| pad.number.is_empty()) {
            for layer in ["F.Cu", "F.Mask"] {
                assert!(
                    covers_window(&model.pads, window, layer, false),
                    "{name} paste outside {layer} at {:?}",
                    window.position_mm
                );
            }
        }
    }
    Ok(())
}
