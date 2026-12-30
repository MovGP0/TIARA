mod avalanche;
mod cp4;
mod darlington;
mod digital;
mod directfet;
mod dnh0008a;
mod dso87;
mod dual;
mod dual_cool;
mod dual_fet;
mod dualgate;
mod egan;
mod gan;
mod independent_pairs;
mod jfet;
mod jfet_packages;
mod kelvin;
mod leadless_ratings;
mod lfpak33;
mod module_ratings;
mod multi_pad_packages;
mod multi_pad_ratings;
mod networks;
mod onsemi_488aa;
mod power_mosfets;
mod power_packages;
mod powerpak;
mod shared_fets;
mod silicon_carbide;
mod silicon_carbide_pads;
mod small_pmos;
mod small_switch_ratings;
mod small_switches;
mod so8;
mod special;
mod stacked_mosfets;
mod switch_footprints;
mod switch_ratings;
mod switches;
mod vishay;

pub(super) fn connected_pads(name: &str, unit: u16) -> Option<&'static [&'static [&'static str]]> {
    if name == "DMG9926UDM" {
        return Some(&[&["2", "5"]]);
    }
    if name == "FDC6330L" {
        return Some(&[&["2", "3"]]);
    }
    if has_dual_drains(name) {
        return Some(if unit == 1 {
            &[&["7", "8"]]
        } else {
            &[&["5", "6"]]
        });
    }
    if is_powerpak(name) || name == "SQJQ131EL" {
        return Some(&[&["2", "3", "4"]]);
    }
    if is_avalanche(name) || vishay::stacked_sources(name) {
        return Some(&[&["1", "2", "3"]]);
    }
    match name {
        "PGA26E07BA" | "PGA26E19BA" | "IGLD60R070D1" | "IGLD60R190D1" => {
            return Some(&[&["1", "2", "3", "4"], &["5", "6", "9"]]);
        }
        "SGT65R65AL" => return Some(&[&["1", "2"], &["5", "6", "7", "8"]]),
        "IGO60R070D1" => {
            return Some(&[
                &["1", "2", "3", "4", "5", "6", "7", "21"],
                &["9", "10"],
                &["13", "14", "15", "16", "17", "18"],
            ]);
        }
        "IGOT60R070D1" => {
            return Some(&[
                &["1", "2", "3", "4", "5", "6", "7"],
                &["9", "10"],
                &["13", "14", "15", "16", "17", "18"],
            ]);
        }
        _ => {}
    }
    if kelvin::contains(name) {
        return Some(&[&["3", "4", "5"], &["6", "7", "8", "9", "10"]]);
    }
    if stacked_mosfets::eight_leads(name) {
        return Some(&[&["1", "2", "3"], &["5", "6", "7", "8"]]);
    }
    if let Some(groups) = stacked_mosfets::leadless_pads(name) {
        return Some(groups);
    }
    if stacked_mosfets::six_leads(name) {
        return Some(&[&["1", "2", "5", "6"]]);
    }
    if egan::contains(name) {
        return Some(&[&["2", "4"]]);
    }
    silicon_carbide::connected_pads(name)
}

use tiara_parts::{
    Component, Terminal,
    drawing::{Geometry, Point},
};

const IEC_STYLE: u16 = 2;

#[test]
fn both_transistor_families_offer_the_iec_style_for_each_pin_order() -> Result<(), String> {
    for (lib, kinds, orders, named) in [
        (
            "Transistor_BJT",
            ["NPN", "PNP"],
            &["BEC", "BCE", "CEB", "CBE", "EBC", "ECB", "BCEC", "ECBC"][..],
            &[
                "BC547",
                "BC557",
                "BFR92",
                "BC240",
                "BCP53",
                "BCP56",
                "PBSS301PZ",
                "PZT3904",
                "PZT3906",
            ][..],
        ),
        (
            "Transistor_FET",
            ["NMOS", "PMOS"],
            &["GSD", "GDS", "DGS", "DSG", "SGD", "GDSD", "SDGD"][..],
            &[
                "Q_NMOS_GSSD",
                "Q_PMOS_SDG",
                "2N7002",
                "DMP3099L",
                "IPT60R055CM8",
                "DMN61D8LQ",
                "Q_Dual_NMOS_G1S2G2D2S1D1",
                "Q_Dual_NMOS_S1G1D2S2G2D1",
                "Q_Dual_NMOS_S1G1S2G2D2D1",
                "Q_Dual_NMOS_S1G1S2G2D2D2D1D1",
                "Q_Dual_PMOS_G1S2G2D2S1D1",
                "Q_Dual_PMOS_S1G1D2S2G2D1",
                "Q_Dual_PMOS_S1G1S2G2D2D2D1D1",
                "Q_Dual_NMOS_PMOS_G1S2G2D2S1D1",
                "DMC2053UVT",
                "DMC3071LVT",
            ][..],
        ),
    ] {
        let path = super::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../../libraries/kicad/{lib}.kicad_sym"));
        let items = super::files::load(&path, None)?;
        let required = |name: &str| {
            assert!(items.iter().any(|item| item.name == name &&
                matches!(&item.asset, super::Asset::Symbol(c) if c.body_styles == ["Standard", "IEC 60617"])), "{lib}/{name}");
        };
        for kind in kinds {
            for order in orders {
                required(&format!("Q_{kind}_{order}"));
            }
        }
        for name in named {
            required(name);
        }
    }
    Ok(())
}

#[test]
fn kicad_discrete_transistors_keep_pads_and_iec_polarity() -> Result<(), String> {
    super::check_libraries(
        [("Transistor_BJT", 391), ("Transistor_FET", 608)],
        |component, name, style| {
            check_bond(component, name, style);
            if style == IEC_STYLE {
                check(component, name);
            }
        },
    )
}

pub(super) use avalanche::is_avalanche;
pub(super) use dual_fet::{has_dual_drains, is_dual_fet};
pub(super) use powerpak::contains as is_powerpak;
use so8::is_so8_pair;

pub(super) fn is_dual(name: &str) -> bool {
    dual::parent(name).is_some() || matches!(name, "MAT02" | "SSM2210" | "SSM2220")
}

fn check_matched_pair(component: &Component, name: &str) {
    assert!(
        component
            .field("Description")
            .ends_with("obsolete (Analog Devices)")
    );
    assert!(
        component
            .field("ki_keywords")
            .split_whitespace()
            .any(|k| k == "obsolete")
    );
    assert_eq!(component.pins.len(), 6, "{name}");
    // Pins 4 and 5 are unconnected inside both eight-lead SSM packages.
    let second = if name == "MAT02" {
        ["6", "5", "4"]
    } else {
        ["8", "7", "6"]
    };
    let polarity = if name == "SSM2220" { -1 } else { 1 };
    for (unit, numbers) in [(1, ["1", "2", "3"]), (2, second)] {
        let (_, direction) = open_arrow(&iec_unit_lines(component, unit), name);
        for (role, number) in ["C", "B", "E"].into_iter().zip(numbers) {
            let pad = component
                .pins
                .iter()
                .find(|p| p.number == number)
                .unwrap_or_else(|| panic!("{name} missing pad {number}"));
            assert_eq!((pad.unit, pad.style), (unit, 0), "{name} pad {number}");
            let suffix = if name == "MAT02" {
                String::new()
            } else {
                unit.to_string()
            };
            assert_eq!(pad.name, format!("{role}{suffix}"), "{name} pad {number}");
            if role == "E" {
                assert_eq!(
                    direction,
                    [polarity, polarity * pad.position_nm[1].signum()],
                    "{name} unit {unit}"
                );
            }
        }
    }
}

fn check(component: &Component, name: &str) {
    // The last item lists the roles of pads 1, 2, ... in order.
    let (kind, roles) = match name {
        "MAT02" | "SSM2210" | "SSM2220" => return check_matched_pair(component, name),
        "2N2646" | "2N2647" => return special::unijunction(component, name),
        "320S14-U" => return special::quad(component),
        "Q_PNP_ACAB" => return special::composite(component),
        "BFR92" => {
            assert_eq!(component.field("Footprint"), "Package_TO_SOT_SMD:SOT-23");
            assert!(
                component
                    .field("Datasheet")
                    .ends_with("/PHILIPS/BFR92.html")
            );
            assert_eq!(component.field("ki_fp_filters"), "SOT?23*");
            assert!(component.field("Description").ends_with("SOT-23"));
            assert_eq!(component.field("Sim.Pins"), "1=B 2=E 3=C");
            ("Q_NPN", "BEC")
        }
        "BC240" => {
            assert!(component.field("Datasheet").is_empty());
            ("Q_NPN", "CEB")
        }
        "BCP53" | "PBSS301PZ" | "PZT3906" => ("Q_PNP", "BCEC"),
        "BCP56" | "PZT3904" => ("Q_NPN", "BCEC"),
        "BC557" => ("Q_PNP", "CBE"),
        _ if directfet::contains(name) => return directfet::check(component, name),
        _ if jfet_packages::contains(name) => return jfet_packages::check(component, name),
        _ if small_pmos::contains(name) => return small_pmos::check(component, name),
        _ if power_mosfets::contains(name) => return power_mosfets::check(component, name),
        _ if gan::contains(name) => return gan::check(component, name),
        _ if kelvin::contains(name) => return kelvin::check(component, name),
        _ if dualgate::contains(name) => return dualgate::check(component, name),
        _ if stacked_mosfets::six_leads(name)
            || stacked_mosfets::eight_leads(name)
            || stacked_mosfets::leadless(name) =>
        {
            return stacked_mosfets::check(component, name);
        }
        _ if egan::contains(name) => return egan::check(component, name),
        _ if small_switches::contains(name) => return small_switches::check(component, name),
        _ if jfet::contains(name) => return jfet::check(component, name),
        _ if silicon_carbide::contains(name) => return silicon_carbide::check(component, name),
        _ if vishay::contains(name) => return vishay::check(component, name),
        _ if is_powerpak(name) => ("Q_NMOS", "GSSSD"),
        _ if is_avalanche(name) => ("Q_NMOS", "SSSGD"),
        _ if independent_pairs::contains(name) => return independent_pairs::check(component, name),
        _ if shared_fets::contains(name) => return shared_fets::check(component, name),
        _ if switches::contains(name) => return switches::check(component, name),
        _ if is_dual_fet(name) => return dual_fet::check(component, name),
        "DMP3099L" => ("Q_PMOS", "GSD"),
        "BC547" => ("Q_NPN", "CBE"),
        "2N7002" => ("Q_NMOS", "GSD"),
        "IPT60R055CM8" => ("Q_NMOS", "GSSD"),
        // The protected relay driver has its own artwork.
        "DMN61D8LQ" => ("", "GSD"),
        _ => match name.rsplit_once('_') {
            Some((kind @ ("Q_NPN" | "Q_PNP" | "Q_NMOS" | "Q_PMOS"), roles))
                if roles.chars().all(|role| role.is_ascii_uppercase()) =>
            {
                (kind, roles)
            }
            _ => return,
        },
    };
    assert_eq!(component.body_styles, ["Standard", "IEC 60617"], "{name}");
    assert!(
        component.artwork.graphics.iter().all(|g| g.style != 0),
        "{name} unexpected common graphics"
    );
    check_pads(component, name, roles);
    match kind {
        "Q_NPN" => check_bipolar(component, name, 1),
        "Q_PNP" => check_bipolar(component, name, -1),
        "Q_NMOS" => check_mosfet(component, name, 1, 1),
        "Q_PMOS" => check_mosfet(component, name, 1, -1),
        _ => check_relay_driver(component),
    }
}

fn check_pads(component: &Component, name: &str, roles: &str) {
    // The long Standard gate on Q_NMOS_SGD is shorter in the IEC drawing.
    // Its external connection remains fixed, just like the shared pins.
    let pins = |style| {
        component
            .pins
            .iter()
            .filter(move |p| p.unit == 1 && (p.style == 0 || p.style == style))
    };
    for style in [1, IEC_STYLE] {
        assert_eq!(pins(style).count(), roles.len(), "{name} pad count");
    }
    let driver_source = matches!(name, "Q_NMOS_GSSD" | "IPT60R055CM8");
    for (index, role) in roles.chars().enumerate() {
        let number = (index + 1).to_string();
        let expected = if driver_source && index == 1 {
            "DS".to_owned()
        } else {
            role.to_string()
        };
        for style in [1, IEC_STYLE] {
            let pad = pins(style)
                .find(|p| p.number == number)
                .unwrap_or_else(|| panic!("{name} pad {number}"));
            assert_eq!(pad.name, expected, "{name} pad {number}");
        }
    }
    if driver_source {
        assert_ne!(
            pin(component, name, "DS").position_nm,
            pin(component, name, "S").position_nm,
            "{name} driver source"
        );
    }
}

fn pin<'a>(component: &'a Component, name: &str, role: &str) -> &'a Terminal {
    component
        .pins
        .iter()
        .find(|p| p.name == role && matches!(p.style, 0 | IEC_STYLE))
        .unwrap_or_else(|| panic!("{name} pin {role}"))
}

fn unit_pin<'a>(component: &'a Component, name: &str, role: &str, unit: u16) -> &'a Terminal {
    component
        .pins
        .iter()
        .find(|p| {
            p.unit == unit
                && (p.name == role
                    || ((is_so8_pair(name) || directfet::dual(name)) && p.name.starts_with(role)))
                && matches!(p.style, 0 | IEC_STYLE)
        })
        .unwrap_or_else(|| panic!("{name} pin {role}"))
}

fn iec_lines(component: &Component) -> Vec<&[Point]> {
    iec_unit_lines(component, 1)
}

fn iec_unit_lines(component: &Component, unit: u16) -> Vec<&[Point]> {
    component
        .artwork
        .graphics
        .iter()
        .filter(|graphic| graphic.unit == 0 || graphic.unit == unit)
        .filter_map(|graphic| match &graphic.geometry {
            Geometry::Polyline { points } if graphic.style == IEC_STYLE => Some(points.as_slice()),
            _ => None,
        })
        .collect()
}

/// The tip and pointing direction of the only open arrow, which is the only
/// three-point line with equal Manhattan distances from the tip.
fn open_arrow(lines: &[&[Point]], name: &str) -> (Point, Point) {
    let leg = |tip: &Point, barb: &Point| tip[0].abs_diff(barb[0]) + tip[1].abs_diff(barb[1]);
    let arrows: Vec<_> = lines
        .iter()
        .filter_map(|line| match *line {
            [first, tip, last] if leg(tip, first) == leg(tip, last) => Some((
                *tip,
                [0, 1].map(|axis| (2 * tip[axis] - first[axis] - last[axis]).signum()),
            )),
            _ => None,
        })
        .collect();
    let [arrow] = arrows.as_slice() else {
        panic!("{name} needs one open arrow, found {}", arrows.len());
    };
    *arrow
}

// Polarity is 1 for NPN and N-channel parts, -1 for PNP and P-channel parts.
fn check_bipolar(component: &Component, name: &str, polarity: i32) {
    let emitter = pin(component, name, "E").position_nm[1].signum();
    let (tip, direction) = open_arrow(&iec_lines(component), name);
    assert_eq!(tip[1].signum(), emitter, "{name} arrow is on the emitter");
    assert_eq!(
        direction,
        [polarity, polarity * emitter],
        "{name} emitter arrow"
    );
}

fn standard_lines(component: &Component) -> Vec<&[Point]> {
    component
        .artwork
        .graphics
        .iter()
        .filter_map(|graphic| match &graphic.geometry {
            Geometry::Polyline { points } if graphic.style == 1 => Some(points.as_slice()),
            _ => None,
        })
        .collect()
}

// The tip and direction of each closed triangle that starts at its tip.
fn standard_triangles(component: &Component) -> Vec<(Point, Point)> {
    standard_lines(component)
        .iter()
        .filter_map(|line| match **line {
            [tip, a, b, end] if tip == end => Some((
                tip,
                [0, 1].map(|axis| (2 * tip[axis] - a[axis] - b[axis]).signum()),
            )),
            _ => None,
        })
        .collect()
}

// The substrate arrow and body diode are the only closed triangles.
fn check_standard_polarity(component: &Component, name: &str, polarity: i32) {
    check_standard_directions(&standard_triangles(component), name, polarity);
}

fn check_standard_directions(triangles: &[(Point, Point)], name: &str, polarity: i32) {
    let mut actual: Vec<_> = triangles.iter().map(|(_, direction)| *direction).collect();
    actual.sort_unstable();
    let mut expected = [[-polarity, 0], [0, polarity]];
    expected.sort_unstable();
    assert_eq!(actual, expected, "{name} Standard polarity");
}

fn check_three_pin_mosfet(component: &Component, name: &str, roles: &str, polarity: i32) {
    let graphics = &component.artwork.graphics;
    assert!(
        graphics.iter().all(|g| g.style != 0),
        "{name} unexpected common graphics"
    );
    check_pads(component, name, roles);
    jfet::check_terminals(component, name);
    if small_switches::clamped(name) {
        small_switches::check_standard_clamp(component, name);
    } else {
        check_standard_polarity(component, name, polarity);
    }
    check_mosfet(component, name, 1, polarity);
    if small_switches::clamped(name) || small_switches::single_protection(name) {
        small_switches::check_protection(component, name);
    } else if gate_clamped(name) {
        vishay::check_gate_clamp(component, name);
        directfet::check_rails(component, name, 1);
    } else {
        small_pmos::check_split_rails(component, name);
    }
}

// Two opposed diodes between gate and source.
fn gate_clamped(name: &str) -> bool {
    vishay::clamped(name) || power_mosfets::clamped(name) || small_switches::clamped(name)
}

// Any diode drawn to the left of the transistor.
fn gate_protected(name: &str) -> bool {
    gate_clamped(name) || small_switches::single_protection(name)
}

fn check_mosfet(component: &Component, name: &str, unit: u16, polarity: i32) {
    let lines = iec_unit_lines(component, unit);
    let (tip, direction) = open_arrow(&lines, name);
    assert_eq!(tip[1], 0, "{name} arrow is centred");
    // The channel lies to the left of the arrow.
    assert_eq!(direction, [-polarity, 0], "{name} substrate arrow");

    check_gate_and_source(component, name, unit, &lines);
    if small_switches::depletion(name) {
        small_switches::check_depletion_channel(&lines, tip[0], name);
    } else {
        check_enhancement_channel(&lines, tip[0], name);
    }
    if is_avalanche(name)
        || directfet::contains(name)
        || vishay::contains(name)
        || small_pmos::contains(name)
        || power_mosfets::contains(name)
        || small_switches::contains(name)
    {
        avalanche::check_arrow_clearance(&lines, tip, name);
    }

    // The body diode conducts towards the drain only in N-channel parts.
    let diodes: Vec<_> = lines
        .iter()
        .filter_map(|line| match *line {
            [start, corner, apex, end]
                if start == end
                    && start[1] == corner[1]
                    && (!gate_protected(name) || apex[0] > tip[0]) =>
            {
                Some((*apex, (apex[1] - start[1]).signum()))
            }
            _ => None,
        })
        .collect();
    let [(apex, forward)] = diodes.as_slice() else {
        panic!("{name} needs one body diode, found {}", diodes.len());
    };
    let drain = unit_pin(component, name, "D", unit).position_nm[1].signum();
    assert_eq!(*forward, polarity * drain, "{name} body diode");
    if directfet::schottky(name) {
        assert!(
            lines
                .iter()
                .any(|line| directfet::schottky_bar(line, *apex)),
            "{name} Schottky cathode"
        );
        return;
    }
    assert!(
        lines.iter().any(|line| {
            matches!(*line, [from, to, rest @ ..]
                if avalanche::valid_hook(name, unit, *to, rest)
                    && from[1] == apex[1]
                    && to[1] == apex[1]
                    && from[0].min(to[0]) < apex[0]
                    && from[0].max(to[0]) > apex[0])
        }),
        "{name} cathode bar"
    );
}

fn check_enhancement_channel(lines: &[&[Point]], arrow_x: i32, name: &str) {
    let channel = lines
        .iter()
        .filter_map(|line| match **line {
            [[x, y1], [end, y2]] if x == end && y1 != y2 && x < arrow_x => Some(x),
            _ => None,
        })
        .max()
        .unwrap_or_else(|| panic!("{name} missing channel"));
    let mut segments: Vec<_> = lines
        .iter()
        .filter_map(|line| match **line {
            [[x1, a], [x2, b]] if x1 == channel && x2 == channel => Some((a.min(b), a.max(b))),
            _ => None,
        })
        .collect();
    segments.sort_unstable();
    assert_eq!(segments.len(), 3, "{name} enhancement channel");
    // Round stroke caps span one pen width across each gap.
    assert!(
        segments
            .windows(2)
            .all(|pair| pair[1].0 - pair[0].1 > 203_200),
        "{name} merged channel strokes {segments:?}"
    );
}

fn check_gate_and_source(component: &Component, name: &str, unit: u16, lines: &[&[Point]]) {
    let source = unit_pin(component, name, "S", unit);
    let [x, y] = source.position_nm;
    let inner = y - y.signum() * source.length_nm;
    let start = |role| {
        let p = unit_pin(component, name, role, unit);
        [p.position_nm[0] + p.length_nm, p.position_nm[1]]
    };
    if small_switches::single_protection(name) {
        small_switches::check_series_gate(lines, name, start("G"));
    } else {
        assert!(
            lines.iter().any(|line| if lfpak33::contains(name) || is_powerpak(name) || directfet::contains(name) || vishay::contains(name) || silicon_carbide::three_lead(name) || gate_clamped(name) {
                // Leave room below the gate for the ESD clamp return.
                let gate_y = if gate_clamped(name) { -2_032_000 } else { inner };
                lfpak33::valid_gate(line, start("G"), gate_y)
            } else {
                matches!(**line, [lead, _, bend, gate]
                    if lead == start("G") && bend[1] == inner &&
                        if is_avalanche(name) {
                            gate[0] == bend[0] && gate[1].signum() == -inner.signum() && (1_460_000..inner.abs()).contains(&gate[1].abs())
                        } else {
                            gate == [0, inner] && bend[0] < gate[0]
                        })
            }),
            "{name} gate enters at the source end"
        );
    }
    assert!(
        lines
            .iter()
            .any(|line| matches!(**line, [[channel, 0], [join, 0], end]
        if channel > 0 && channel < join && join < x && end == [join, inner])),
        "{name} substrate must meet source"
    );
    if matches!(name, "Q_NMOS_GSSD" | "IPT60R055CM8") {
        assert!(lines.iter().any(|line| matches!(**line, [lead, _, end]
            if lead == start("DS") && end[0] == x && end[1].abs() > inner.abs() && end[1].abs() < y.abs())),
            "{name} sense lead meets source pin");
    }
}

fn check_relay_driver(component: &Component) {
    let labels: Vec<_> = component
        .artwork
        .graphics
        .iter()
        .filter_map(|g| match &g.geometry {
            Geometry::Text { label } if g.style == IEC_STYLE => Some(label.value.as_str()),
            _ => None,
        })
        .collect();
    assert!(labels.contains(&"10k") && labels.contains(&"100k"));
    let lines = iec_lines(component);
    let (tip, direction) = open_arrow(&lines, "DMN61D8LQ");
    assert_eq!(direction, [-1, 0], "DMN61D8LQ substrate arrow");
    check_enhancement_channel(&lines, tip[0], "DMN61D8LQ");
    // Three pairs of opposing avalanche diodes plus the body diode.
    let drain = pin(component, "DMN61D8LQ", "D").position_nm[1].signum();
    let mut groups = std::collections::BTreeMap::new();
    for line in lines {
        if let [a, b, apex, end] = line
            && a == end
            && a[1] == b[1]
        {
            let zone = (apex[0], apex[1].signum());
            let direction = (apex[1] - a[1]).signum();
            groups.entry(zone).or_insert_with(Vec::new).push(direction);
        }
    }
    assert_eq!(groups.len(), 4);
    let (_, body) = groups
        .pop_last()
        .unwrap_or_else(|| panic!("missing body diode"));
    assert_eq!(body, [drain]);
    for pair in groups.values_mut() {
        pair.sort_unstable();
        assert_eq!(pair, &[-1, 1]);
    }
}

const TAB_BOND: &[&[&str]] = &[&["2", "4"]];

/// Collector or drain leads joined to the mounting tab inside the package.
pub(super) fn bonds(name: &str) -> Option<&'static [&'static [&'static str]]> {
    matches!(
        name,
        "Q_NPN_BCEC"
            | "Q_PNP_BCEC"
            | "Q_NPN_ECBC"
            | "Q_PNP_ECBC"
            | "Q_NPN_Darlington_BCEC"
            | "Q_NPN_Darlington_ECBC"
            | "Q_PNP_Darlington_BCEC"
            | "Q_PNP_Darlington_ECBC"
            | "Q_NMOS_GDSD"
            | "Q_PMOS_GDSD"
            | "Q_NMOS_SDGD"
            | "Q_PMOS_SDGD"
            | "BCP53"
            | "BCP56"
            | "PBSS301PZ"
            | "PZT3904"
            | "PZT3906"
    )
    .then_some(TAB_BOND)
}

fn check_bond(component: &Component, name: &str, style: u16) {
    let bonded = bonds(name).is_some();
    // A Kelvin source on pad 2 must never join the drain on pad 4.
    if !bonded && !matches!(name, "Q_NMOS_GSSD" | "IPT60R055CM8") {
        return;
    }
    if bonded && !name.starts_with("Q_") {
        assert_eq!(
            component.field("Footprint"),
            "Package_TO_SOT_SMD:SOT-223",
            "{name}"
        );
        assert_eq!(component.field("ki_fp_filters"), "SOT?223", "{name}");
    }
    if bonded {
        let terminal = if name.contains("MOS") { "D" } else { "C" };
        for number in ["2", "4"] {
            assert!(
                component
                    .pins
                    .iter()
                    .any(|p| p.number == number && p.name == terminal && p.electrical == "passive"),
                "{name} {number}"
            );
        }
    }
    let expected = if bonded { "2,4" } else { "" };
    assert_eq!(component.field("TIARA_Bonds"), expected, "{name}");
    assert_eq!(
        has_tab_link(component, name, style),
        bonded,
        "{name} style {style} tab link"
    );
}

/// Check the drawn segment independently of terminal names and netlist bonds.
fn has_tab_link(component: &Component, name: &str, style: u16) -> bool {
    let pad = |number: &str| {
        component
            .pins
            .iter()
            .find(|p| p.number == number && (p.style == 0 || p.style == style))
            .unwrap_or_else(|| panic!("{name} pad {number}"))
    };
    let [a, b] = [pad("2"), pad("4")].map(|p| {
        let [x, y] = p.position_nm;
        match p.angle {
            0 => [x + p.length_nm, y],
            270 => [x, y - p.length_nm],
            _ => panic!("{name} unexpected lead angle"),
        }
    });
    component.artwork.graphics.iter().any(|graphic| {
        graphic.style == style
            && matches!(&graphic.geometry, Geometry::Polyline { points }
                    if points.windows(2).any(|s| s == [a, b] || s == [b, a]))
    })
}

#[test]
fn bipolar_transistors_keep_pinout_polarity_and_package_ratings() -> Result<(), String> {
    let path = super::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Transistor_BJT.kicad_sym");
    let items = super::files::load(&path, None)?;
    for (names, roles, polarity) in [
        (&["BC546", "BC547", "BC548", "BC549", "BC550"][..], "CBE", 1),
        (
            &["BC556", "BC557", "BC558", "BC559", "BC560"][..],
            "CBE",
            -1,
        ),
        (
            &[
                "BC817", "BC817W", "BC818", "BC818W", "BC846", "BC847", "BC847W", "BC848",
                "BC848W", "BC849", "BC849W", "BC850", "BC850W",
            ][..],
            "BEC",
            1,
        ),
        (
            &[
                "BC807", "BC807W", "BC808", "BC808W", "BC856", "BC856W", "BC857", "BC857W",
                "BC858", "BC858W", "BC859", "BC859W", "BC860", "BC860W",
            ][..],
            "BEC",
            -1,
        ),
        (
            &[
                "BD135", "BD137", "BD139", "BD233", "BD235", "BD237", "BD433", "BD435", "BD437",
                "BD439", "BD441",
            ][..],
            "ECB",
            1,
        ),
        (
            &[
                "BD136", "BD138", "BD140", "BD234", "BD236", "BD238", "BD434", "BD436", "BD438",
                "BD440", "BD442",
            ][..],
            "ECB",
            -1,
        ),
        (
            &["BD909", "BD911", "TIP41", "TIP41A", "TIP41B", "TIP41C"][..],
            "BCE",
            1,
        ),
        (
            &["BD910", "BD912", "TIP42", "TIP42A", "TIP42B", "TIP42C"][..],
            "BCE",
            -1,
        ),
        (&["2N3055"][..], "BEC", 1),
        (&["MJ2955"][..], "BEC", -1),
        (&["TIP3055", "TIP3055G"][..], "BCE", 1),
        (&["TIP2955", "TIP2955G"][..], "BCE", -1),
        (&["BD249", "BD249A", "BD249B", "BD249C"][..], "BCE", 1),
        (&["BD250", "BD250A", "BD250B", "BD250C"][..], "BCE", -1),
        (&["BC337", "BC338"][..], "CBE", 1),
        (
            &["BC413", "BC413B", "BC413C", "BC414", "BC414B", "BC414C"][..],
            "CBE",
            1,
        ),
        (&["BC327", "BC328"][..], "CBE", -1),
        (&["BF457", "BF458", "BF459"][..], "ECB", 1),
    ] {
        for &name in names {
            let component = items
                .iter()
                .find_map(|item| match &item.asset {
                    super::Asset::Symbol(symbol) if item.name == name => Some(symbol),
                    _ => None,
                })
                .ok_or_else(|| format!("{name} is missing"))?;
            check_bipolar_variant(component, name, roles, polarity);
            match name.get(..4) {
                Some("BD13" | "BD14" | "BD23" | "BD43" | "BD44" | "BD90" | "BD91" | "TIP4") => {
                    check_power_metadata(component, name, roles, polarity > 0);
                }
                _ if name.starts_with("BC5") || name.starts_with("BC8") => {
                    check_bc_rating(component, name, roles);
                }
                _ => check_package_and_sheet(component, name),
            }
        }
    }
    Ok(())
}

fn check_power_metadata(component: &Component, name: &str, roles: &str, npn: bool) {
    assert_eq!(component.field("Value"), name, "{name}");
    if name == "BD912" {
        assert_eq!(
            component.field("Description"),
            "15A, Silicon Power PNP Transistors, TO-220",
            "{name}"
        );
    }
    let footprint = if roles == "ECB" {
        "Package_TO_SOT_THT:TO-126-3_Vertical"
    } else {
        "Package_TO_SOT_THT:TO-220-3_Vertical"
    };
    assert_eq!(component.field("Footprint"), footprint, "{name}");
    let family = match (name.get(..4).unwrap_or_default(), npn) {
        ("BD13" | "BD14", true) => "/bd139-d.pdf",
        ("BD13" | "BD14", false) => "/bd140-d.pdf",
        ("BD23", true) => "/BD233,235,237.pdf",
        ("BD23", false) => "/bd238-d.pdf",
        ("BD43" | "BD44", _) => "/BD434_42.pdf",
        ("TIP4", true) => "pdf_id=tip41.PDF",
        ("TIP4", false) => "pdf_id=TIP42.PDF",
        ("BD90" | "BD91", _) => "/bd911.pdf",
        _ => panic!("missing datasheet check for {name}"),
    };
    let sheet = component.field("Datasheet");
    assert!(sheet.starts_with("https://"), "{name}");
    assert!(sheet.ends_with(family), "{name}");
}

fn check_bc_rating(component: &Component, name: &str, roles: &str) {
    // The W suffix changes both the package and, for the high-current
    // families, which continuous-current rating applies.
    let small = name.ends_with('W');
    let family = name.trim_end_matches('W');
    let footprint = match (roles, small) {
        ("CBE", _) => "Package_TO_SOT_THT:TO-92_Inline",
        (_, true) => "Package_TO_SOT_SMD:SOT-323_SC-70",
        _ => "Package_TO_SOT_SMD:SOT-23",
    };
    assert_eq!(component.field("Footprint"), footprint, "{name}");
    let sheet = component.field("Datasheet");
    assert!(sheet.starts_with("https://"), "{name}");
    let current = match name {
        "BC807" | "BC808" | "BC817" | "BC818" => "0.8A",
        "BC807W" | "BC808W" | "BC817W" | "BC818W" => "0.5A",
        _ => "0.1A",
    };
    let voltage = match family {
        "BC808" | "BC818" => 25,
        "BC546" | "BC556" | "BC846" | "BC856" => 65,
        "BC548" | "BC549" | "BC558" | "BC559" | "BC848" | "BC849" | "BC858" | "BC859" => 30,
        _ => 45,
    };
    let expected = format!("{current} Ic, {voltage}V Vce,");
    assert!(
        component.field("Description").starts_with(&expected),
        "{name}"
    );
    let package_sheet = match name {
        "BC807W" | "BC808W" => "bc807w.pdf",
        "BC817W" | "BC818W" => "bc817w.pdf",
        "BC859W" => "bc856w.pdf",
        _ => return,
    };
    assert!(sheet.ends_with(package_sheet), "{name}");
}

fn check_package_and_sheet(component: &Component, name: &str) {
    let (footprint, filters, sheet) = match name {
        "2N3055" | "MJ2955" => ("TO-3", "TO?3*", "/2n3055-d.pdf"),
        "TIP2955" | "TIP3055" => ("TO-218-3_Vertical", "TO?218*", "/tip3055-d.pdf"),
        "TIP2955G" | "TIP3055G" => ("TO-247-3_Vertical", "TO?247*", "/tip3055-d.pdf"),
        "BC327" | "BC328" => ("TO-92_Inline", "TO?92*", "/bc327.pdf"),
        "BC337" | "BC338" => ("TO-92_Inline", "TO?92*", "/bc337.pdf"),
        "BC413" | "BC413B" | "BC413C" | "BC414" | "BC414B" | "BC414C" => {
            ("TO-92_Inline", "TO?92*", "/BC413C.pdf")
        }
        "BF457" | "BF458" | "BF459" => ("TO-126-3_Vertical", "TO?126*", "/BF457_SERIES.PDF"),
        _ => {
            // VCER with a 100 ohm base-emitter resistor is higher than VCEO.
            let (suffix, sheet) = match name.split_at_checked(5) {
                Some(("BD249", s)) => (s, "/bd249-bd249a-bd249b-bd249c.pdf"),
                Some(("BD250", s)) => (s, "/bd250-bd250a-bd250b-bd250c.pdf"),
                _ => panic!("unexpected transistor {name}"),
            };
            let voltage = match suffix {
                "" => 45,
                "A" => 60,
                "B" => 80,
                "C" => 100,
                _ => panic!("unknown voltage suffix on {name}"),
            };
            let expected = format!("25A Ic, {voltage}V Vceo,");
            assert!(
                component.field("Description").starts_with(&expected),
                "{name}"
            );
            ("", "TO?218* TO?247*", sheet)
        }
    };
    let expected = if footprint.is_empty() {
        String::new()
    } else {
        format!("Package_TO_SOT_THT:{footprint}")
    };
    assert_eq!(component.field("Value"), name, "{name}");
    assert_eq!(component.field("Footprint"), expected, "{name}");
    assert_eq!(component.field("ki_fp_filters"), filters, "{name}");
    let url = component.field("Datasheet");
    assert!(
        url.starts_with("https://") && url.ends_with(sheet),
        "{name}"
    );
}

fn check_bipolar_variant(component: &Component, name: &str, roles: &str, polarity: i32) {
    assert_eq!(component.body_styles, ["Standard", "IEC 60617"], "{name}");
    for style in [1, IEC_STYLE] {
        let drawn = component.artwork.graphics.iter().any(|g| g.style == style);
        assert!(drawn, "{name} style {style} has no artwork");
    }
    check_pads(component, name, roles);
    check_bipolar(component, name, polarity);
}

// Pad order, NPN (+1) or PNP (-1), land pattern and matching part numbers.
// The 2SC1941 has a 1.7 mm pitch, incompatible with the TO-92 footprints.
const BIPOLAR_PACKAGES: &[(&str, i32, &str, &str)] = &[
    ("EBC", 1, "Package_TO_SOT_THT:TO-18-3", "BC107 BC108 BC109"),
    ("EBC", 1, "Package_TO_SOT_THT:TO-39-3", "BC140 BC141 2N2219"),
    ("EBC", -1, "Package_TO_SOT_THT:TO-39-3", "BC160 BC161"),
    (
        "EBC",
        1,
        "Package_TO_SOT_THT:TO-92_Inline",
        "2N3904 MPSA42 PN2222A S8050",
    ),
    (
        "EBC",
        -1,
        "Package_TO_SOT_THT:TO-92_Inline",
        "2N3905 2N3906 MPSA92 S8550",
    ),
    ("CBE", 1, "Package_TO_SOT_THT:TO-92_Inline", "BC237"),
    ("CBE", -1, "Package_TO_SOT_THT:TO-92_Inline", "BC212 BC307"),
    ("ECB", 1, "Package_TO_SOT_THT:TO-92_Inline", "2SC1815"),
    ("ECB", -1, "Package_TO_SOT_THT:TO-92_Inline", "2SA1015"),
    ("ECB", -1, "Package_TO_SOT_THT:TO-92_Inline_Wide", "BC636"),
    ("ECB", 1, "Package_TO_SOT_THT:TO-126-3_Vertical", "2SD600"),
    ("ECB", -1, "Package_TO_SOT_THT:TO-126-3_Vertical", "2SB631"),
    ("BCE", 1, "Package_TO_SOT_THT:TO-126-3_Vertical", "MJE13003"),
    (
        "BCE",
        1,
        "Package_TO_SOT_THT:TO-220-3_Vertical",
        "MJE13005G MJE13007G MJE13009G BUT11 BUT11A",
    ),
    ("BEC", 1, "Package_TO_SOT_THT:TO-220-3_Vertical", "2SC1945"),
    ("BCE", 1, "Package_TO_SOT_THT:TO-3PB-3_Vertical", "2SD1047"),
    ("BCE", -1, "Package_TO_SOT_THT:TO-3PB-3_Vertical", "2SB817"),
    (
        "BEC",
        1,
        "Package_TO_SOT_SMD:SOT-23",
        "SS8050 MMBT2222A PMBT2222A MMBT3904 MMBT5550L MMBT5551L MMBTA06 MMBTA42 MMBTA44",
    ),
    (
        "BEC",
        -1,
        "Package_TO_SOT_SMD:SOT-23",
        "SS8550 MMBT3906 MMBTA56 MMBTA92 MMBTA94 BFT92",
    ),
    ("BEC", 1, "Package_TO_SOT_SMD:SOT-323_SC-70", "2SC4213"),
    ("BEC", 1, "Package_DFN_QFN:Diodes_DFN1006-3", "BC846BLP4"),
    ("BCE", 1, "Package_TO_SOT_SMD:SOT-89-3", "KTD1624 BCX56"),
    (
        "BCE",
        -1,
        "Package_TO_SOT_SMD:SOT-89-3",
        "BCX51 BCX52 BCX53",
    ),
    (
        "BCE",
        1,
        "Package_TO_SOT_SMD:SOT-223-3_TabPin2",
        "PZT2222A PZTA42",
    ),
    (
        "BCE",
        -1,
        "Package_TO_SOT_SMD:SOT-223-3_TabPin2",
        "BCP51 PZTA92",
    ),
    ("ECB", 1, "", "2SC1941"),
];

#[test]
fn bipolar_variants_keep_their_package_and_searchable_lifecycle() -> Result<(), String> {
    let path = super::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Transistor_BJT.kicad_sym");
    let items = super::files::load(&path, None)?;
    let mut seen = std::collections::BTreeSet::new();
    for &(roles, polarity, footprint, names) in BIPOLAR_PACKAGES {
        for name in names.split_whitespace() {
            assert!(seen.insert(name), "duplicate {name}");
            let item = items
                .iter()
                .find(|item| item.name == name)
                .ok_or_else(|| format!("{name} is missing"))?;
            let super::Asset::Symbol(component) = &item.asset else {
                return Err(format!("{name} is not a symbol"));
            };
            check_bipolar_variant(component, name, roles, polarity);
            assert_eq!(component.field("Footprint"), footprint, "{name}");
            assert!(
                component.field("Datasheet").starts_with("https://"),
                "{name}"
            );
            check_variant_metadata(component, name, &item.search);
        }
    }
    assert_eq!(seen.len(), 60);
    Ok(())
}

fn check_variant_metadata(component: &Component, name: &str, search: &str) {
    let description = component.field("Description");
    let keywords = component.field("ki_keywords");
    let rating = match name {
        "BC107" => "0.1A Ic, 45V Vce,",
        "BC108" => "0.1A Ic, 20V Vce,",
        "BC237" => "100mA Ic, 45V Vce,",
        "BCP51" => "1.5A Ic, 45V Vce,",
        "2SC1945" => "6A Ic, 40V Vce,",
        "KTD1624" => "3A Ic, 50V Vce,",
        "2SC1941" => "50mA Ic, 160V Vce,",
        "BUT11" => "5A Ic, 400V Vce,",
        "BUT11A" => "5A Ic, 450V Vce,",
        _ => "",
    };
    assert!(description.starts_with(rating), "{name} {description}");
    match name {
        "BFT92" => assert!(keywords.contains("PNP") && !keywords.contains("NPN")),
        "PZT2222A" => assert!(keywords.contains("General Purpose")),
        "2N3904" => {
            assert!(component.field("Datasheet").ends_with("/2n3904-d.pdf"));
            assert!(!search.contains("obsolete") && !search.contains("nrnd"));
        }
        "2SC1941" | "BUT11" | "BUT11A" | "BC636" => {
            assert!(keywords.split_whitespace().any(|k| k == "NRND"), "{name}");
            assert!(
                search.contains("nrnd") && search.contains("not recommended for new design"),
                "{name}"
            );
            if name == "2SC1941" {
                assert!(description.contains("Renesas") && description.contains("1.7 mm pitch"));
                assert!(!search.contains("obsolete") && !search.contains("discontinued"));
                assert!(component.field("ki_fp_filters").is_empty());
            } else {
                assert!(description.contains("discontinued by onsemi"), "{name}");
                if name == "BC636" {
                    assert!(description.contains("BC636TA"));
                }
            }
        }
        _ => {}
    }
}
