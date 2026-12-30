use super::super::{Asset, Path, files};
use super::{Component, Point, check_mosfet};
use std::collections::BTreeSet;

const DUAL: &str = "DirectFET_SA_Dual_CommonDrain";

// Package drawings, including the MZ exceptions in the original MN family.
// BSF450NE7NH3 has one source land in Fig. 3 despite the cover mentioning ST.
const PACKAGES: &[(&str, &str)] = &[
    ("L6", "IRF6718L2 IRF7748L1"),
    (
        "L8",
        "IRF7739L1 IRF7759L2 IRF7769L1 IRF7779L2 IRF7799L2 IRL7472L1",
    ),
    ("MD", "IRL6283M"),
    ("ME", "IRF60DM206 IRF7480M IRF7486M IRF7580M IRF7780M"),
    ("MF", "IRF40DM229 IRF7483M"),
    (
        "MN",
        "BSB028N06NN3 BSB044N08NN3 BSB056N10NN3 IRF6644 IRF6646 IRF6648 IRF7171M",
    ),
    ("MP", "BSB104N08NP3 IRF6637 IRF6722M"),
    ("MT", "IRF6613 IRF6618 IRF6726M IRF8301M"),
    (
        "MX",
        "BSB008NE2LX BSB012NE2LXI BSB013NE2LXI BSB014N04LX3 BSB015N04NX3
         IRF6616 IRF6620 IRF6628 IRF6635 IRF6714M IRF6715M IRF6716M IRF6717M
         IRF6724M IRF6725M IRF6727M IRF6728M IRF6795M IRF6797M IRF6798M IRF6893M
         IRF6894M IRF6898M IRF7946 IRF8302M IRF8304M IRF8306M IRF8308M IRF9383M",
    ),
    (
        "MZ",
        "BSB165N15NZ3 BSB280N15NZ3 IRF6641 IRF6643 IRF6662 IRF6668 IRF6674 IRF6775M IRF6785",
    ),
    ("S1", "IRF6710S2 IRF6810S"),
    ("S3C", "IRF6892S"),
    ("SA", "IRF6802SD IRL6297SD"),
    ("SB", "IRF7665S2"),
    ("SH", "BSF450NE7NH3 IRF6655 IRF6665"),
    (
        "SQ",
        "BSF030NE2LQ BSF035NE2LQ IRF6621 IRF6622 IRF6631 IRF6711S IRF6712S IRF6713S IRF6721S IRF6811S IRF8327S",
    ),
    ("ST", "IRF6614 IRF6617 IRF6623 IRF6636"),
];

pub(super) fn dual(name: &str) -> bool {
    matches!(name, "IRF6802SD" | "IRL6297SD")
}

pub(super) fn contains(name: &str) -> bool {
    PACKAGES
        .iter()
        .any(|(_, parts)| parts.split_ascii_whitespace().any(|p| p == name))
}

pub(super) fn schottky(name: &str) -> bool {
    matches!(
        name,
        "BSB012NE2LXI"
            | "BSB013NE2LXI"
            | "IRF6728M"
            | "IRF6795M"
            | "IRF6797M"
            | "IRF6798M"
            | "IRF6892S"
            | "IRF6893M"
            | "IRF6894M"
            | "IRF6898M"
            | "IRF8302M"
            | "IRF8306M"
    )
}

// IEC 05-02-01 rotated clockwise. Both hooks turn inward. The single
// cathode line has five straight segments and passes through the apex.
pub(super) fn schottky_bar(line: &[Point], apex: Point) -> bool {
    matches!(line, [start, top, left, right, bottom, end]
        if top[0] < start[0] && start[0] < apex[0] && apex[0] < end[0] && end[0] < bottom[0]
        && top[0] == left[0] && right[0] == bottom[0] && start[1] == top[1] && bottom[1] == end[1]
        && top[1] > left[1] && right[1] > bottom[1] && left[1] == apex[1] && right[1] == apex[1])
}

pub(super) fn check(component: &Component, name: &str) {
    assert!(
        component
            .artwork
            .graphics
            .iter()
            .all(|graphic| graphic.style != 0),
        "{name} unexpected common graphics"
    );
    let groups: u16 = if dual(name) { 2 } else { 1 };
    assert_eq!(component.pins.len(), 3 * usize::from(groups), "{name}");
    for unit in 1..=groups {
        let suffix = if dual(name) {
            unit.to_string()
        } else {
            String::new()
        };
        for (number, role, kind, pos) in [
            (1, "D".to_owned(), "passive", [2_540_000, 5_080_000]),
            (unit * 2, format!("G{suffix}"), "input", [-5_080_000, 0]),
            (
                unit * 2 + 1,
                format!("S{suffix}"),
                "passive",
                [2_540_000, -5_080_000],
            ),
        ] {
            let pad = component
                .pins
                .iter()
                .find(|p| p.unit == unit && p.name == role)
                .unwrap_or_else(|| panic!("{name} unit {unit} {role}"));
            assert_eq!(pad.number, number.to_string(), "{name} {role}");
            assert_eq!(pad.position_nm, pos, "{name} {role}");
            assert_eq!(pad.electrical, kind, "{name} {role}");
            assert_eq!(pad.shape, "line", "{name} {role}");
            assert_eq!(pad.style, 0, "{name} shared {role}");
        }
        check_rails(component, name, unit);
        check_mosfet(
            component,
            name,
            unit,
            if name == "IRF9383M" { -1 } else { 1 },
        );
    }
}

// The outside vertical leg crosses the body diode. Each rail must
// meet a broken channel segment and the inner end of its respective pin.
pub(super) fn check_rails(component: &Component, name: &str, unit: u16) {
    let lines = super::iec_unit_lines(component, unit);
    let inner = |role| {
        let pin = super::unit_pin(component, name, role, unit);
        let [x, y] = pin.position_nm;
        [x, y - y.signum() * pin.length_nm]
    };
    let drain = inner("D");
    let source = inner("S");
    let on_channel = |at: Point| {
        lines.iter().any(|line| {
            matches!(**line, [a,b]
        if a[0]==at[0] && b[0]==at[0] && a[1].min(b[1])<at[1] && at[1]<a[1].max(b[1]))
        })
    };
    let on_diode = |x: i32| {
        lines.iter().any(|line| matches!(**line, [base,corner,tip,end]
        if base==end && tip[0]==x && base[0]<x && x<corner[0]
        && base[1].signum()==-tip[1].signum() && base[1].abs()<source[1].abs() && tip[1].abs()<drain[1].abs()))
    };
    assert!(
        lines
            .iter()
            .any(|line| matches!(**line,[top,upper,lower,bottom]
        if top[1]==drain[1] && bottom[1]==source[1] && top[0]<drain[0] && bottom[0]<source[0]
        && upper[0]>drain[0] && lower[0]>source[0] && upper[0]==lower[0]
        && upper[1]==drain[1] && lower[1]==source[1] && on_diode(upper[0])
        && on_channel(top) && on_channel(bottom))),
        "{name} unit {unit} disconnected rail"
    );
}

fn check_description(component: &Component, name: &str) {
    let desc = component.field("Description");
    assert!(
        desc.contains("V Vds")
            && desc.contains("A Id (")
            && desc.contains("=25°C")
            && desc.contains("mOhm Rds(on) max at Vgs=")
            && desc.contains("V and Id="),
        "{name}"
    );
    assert_eq!(desc.contains("Schottky"), schottky(name), "{name}");
    let channel = if name == "IRF9383M" {
        "P-Channel"
    } else {
        "N-Channel"
    };
    assert!(desc.contains(channel), "{name} {desc}");
    // Keep the original symbol ID so existing schematic links resolve.
    // The part on the Infineon data sheet has an L in its ordering code.
    let expected_value = if name == "IRF7486M" { "IRL7486M" } else { name };
    assert_eq!(component.field("Value"), expected_value, "{name}");
    assert!(
        component.field("Datasheet").starts_with("https://"),
        "{name}"
    );
    // EOL notice 264 covers the TR1 reels only.
    if matches!(
        name,
        "IRF7759L2" | "IRF7779L2" | "IRF7799L2" | "IRF8306M" | "IRF8308M" | "IRF8327S" | "IRF9383M"
    ) {
        let keywords = component.field("ki_keywords").to_ascii_lowercase();
        assert!(
            !keywords
                .split_ascii_whitespace()
                .any(|k| matches!(k, "obsolete" | "discontinued" | "nrnd" | "eol")),
            "{name}"
        );
    }
    let condition = match name {
        "IRF9383M" => "-30V Vds, -22A Id (Ta=25°C), 2.9mOhm Rds(on) max at Vgs=-10V",
        "IRL7472L1" => "375A package limit, 645A Id (silicon limit, Tc=25°C)",
        "IRF6644" => "57A Id (silicon limit, Tc=25°C)",
        "IRF7946" => "90A package limit, 198A Id (silicon limit, Tc=25°C)",
        "IRL6297SD" => "4.9mOhm Rds(on) max at Vgs=4.5V",
        "BSB012NE2LXI" | "BSB013NE2LXI" => "Schottky-like",
        _ => "MOSFET",
    };
    assert!(desc.contains(condition), "{name} {desc}");
}

#[test]
fn directfet_parts_keep_package_and_rating_conditions() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Transistor_FET.kicad_sym");
    let items = files::load(&path, None)?;
    let mut names = BTreeSet::new();
    for &(code, parts) in PACKAGES {
        let footprint = if code == "SA" {
            format!("TIARA:{DUAL}")
        } else {
            format!("Package_DirectFET:DirectFET_{code}")
        };
        let filter = footprint
            .split_once(':')
            .ok_or("missing nickname")?
            .1
            .replace('_', "?");
        for name in parts.split_ascii_whitespace() {
            assert!(names.insert(name), "{name}");
            let item = items
                .iter()
                .find(|i| i.name == name)
                .ok_or_else(|| name.to_owned())?;
            let Asset::Symbol(component) = &item.asset else {
                panic!("{name}")
            };
            assert_eq!(component.body_styles, ["Standard", "IEC 60617"], "{name}");
            assert_eq!(component.field("Footprint"), footprint, "{name}");
            assert_eq!(component.field("ki_fp_filters"), filter, "{name}");
            check_description(component, name);
        }
    }
    let actual: BTreeSet<_> = items
        .iter()
        .filter_map(|item| {
            let Asset::Symbol(component) = &item.asset else {
                return None;
            };
            let footprint = component.field("Footprint");
            (footprint.starts_with("Package_DirectFET:")
                || footprint.starts_with("TIARA:DirectFET_"))
            .then_some(item.name.as_str())
        })
        .collect();
    assert_eq!(names, actual);
    assert_eq!(names.len(), 92);
    Ok(())
}

#[test]
fn directfet_sa_has_independent_gates_and_sources_and_one_drain() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
        "../../../libraries/kicad/TIARA.pretty/{DUAL}.kicad_mod"
    ));
    let items = files::load(&path, None)?;
    let Asset::Footprint(model) = &items.first().ok_or("missing SA footprint")?.asset else {
        panic!("{DUAL}")
    };
    assert_eq!(model.pads.len(), 8);
    // IRF6802SD and IRL6297SD p.7, PCB top view. The gate marking is
    // at the lower left after rotating the package to this orientation.
    let mut expected = vec![
        ("2", [-0.8, 0.65], [0.55, 0.55]),
        ("3", [-0.625, -0.55], [0.9, 0.75]),
        ("4", [0.8, 0.65], [0.55, 0.55]),
        ("5", [0.625, -0.55], [0.9, 0.75]),
    ];
    for x in [-2.45, 2.45] {
        for y in [-0.825, 0.825] {
            expected.push(("1", [x, y], [0.9, 1.25]));
        }
    }
    let close = |a: [f64; 2], b: [f64; 2]| a.into_iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-6);
    for (number, pos, size) in expected {
        assert!(
            model.pads.iter().any(|p| p.number == number
                && p.kind == "smd"
                && p.shape == "rect"
                && p.angle.abs() < 1e-6
                && close(p.position_mm, pos)
                && close(p.size_mm, size)
                && ["F.Cu", "F.Paste", "F.Mask"]
                    .iter()
                    .all(|l| p.layers.iter().any(|s| s == l))),
            "SA pad {number} at {pos:?}"
        );
    }
    Ok(())
}
