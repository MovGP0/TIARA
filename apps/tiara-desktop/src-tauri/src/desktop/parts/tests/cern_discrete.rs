mod biased_and_dual;
mod dual_fets;
mod field_effect;
mod igbt;
mod igbt_modules;
mod power_switches;
mod rf_and_power;
mod signal_and_power;

use super::Fixture;
use super::cern::{check, find, library};
use super::wiring::{probe_groups, probe_unit, verify_bonded_styles, verify_wired_styles};
use tiara_circuit::netlist;
use tiara_parts::drawing::Geometry;

#[test]
fn bonded_sources_and_repeated_drains_have_three_logical_terminals() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("power.tsm");
    let items = library("Transistors")?;
    for (model, gate, sources, drain, sites) in [
        (
            "XPQ1R00AQB",
            "1",
            &["2", "3", "4", "5", "6", "7", "8"][..],
            "9",
            1,
        ),
        ("SiRA90DP", "4", &["1", "2", "3"][..], "D", 4),
    ] {
        let item = find(&items, model)?;
        let mut last = None;
        for style in 1..=2 {
            let (probes, body) = probe_groups(item, 1, style, &[], &path, &[sources])?;
            check(&body, gate, "G", "passive")?;
            for pad in sources {
                check(&body, pad, "S", "passive")?;
            }
            let drains: Vec<_> = body.pins.iter().filter(|pin| pin.number == drain).collect();
            assert_eq!(drains.len(), sites);
            assert!(
                drains
                    .iter()
                    .all(|pin| pin.name == "D" && pin.electrical == "passive")
            );
            let doc = tiara_core::macro_file::read(&path)
                .map_err(|why| why.to_string())?
                .circuit;
            assert_eq!(netlist::nets(&doc).len(), 3, "{model}");
            assert!(netlist::loose_pins(&doc).is_empty());
            if let Some(first) = last.replace(probes.clone()) {
                assert_eq!(first, probes);
            }
        }
    }
    Ok(())
}

#[test]
fn sfh350_preserves_the_base_and_receives_light_on_the_right() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let items = library("Transistors")?;
    let body = verify_wired_styles(find(&items, "SFH350")?, 1, &fixture.0.join("receiver.tsm"))?;
    assert_eq!(body.pins.len(), 3);
    for (number, name) in [("1", "B"), ("2", "C"), ("3", "E")] {
        check(&body, number, name, "passive")?;
    }
    let incident = body.artwork.graphics.iter().filter(|graphic| {
        matches!(&graphic.geometry, Geometry::Polyline { points }
            if matches!(points.as_slice(), [a, tip, c, end]
                if a == end && a[0] == c[0] && tip[0] < a[0]
                    && a[1].min(c[1]) < tip[1] && a[1].max(c[1]) > tip[1]))
    });
    assert_eq!(incident.count(), 2);
    Ok(())
}

#[test]
fn u430_separates_both_jfets_and_the_case() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let items = library("Transistors")?;
    let body = verify_wired_styles(find(&items, "U430")?, 1, &fixture.0.join("dual.tsm"))?;
    assert_eq!(body.pins.len(), 7);
    for (index, name) in ["S1", "G1", "D1", "CASE", "D2", "G2", "S2"]
        .into_iter()
        .enumerate()
    {
        check(&body, &(index + 1).to_string(), name, "passive")?;
    }
    Ok(())
}

#[test]
fn complementary_darlingtons_keep_generic_wire_sites_and_mirror_the_stages() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("pair.tsm");
    let items = library("Transistors")?;
    for (model, generic, link, cathode) in [
        ("BDW93C", "NPN B1 C2 E3", -1_270_000, 0),
        ("BDW94C", "PNP B1 C2 E3", 1_270_000, 1_200_000),
    ] {
        let (original, _) = probe_unit(find(&items, generic)?, 1, 1, &[], &path)?;
        for style in 1..=2 {
            let (probes, body) = probe_unit(find(&items, model)?, 1, style, &[], &path)?;
            assert_eq!(probes, original);
            for (pad, role) in [("1", "B"), ("2", "C"), ("3", "E")] {
                check(&body, pad, role, "passive")?;
            }
            // The first emitter drives the second base. The shunt diode's
            // cathode faces the collector for NPN and the emitter for PNP.
            for segment in [
                [[4_240_000, link], [5_050_000, link]],
                [[7_800_000, cathode], [9_100_000, cathode]],
            ] {
                assert!(body.artwork.graphics.iter().any(|g| matches!(&g.geometry,Geometry::Polyline{points} if points.as_slice()==segment)), "{model} {segment:?}");
            }
        }
    }
    Ok(())
}

#[test]
fn generic_bipolar_styles_keep_pads_collector_bonds_and_emitter_direction() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("generic.tsm");
    let items = library("Transistors")?;
    for model in [
        "NPN B1 C2 E3",
        "NPN B1 C2 E3 C4",
        "NPN B1 E2 C3",
        "NPN B1 E2 C3 EP4",
        "NPN C1 B2 E3",
        "NPN C1 E2 B3",
        "NPN E1 B2 C3",
        "NPN E1 C2 B3",
        "NPN E1 C2 B3 C4",
        "PNP B1 C2 E3",
        "PNP B1 C2 E3 C4",
        "PNP B1 E2 C3",
        "PNP B1 E2 C3 EP4",
        "PNP C1 B2 E3",
        "PNP C1 E2 B3",
        "PNP E1 B2 C3",
        "PNP E1 C2 B3",
        "NPN DARLINGTON B1 E2 C3",
        "NPN DARLINGTON C1 B2 E3",
        "NPN DARLINGTON E1 B2 C3",
        "PNP DARLINGTON B1 E2 C3",
    ] {
        let item = find(&items, model)?;
        let super::Asset::Symbol(symbol) = &item.asset else {
            return Err(model.to_owned());
        };
        assert_eq!(symbol.body_styles, ["Standard", "IEC 60617"], "{model}");
        let double = model.contains("DARLINGTON");
        // CERN encodes the package pad after its role, including EP4 and C4.
        let roles = model.split_whitespace().skip(if double { 2 } else { 1 });
        let bonds: &[&[&str]] = if model.ends_with(" C4") {
            &[&["2", "4"]]
        } else {
            &[]
        };
        let mut last = None;
        for style in 1..=2 {
            let (probes, body) = probe_groups(item, 1, style, &[], &path, bonds)?;
            assert_eq!(body.pins.len(), roles.clone().count(), "{model}");
            for pad in roles.clone() {
                let (role, number) = pad.split_at(pad.len() - 1);
                check(&body, number, role, "passive")?;
            }
            if let Some(first) = last.replace(probes.clone()) {
                assert_eq!(first, probes, "{model}");
            }
            let collector = body
                .pins
                .iter()
                .find(|p| p.name == "C")
                .ok_or("missing collector")?;
            let bridge_y = collector.position_nm[1].signum() * 3_810_000;
            let link = body.artwork.graphics.iter().any(|g| {
                matches!(&g.geometry,
                Geometry::Polyline { points } if matches!(points.as_slice(),
                [[6_350_000, a], [7_620_000, b]] | [[7_620_000, a], [6_350_000, b]]
                if a == b && *a == bridge_y))
            });
            assert_eq!(link, !bonds.is_empty(), "{model} collector link");
            if style == 2 {
                check_emitter_arrows(&body, model, double)?;
            }
        }
    }
    Ok(())
}

fn check_emitter_arrows(
    body: &tiara_parts::drawing::Drawing,
    model: &str,
    double: bool,
) -> Result<(), String> {
    let emitter = body
        .pins
        .iter()
        .find(|p| p.name == "E")
        .ok_or("missing emitter")?;
    let side = emitter.position_nm[1].signum();
    let sense = if model.starts_with("NPN") { 1 } else { -1 };
    if double {
        // The first emitter drives the second base. Both collectors reach
        // the same junction above it.
        for segment in [
            [[4_953_000, -1_397_000], [7_747_000, -1_397_000]],
            [[4_953_000, 1_397_000], [8_890_000, 1_397_000]],
            [[8_890_000, 0], [8_890_000, 1_397_000]],
        ] {
            assert!(
                body.artwork.graphics.iter().any(|g| matches!(&g.geometry,
                    Geometry::Polyline { points } if points.windows(2).any(|line| line == segment)
                )),
                "{model} {segment:?}"
            );
        }
    }
    let mut arrows = 0;
    for g in &body.artwork.graphics {
        let Geometry::Polyline { points } = &g.geometry else {
            continue;
        };
        let [a, tip, b] = points.as_slice() else {
            continue;
        };
        // The two wings of the open arrow are symmetric about a 45 degree
        // emitter branch. Exclude the elbows in the Darlington connections.
        if a[0].abs_diff(tip[0]) != b[1].abs_diff(tip[1])
            || a[1].abs_diff(tip[1]) != b[0].abs_diff(tip[0])
        {
            continue;
        }
        assert_eq!(tip[1].signum(), side, "{model} emitter side");
        assert_eq!(
            (2 * tip[0] - a[0] - b[0]).signum(),
            sense,
            "{model} polarity"
        );
        assert_eq!(
            (2 * tip[1] - a[1] - b[1]).signum(),
            side * sense,
            "{model} direction"
        );
        arrows += 1;
    }
    assert_eq!(arrows, if double { 2 } else { 1 }, "{model} emitter count");
    Ok(())
}

const FET_TEMPLATES: [&str; 41] = [
    "N-IGBT 1G 2C 3E",
    "N-IGBT 1G 2C 3E 4C",
    "N-IGBT 1G 2E 3C",
    "N-IGBT 1G 2E 3C 4C",
    "N-IGBT 1G 2E 3C 4EP",
    "N-IGBT-D 1E 2G 3C 4E",
    "N-IGBT-D 1G 2C 3E",
    "N-IGBT-D 1G 2C 3E 4C",
    "N-JFET D1 S2 G3",
    "N-JFET S1 D2 G3",
    "N-JFET S1 G2 D3",
    "N-MOSFET-D 1D 2D 3G 4S",
    "N-MOSFET-D 1D 2G 3S",
    "N-MOSFET-D 1D 2S 3G",
    "N-MOSFET-D 1D 2S 3G 4S",
    "N-MOSFET-D 1G 2D 3S",
    "N-MOSFET-D 1G 2D 3S 4D",
    "N-MOSFET-D 1G 2D 3S 4EP",
    "N-MOSFET-D 1G 2KS 3S 4S 5S 6S 7S 8D",
    "N-MOSFET-D 1G 2S 3D",
    "N-MOSFET-D 1G 2S 3D 4S",
    "N-MOSFET-D 1S 2G 3D",
    "N-MOSFET-D 1S 2G 3D 4S",
    "N-MOSFET-D DM 1G 2D 3S 4D",
    "N-MOSFET-DZ 1D 2G 3S",
    "N-MOSFET-DZ 1G 2D 3S",
    "N-MOSFET-DZ 1G 2D 3S 4D",
    "N-MOSFET-DZ 1G 2S 3D",
    "N-MOSFET-DZ 1S 2G 3D 4S",
    "P-JFET D1 S2 G3",
    "P-MOSFET 1S 2G 3D",
    "P-MOSFET-D 1D 2D 3G 4S",
    "P-MOSFET-D 1D 2D 3G 4S 5D 6D",
    "P-MOSFET-D 1D 2G 3S",
    "P-MOSFET-D 1G 2D 3S",
    "P-MOSFET-D 1G 2D 3S 4D",
    "P-MOSFET-D 1G 2S 3D",
    "P-MOSFET-DZ 1D 2G 3S",
    "P-MOSFET-DZ 1G 2D 3S",
    "P-MOSFET-DZ 1G 2D 3S 4D",
    "P-MOSFET-DZ 1G 2S 3D",
];

#[test]
fn generic_fet_and_igbt_styles_keep_pads_bonds_and_polarity() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("fet.tsm");
    let items = library("Transistors")?;
    for model in FET_TEMPLATES {
        let item = find(&items, model)?;
        let super::Asset::Symbol(symbol) = &item.asset else {
            return Err(model.to_owned());
        };
        assert_eq!(symbol.body_styles, ["Standard", "IEC 60617"], "{model}");
        // JFET names put the role before the pad number, the others after it.
        let pads: Vec<_> = model
            .split_whitespace()
            .filter(|token| token.bytes().any(|byte| byte.is_ascii_digit()))
            .map(|token| {
                let (head, tail) = token.split_at(1);
                if model.contains("JFET") {
                    (tail, head)
                } else {
                    (head, tail)
                }
            })
            .collect();
        // KS and EP are separate roles and stay outside the bonded groups.
        let groups: Vec<Vec<&str>> = ["C", "D", "E", "S"]
            .into_iter()
            .map(|role| {
                pads.iter()
                    .filter(|(_, name)| *name == role)
                    .map(|(number, _)| *number)
                    .collect()
            })
            .filter(|group: &Vec<&str>| group.len() > 1)
            .collect();
        let bonds: Vec<&[&str]> = groups.iter().map(Vec::as_slice).collect();
        let mut last = None;
        for style in 1..=2 {
            let (probes, body) = probe_groups(item, 1, style, &[], &path, &bonds)?;
            assert_eq!(body.pins.len(), pads.len(), "{model}");
            for (number, role) in &pads {
                check(&body, number, role, "passive")?;
            }
            if let Some(first) = last.replace(probes.clone()) {
                assert_eq!(first, probes, "{model}");
            }
            if style == 2 {
                check_body_diode(&body, model)?;
                if model.contains("IGBT") {
                    check_igbt_arrows(&body, model)?;
                } else {
                    check_fet_arrow_and_channel(&body, model)?;
                }
            }
        }
    }
    Ok(())
}

fn check_body_diode(body: &tiara_parts::drawing::Drawing, model: &str) -> Result<(), String> {
    let (cathode, anode) = if model.contains("IGBT") {
        ("C", "E")
    } else if model.starts_with("N-") {
        ("D", "S")
    } else {
        ("S", "D")
    };
    let find_pin = |role: &str| {
        body.pins
            .iter()
            .find(|pin| pin.name == role)
            .ok_or_else(|| format!("{model} missing {role}"))
    };
    let toward_cathode = find_pin(cathode)?.position_nm[1].cmp(&find_pin(anode)?.position_nm[1]);
    let family = model.split_whitespace().next().unwrap_or_default();
    let expected = usize::from(family.ends_with("-D") || family.ends_with("-DZ"));
    let mut diodes = 0;
    for graphic in &body.artwork.graphics {
        let Geometry::Polyline { points } = &graphic.geometry else {
            continue;
        };
        let [first, second, third, end] = points.as_slice() else {
            continue;
        };
        if first != end {
            continue;
        }
        // The tip is the vertex opposite the horizontal base.
        let (base, tip) = if first[1] == second[1] {
            (first, third)
        } else if second[1] == third[1] {
            (second, first)
        } else {
            (third, second)
        };
        assert_eq!(tip[1].cmp(&base[1]), toward_cathode, "{model} diode");
        let bar = body.artwork.graphics.iter().any(|g| {
            matches!(&g.geometry, Geometry::Polyline { points }
                if points.len() == if family.ends_with("-DZ") { 3 } else { 2 } && points.windows(2).any(|line| {
                    line[0][1] == tip[1]
                        && line[1][1] == tip[1]
                        && line[0][0].min(line[1][0]) < tip[0]
                        && line[0][0].max(line[1][0]) > tip[0]
                }))
        });
        assert!(bar, "{model} cathode bar");
        diodes += 1;
    }
    assert_eq!(diodes, expected, "{model} diode count");
    Ok(())
}

fn check_fet_arrow_and_channel(
    body: &tiara_parts::drawing::Drawing,
    model: &str,
) -> Result<(), String> {
    let mut arrows = Vec::new();
    for graphic in &body.artwork.graphics {
        let Geometry::Polyline { points } = &graphic.geometry else {
            continue;
        };
        let [upper, tip, lower] = points.as_slice() else {
            continue;
        };
        // Both wings of a horizontal open arrow end at the same x.
        if upper[0] == lower[0] && tip[0] != upper[0] && 2 * tip[1] == upper[1] + lower[1] {
            arrows.push((upper[0], tip[0]));
        }
    }
    let [(wing, tip)] = arrows.as_slice() else {
        return Err(format!("{model} has {} open arrows", arrows.len()));
    };
    // A JFET arrow is on the gate, a MOSFET arrow on the substrate.
    let right = model.starts_with("N-JFET") || model.starts_with("P-MOSFET");
    assert_eq!(tip > wing, right, "{model} arrow direction");
    if model.contains("MOSFET") {
        // The channel lies between the gate and the substrate arrow.
        let left = wing.min(tip);
        let segments = body
            .artwork
            .graphics
            .iter()
            .filter(|g| {
                matches!(&g.geometry, Geometry::Polyline { points }
                    if matches!(points.as_slice(), [from, to]
                        if from[0] == to[0] && from[0] < *left))
            })
            .count();
        let expected = if model.contains(" DM ") { 1 } else { 3 };
        assert_eq!(segments, expected, "{model} channel segments");
    }
    Ok(())
}

// Both arrows point from the collector side toward the emitter side.
// Measure along that axis so the check works with either Y convention.
fn check_igbt_arrows(body: &tiara_parts::drawing::Drawing, model: &str) -> Result<(), String> {
    let terminal_y = |role: &str| {
        body.pins
            .iter()
            .find(|pin| pin.name == role)
            .map(|pin| pin.position_nm[1])
            .ok_or_else(|| format!("{model} missing {role}"))
    };
    let toward_emitter = (terminal_y("E")? - terminal_y("C")?).signum();
    let mut arrows = Vec::new();
    for graphic in &body.artwork.graphics {
        let Geometry::Polyline { points } = &graphic.geometry else {
            continue;
        };
        let [a, tip, b] = points.as_slice() else {
            continue;
        };
        if a[0] != tip[0] && tip[0] != b[0] && a[1] != tip[1] && tip[1] != b[1] {
            assert_eq!(
                (2 * tip[1] - a[1] - b[1]).signum(),
                toward_emitter,
                "{model} arrow direction"
            );
            arrows.push((tip[1] * toward_emitter, 2 * tip[0] - a[0] - b[0]));
        }
    }
    arrows.sort_unstable();
    assert!(
        matches!(arrows.as_slice(), [(y1, dx1), (y2, dx2)] if y1 < y2 && *dx1 < 0 && *dx2 > 0),
        "{model} IGBT arrows"
    );
    Ok(())
}

#[test]
fn power_fets_keep_bonded_pads_kelvin_source_and_depletion_channel() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("power_fet.tsm");
    let items = library("Transistors")?;
    // Pin sites are in steps of 1.27 mm with the drain side positive. The
    // family label selects the expected diode, arrow and channel.
    for (model, family, bonds, pins) in [
        (
            "AONR21307",
            "P-MOSFET-D",
            &[&["1", "2", "3"][..], &["5", "6", "7", "8"][..]][..],
            &[
                ("1", "S", 4, -14),
                ("2", "S", 6, -14),
                ("3", "S", 8, -14),
                ("4", "G", -4, -6),
                ("5", "D", 8, 4),
                ("6", "D", 6, 4),
                ("7", "D", 4, 4),
                ("8", "D", 2, 4),
            ][..],
        ),
        // The Kelvin source stays off the power source and thermal land.
        (
            "IGLD60R070D1",
            "N-GAN",
            &[&["1", "2", "3", "4"][..], &["5", "6", "9"][..]][..],
            &[
                ("1", "D", 2, 4),
                ("2", "D", 4, 4),
                ("3", "D", 6, 4),
                ("4", "D", 8, 4),
                ("5", "S", 4, -14),
                ("6", "S", 6, -14),
                ("7", "SK", -4, -8),
                ("8", "G", -4, -6),
                ("9", "S", 8, -14),
            ][..],
        ),
        // CERN numbers the large drain tab 3, unlike the manufacturer.
        (
            "IXTY1R6N100D2",
            "N-MOSFET-D DM 1G 2S 3D",
            &[][..],
            &[("1", "G", 0, 0), ("2", "S", 5, -3), ("3", "D", 5, 5)][..],
        ),
    ] {
        let body = verify_bonded_styles(find(&items, model)?, 1, &path, bonds)?;
        assert_eq!(body.pins.len(), pins.len(), "{model}");
        let drain = body.pins.iter().find(|pin| pin.name == "D");
        let up = drain.ok_or("missing drain")?.position_nm[1].signum();
        for &(pad, role, x, y) in pins {
            check(&body, pad, role, "passive")?;
            let pin = body.pins.iter().find(|pin| pin.number == pad);
            let at = pin.ok_or("missing pad")?.position_nm;
            assert_eq!(at, [x * 1_270_000, up * y * 1_270_000], "{model} pad {pad}");
        }
        check_body_diode(&body, family)?;
        if family.contains(" DM ") {
            check_fet_arrow_and_channel(&body, family)?;
        } else {
            // Exclude the vertical stubs that join the package pins to the buses.
            let (axis, height, tip) = if model == "AONR21307" {
                (5_080_000, 6_350_000, 6_225_000)
            } else {
                (5_588_000, 7_620_000, 5_588_000)
            };
            assert!(
                body.artwork.graphics.iter().any(|g| {
                    matches!(&g.geometry, Geometry::Polyline { points }
                    if matches!(points.as_slice(), [a, b, c]
                        if a[0] == c[0] && a[0] < b[0] && b[0] == tip
                            && b[1].abs() == height && a[1] + c[1] == 2 * b[1]))
                }),
                "{model} arrow"
            );
            let segments = body
                .artwork
                .graphics
                .iter()
                .filter(|g| {
                    matches!(&g.geometry, Geometry::Polyline { points }
                    if matches!(points.as_slice(), [a, b]
                        if a[0] == axis && b[0] == axis
                            && (a[1].abs() - height).abs() < 2_000_000
                            && (b[1].abs() - height).abs() < 2_000_000))
                })
                .count();
            assert_eq!(segments, 3, "{model} enhancement channel");
        }
    }
    Ok(())
}

// Drains are listed in site order from left to right. Repeated "D" sites share
// one logical pad, so only separately numbered drains form a bonded group.
fn verify_power_fet(
    item: &super::Item,
    path: &std::path::Path,
    n_channel: bool,
    sources: &[&str],
    drains: &[&str],
) -> Result<(), String> {
    let model = item.name.as_str();
    let bonds: Vec<&[&str]> = [sources, drains]
        .into_iter()
        .filter(|pads| pads.len() > 1 && pads[0] != pads[1])
        .collect();
    let body = verify_bonded_styles(item, 1, path, &bonds)?;
    if model == "SIRC16DP" {
        let (_, standard) = probe_groups(item, 1, 1, &[], path, &bonds)?;
        check_auxiliary_diodes(&standard, model)?;
    }
    check_power_pins(model, &body, sources, drains)?;
    check_power_artwork(&body, model, n_channel)
}

fn check_power_pins(
    model: &str,
    body: &tiara_parts::drawing::Drawing,
    sources: &[&str],
    drains: &[&str],
) -> Result<(), String> {
    let drain = body.pins.iter().find(|pin| pin.name == "D");
    let up = drain.ok_or("missing drain")?.position_nm[1].signum();
    let (gate, gate_y, drain_y, source_y) = if sources.len() == 3 {
        ("4", -7_620_000, 5_080_000, -17_780_000)
    } else if model == "RRL035P03" {
        ("3", -6_350_000, 3_810_000, -15_240_000)
    } else {
        ("3", -6_350_000, 3_810_000, -11_430_000)
    };
    let mut expected = vec![(gate, "G", -5_080_000, gate_y)];
    let sites = [2_540_000, 5_080_000, 7_620_000, 10_160_000];
    expected.extend(
        drains
            .iter()
            .zip(sites)
            .map(|(pad, x)| (*pad, "D", x, drain_y)),
    );
    // The last source pad is always in line with the transistor.
    let sites = [7_620_000, 5_080_000, 2_540_000];
    expected.extend(
        sources
            .iter()
            .rev()
            .zip(sites)
            .map(|(pad, x)| (*pad, "S", x, source_y)),
    );
    expected.sort_unstable();
    let mut actual = Vec::new();
    for pin in &body.pins {
        assert_eq!(pin.electrical, "passive", "{model}");
        let [x, y] = pin.position_nm;
        actual.push((pin.number.as_str(), pin.name.as_str(), x, up * y));
    }
    actual.sort_unstable();
    assert_eq!(actual, expected, "{model}");
    Ok(())
}

fn check_power_artwork(
    body: &tiara_parts::drawing::Drawing,
    model: &str,
    n_channel: bool,
) -> Result<(), String> {
    let drain = body.pins.iter().find(|pin| pin.name == "D");
    let up = drain.ok_or("missing drain")?.position_nm[1].signum();
    let lines: Vec<Vec<_>> = body
        .artwork
        .graphics
        .iter()
        .filter_map(|graphic| {
            let Geometry::Polyline { points } = &graphic.geometry else {
                return None;
            };
            Some(points.iter().map(|p| [p[0], up * p[1]]).collect())
        })
        .collect();
    // The six-pin drawing sits 1.27 mm higher than the eight-pin drawing.
    let (mid, bus) = if body.pins.len() == 8 {
        (-6_350_000, -2_540_000)
    } else {
        (-5_080_000, -1_270_000)
    };
    // The substrate arrow points to the channel for N and away for P. The body
    // diode's cathode faces the drain for N and the source for P.
    let (wing, tip, rise) = if n_channel {
        (6_225_000, 5_525_000, 440_000)
    } else {
        (5_525_000, 6_225_000, -440_000)
    };
    let (base, cathode) = (mid - rise, mid + rise);
    let expected = [
        vec![
            [2_540_000, 0],
            [2_540_000, bus],
            [10_160_000, bus],
            [10_160_000, 0],
        ],
        vec![[5_080_000, mid + 1_905_000], [5_080_000, mid + 730_000]],
        vec![[5_080_000, mid + 400_000], [5_080_000, mid - 400_000]],
        vec![[5_080_000, mid - 730_000], [5_080_000, mid - 1_905_000]],
        vec![[wing, mid + 495_000], [tip, mid], [wing, mid - 495_000]],
        vec![
            [7_112_000, base],
            [8_128_000, base],
            [7_620_000, cathode],
            [7_112_000, base],
        ],
        vec![[7_112_000, cathode], [8_128_000, cathode]],
    ];
    for line in &expected {
        assert!(lines.contains(line), "{model} missing {line:?}");
    }
    // Count closed triangles so that no other model gains an extra diode.
    let diodes = lines
        .iter()
        .filter(|line| line.len() == 4 && line.first() == line.last())
        .count();
    let count = match model {
        "SIRC16DP" => 2,
        "RRL035P03" => 3,
        _ => 1,
    };
    assert_eq!(diodes, count, "{model} diode count");
    check_auxiliary_diodes(body, model)
}

fn check_auxiliary_diodes(body: &tiara_parts::drawing::Drawing, model: &str) -> Result<(), String> {
    let drain = body.pins.iter().find(|pin| pin.name == "D");
    let up = drain.ok_or("missing drain")?.position_nm[1].signum();
    let special = match model {
        // Schottky diode from source to drain, with its cathode at the drain.
        "SIRC16DP" => vec![
            vec![
                [7_620_000, -10_160_000],
                [10_160_000, -10_160_000],
                [10_160_000, -2_540_000],
            ],
            vec![
                [9_652_000, -6_790_000],
                [10_668_000, -6_790_000],
                [10_160_000, -5_910_000],
                [9_652_000, -6_790_000],
            ],
            vec![
                [9_710_000, -5_630_000],
                [9_510_000, -5_630_000],
                [9_510_000, -5_910_000],
                [10_810_000, -5_910_000],
                [10_810_000, -6_190_000],
                [10_610_000, -6_190_000],
            ],
        ],
        // Back-to-back ESD diodes from gate to source with a shared cathode bar.
        "RRL035P03" => vec![
            vec![
                [2_540_000, -6_350_000],
                [2_540_000, -10_160_000],
                [7_620_000, -10_160_000],
            ],
            vec![
                [2_032_000, -7_375_000],
                [3_048_000, -7_375_000],
                [2_540_000, -8_255_000],
                [2_032_000, -7_375_000],
            ],
            vec![
                [2_032_000, -9_135_000],
                [3_048_000, -9_135_000],
                [2_540_000, -8_255_000],
                [2_032_000, -9_135_000],
            ],
            vec![
                [2_032_000, -8_005_000],
                [2_032_000, -8_255_000],
                [3_048_000, -8_255_000],
                [3_048_000, -8_505_000],
            ],
        ],
        _ => Vec::new(),
    };
    for line in &special {
        assert!(
            body.artwork.graphics.iter().any(|g| {
                matches!(&g.geometry, Geometry::Polyline { points }
                if points.iter().map(|p| [p[0], up * p[1]]).eq(line.iter().copied()))
            }),
            "{model} missing {line:?}"
        );
    }
    Ok(())
}

#[test]
fn eight_site_power_fets_keep_drains_polarity_and_schottky() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("power_eight.tsm");
    let items = library("Transistors")?;
    let repeated = ["D"; 4];
    let separate = ["5", "6", "7", "8"];
    for (model, n_channel, drains) in [
        ("BSC014N03", true, &repeated),
        ("BSC032NE2LS", true, &repeated),
        ("BSC123N08", true, &repeated),
        ("BSZ105N04NS G", true, &repeated),
        ("SI7898DP", true, &repeated),
        ("SIRC16DP", true, &repeated),
        ("SQS481ENW", false, &repeated),
        ("Si7120ADN", true, &repeated),
        ("FDS9400A", false, &separate),
        ("FDS9435A", false, &separate),
        ("SI4110DY", true, &separate),
        ("SI4425DDY", false, &separate),
        ("Si4062DY", true, &separate),
        ("Si4470EY", true, &separate),
    ] {
        let item = find(&items, model)?;
        verify_power_fet(item, &path, n_channel, &["1", "2", "3"], drains)?;
    }
    Ok(())
}

#[test]
fn six_pin_power_fets_keep_bonded_drains_polarity_and_esd() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("power_six.tsm");
    let items = library("Transistors")?;
    for (model, n_channel) in [
        ("FDC606P", false),
        ("RRL035P03", false),
        ("SI3443", false),
        ("Si3457BDV", false),
        ("Si3460BDV", true),
        ("Si3473DV", false),
    ] {
        let item = find(&items, model)?;
        verify_power_fet(item, &path, n_channel, &["4"], &["1", "2", "5", "6"])?;
    }
    Ok(())
}

fn verify_power_pad_groups(
    model: &str,
    gate: &str,
    sources: &[&str],
    drains: &[&str],
) -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("fet.tsm");
    let items = library("Transistors")?;
    let body = verify_bonded_styles(find(&items, model)?, 1, &path, &[sources, drains])?;
    assert_eq!(body.pins.len(), 1 + sources.len() + drains.len(), "{model}");
    check(&body, gate, "G", "passive")?;
    for pad in sources {
        check(&body, pad, "S", "passive")?;
    }
    for pad in drains {
        let exposed = model.starts_with("CSD") && *pad == "9";
        check(&body, pad, if exposed { "EP" } else { "D" }, "passive")?;
    }
    let doc = tiara_core::macro_file::read(&path)
        .map_err(|why| why.to_string())?
        .circuit;
    assert_eq!(netlist::nets(&doc).len(), 3, "{model}");
    assert!(netlist::loose_pins(&doc).is_empty(), "{model}");
    Ok(())
}

#[test]
fn ti_exposed_pad_keeps_its_name_and_bonds_to_the_drain() -> Result<(), String> {
    for model in ["CSD17308Q3", "CSD17577Q3A"] {
        verify_power_pad_groups(model, "4", &["1", "2", "3"], &["5", "6", "7", "8", "9"])?;
    }
    Ok(())
}

// Pads are listed in the text order used by the net comparison.
#[test]
fn epc2053_groups_every_stacked_source_and_drain_pad() -> Result<(), String> {
    verify_power_pad_groups(
        "EPC2053",
        "1",
        &[
            "10", "11", "12", "17", "18", "19", "2", "20", "25", "26", "27", "28", "3", "4", "9",
        ],
        &[
            "13", "14", "15", "16", "21", "22", "23", "24", "5", "6", "7", "8",
        ],
    )
}

#[test]
fn epc2218_and_fdbl0240n100_separate_the_gate_from_the_sources() -> Result<(), String> {
    verify_power_pad_groups("EPC2218", "1", &["2", "4", "6", "8"], &["3", "5", "7"])?;
    verify_power_pad_groups(
        "FDBL0240N100",
        "1",
        &["2", "3", "4", "5", "6", "7", "8"],
        &["9"],
    )
}

type QuadSection = (&'static str, &'static str, [&'static str; 2]);

// Base, emitter and the bonded collector pair of sections 1 to 4.
const QUAD_SECTIONS: &[QuadSection] = &[
    ("15", "16", ["1", "2"]),
    ("13", "14", ["3", "4"]),
    ("11", "12", ["5", "6"]),
    ("9", "10", ["7", "8"]),
];

#[test]
fn quad_transistors_bond_each_collector_pair_in_both_layouts() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("quad.tsm");
    let items = library("Transistors")?;
    for (model, split) in [
        ("MMPQ2907A", false),
        ("MMPQ2907A_a", true),
        ("MMPQ3904", false),
        ("MMPQ3904_a", true),
        ("MMPQ3906", false),
        ("MMPQ3906_a", true),
    ] {
        let item = find(&items, model)?;
        let units: Vec<(_, &[QuadSection])> = if split {
            (1..).zip(QUAD_SECTIONS.chunks(1)).collect()
        } else {
            vec![(1, QUAD_SECTIONS)]
        };
        for (unit, sections) in units {
            let bonds: Vec<_> = sections.iter().map(|(_, _, pair)| &pair[..]).collect();
            let body = verify_bonded_styles(item, unit, &path, &bonds)?;
            let doc = tiara_core::macro_file::read(&path)
                .map_err(|why| why.to_string())?
                .circuit;
            assert_eq!(netlist::nets(&doc).len(), 3 * sections.len(), "{model}");
            assert!(netlist::loose_pins(&doc).is_empty(), "{model}");
            assert_eq!(body.pins.len(), 4 * sections.len(), "{model}");
            for (base, emitter, collectors) in sections {
                check(&body, base, "B", "passive")?;
                check(&body, emitter, "E", "passive")?;
                for pad in collectors {
                    check(&body, pad, "C", "passive")?;
                }
            }
            // In both layouts the emitter runs down and to the right.
            let mut arrows = 0;
            for g in &body.artwork.graphics {
                if let Geometry::Polyline { points } = &g.geometry
                    && let [a, tip, b] = points.as_slice()
                    && a[0] != tip[0]
                    && a[1] != tip[1]
                {
                    let npn = model.starts_with("MMPQ3904");
                    for wing in [a, b] {
                        assert_eq!(tip[0] > wing[0], npn, "{model} arrow x");
                        assert_eq!(tip[1] < wing[1], npn, "{model} arrow y");
                    }
                    arrows += 1;
                }
            }
            assert_eq!(arrows, sections.len(), "{model}");
        }
    }
    Ok(())
}

#[test]
fn dual_so8_drains_remain_paired_with_their_own_gate_and_source() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("dual-so8.tsm");
    let items = library("Transistors")?;
    for model in [
        "IRF8910",
        "IRF9910",
        "CSD88537ND",
        "FDS89141",
        "FDS9926A",
        "FDS9945",
    ] {
        let item = find(&items, model)?;
        for unit in [1, 2] {
            let (gate, source, drains) = if (unit == 1) == (model == "CSD88537ND") {
                ("2", "1", ["7", "8"])
            } else {
                ("4", "3", ["5", "6"])
            };
            let body = verify_bonded_styles(item, unit, &path, &[&drains])?;
            assert_eq!(body.pins.len(), 4, "{model} unit {unit}");
            check(&body, gate, "G", "passive")?;
            check(&body, source, "S", "passive")?;
            for pad in drains {
                check(&body, pad, "D", "passive")?;
            }
            let mut cathode = vec![[5_842_000, 1_710_000], [6_858_000, 1_710_000]];
            if !matches!(model, "FDS9926A" | "FDS9945") {
                cathode.push([6_858_000, 1_456_000]);
            }
            assert!(
                body.artwork.graphics.iter().any(|g| {
                    matches!(&g.geometry, Geometry::Polyline { points } if *points == cathode)
                }),
                "{model} unit {unit} cathode"
            );
        }
    }
    Ok(())
}

#[test]
fn directfet_l8_keeps_the_cern_letter_pads_and_avalanche_diode() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let items = library("Transistors")?;
    let item = find(&items, "IRF7749L1TRPBF")?;
    let super::Asset::Symbol(symbol) = &item.asset else {
        panic!("IRF7749L1")
    };
    // The KiCad L8 footprint instead expects numeric D/G/S pads.
    assert!(symbol.field("Footprint").is_empty());
    let desc = symbol.field("Description");
    assert!(
        desc.contains("345A Id (silicon limit, Tc=25°C)")
            && desc.contains("36A Id (silicon limit, Ta=25°C)")
            && desc.contains("1.5mOhm Rds(on) max at Vgs=10V and Id=120A")
    );
    let body = verify_wired_styles(item, 1, &fixture.0.join("directfet.tsm"))?;
    assert_eq!(body.pins.len(), 3);
    for role in ["G", "D", "S"] {
        check(&body, role, role, "passive")?;
    }
    check_body_diode(&body, "N-MOSFET-DZ")?;
    check_fet_arrow_and_channel(&body, "N-MOSFET-DZ")
}

// Returns the standard and IEC drawings after the metadata and wiring checks.
fn gan_bodies(
    model: &str,
    description: &str,
    pads: usize,
    bonds: &[&[&str]],
) -> Result<[tiara_parts::drawing::Drawing; 2], String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("gan.tsm");
    let items = library("Transistors")?;
    let item = find(&items, model)?;
    let super::Asset::Symbol(symbol) = &item.asset else {
        return Err(model.to_owned());
    };
    let footprint = format!("ICs And Semiconductors SMD:GAN_{model}");
    let order_code = match model {
        "GS61008T" => model.to_owned(),
        _ => format!("{}TRXUMA1", model.replace('-', "")),
    };
    assert_eq!(symbol.field("Footprint"), footprint, "{model}");
    assert_eq!(symbol.field("Description"), description, "{model}");
    assert_eq!(symbol.field("Value"), model);
    assert_eq!(symbol.field("ki_fp_filters"), format!("GAN_{model}"));
    assert!(
        symbol
            .field("ki_keywords")
            .split_whitespace()
            .any(|key| key == order_code)
    );
    assert!(symbol.field("Datasheet").ends_with(&format!(
        "infineon-{}-datasheet-en.pdf",
        model.to_ascii_lowercase()
    )));
    // The package and order code belong to this model alone.
    for other in items.iter().filter(|other| other.name != model) {
        if let super::Asset::Symbol(symbol) = &other.asset {
            assert_ne!(symbol.field("Footprint"), footprint, "{}", other.name);
            let leaked = ["Description", "ki_keywords"]
                .iter()
                .any(|key| symbol.field(key).contains(&order_code));
            assert!(!leaked, "{} has {order_code}", other.name);
        }
    }
    // Probe each pad independently. Only the documented internal bonds join nets.
    let iec = verify_bonded_styles(item, 1, &path, bonds)?;
    let doc = tiara_core::macro_file::read(&path)
        .map_err(|why| why.to_string())?
        .circuit;
    let joined: usize = bonds.iter().map(|group| group.len() - 1).sum();
    assert_eq!(netlist::nets(&doc).len(), pads - joined, "{model}");
    assert!(netlist::loose_pins(&doc).is_empty(), "{model}");
    let (_, standard) = probe_groups(item, 1, 1, &[], &path, bonds)?;
    for body in [&standard, &iec] {
        assert_eq!(body.pins.len(), pads, "{model}");
    }
    Ok([standard, iec])
}

// The exact polyline set also rules out a body diode.
fn check_gan_artwork(
    bodies: &[tiara_parts::drawing::Drawing; 2],
    shared: &[Geometry],
    arrows: &[Geometry; 2],
) {
    use tiara_parts::drawing::Fill;
    for (body, arrow) in bodies.iter().zip(arrows) {
        let graphics = &body.artwork.graphics;
        // The pad identifiers are printed as labels with the automatic names hidden.
        assert!(!body.artwork.show_names && !body.artwork.show_numbers);
        assert_eq!(graphics.len(), shared.len() + 1 + body.pins.len());
        for pin in &body.pins {
            let text = format!("{}({})", pin.name, pin.number);
            assert!(
                graphics
                    .iter()
                    .any(|g| matches!(&g.geometry, Geometry::Text { label }
                if label.value == text)),
                "style {} missing {text}",
                body.style
            );
        }
        let standard = body.style == 1;
        for (index, line) in shared.iter().chain([arrow]).enumerate() {
            let Some(graphic) = graphics.iter().find(|g| &g.geometry == line) else {
                panic!("style {} missing polyline {index}", body.style);
            };
            let fill = if standard && line == arrow {
                Fill::Outline
            } else {
                Fill::None
            };
            assert_eq!(graphic.fill, fill, "style {} fill {index}", body.style);
            assert_eq!(
                graphic.stroke.width_nm,
                if standard { 254_000 } else { 203_200 }
            );
        }
    }
}

#[test]
fn gs66504b_has_a_joined_gate_and_no_body_diode() -> Result<(), String> {
    let description = "15A Id at Tc=25°C, 650V Vds, 130mOhm max Rds(on) at VGS=6V, Id=4.5A, \
        Tj=25°C, bottom-side cooled enhancement-mode GaN transistor, GaNPX (3 pads), GS66504BTRXUMA1 discontinued (EOL)";
    let bodies = gan_bodies("GS66504B", description, 3, &[])?;
    for body in &bodies {
        for (pad, role, electrical, at, angle) in [
            ("1", "D", "passive", [6_350_000, 5_080_000], 270),
            ("2", "G", "input", [0, 0], 0),
            ("3", "S", "passive", [6_350_000, -5_080_000], 90),
        ] {
            check(body, pad, role, electrical)?;
            let pin = body.terminal(pad).ok_or("missing pad")?;
            assert_eq!((pin.position_nm, pin.angle), (at, angle), "pad {pad}");
            assert_eq!(pin.shape, "line");
            assert_eq!(
                pin.length_nm,
                if angle == 0 { 2_286_000 } else { 3_048_000 }
            );
        }
    }
    let line = |points| Geometry::Polyline { points };
    let (tip, upper, lower) = ([4_572_000, 0], [3_810_000, 381_000], [3_810_000, -381_000]);
    let shared = [
        // The inside end of the gate pin is at 2.286 mm.
        line(vec![[2_286_000, 0], tip]),
        line(vec![[4_572_000, 2_540_000], [4_572_000, 1_016_000]]),
        line(vec![[4_572_000, 508_000], [4_572_000, -508_000]]),
        line(vec![[4_572_000, -1_016_000], [4_572_000, -2_540_000]]),
        line(vec![[6_350_000, 2_032_000], [4_572_000, 2_032_000]]),
        line(vec![[6_350_000, -2_032_000], [4_572_000, -2_032_000]]),
    ];
    let arrows = [
        line(vec![tip, upper, lower, tip]),
        line(vec![upper, tip, lower]),
    ];
    check_gan_artwork(&bodies, &shared, &arrows);
    Ok(())
}

#[test]
fn gs66508b_keeps_the_kelvin_source_on_its_own_pad() -> Result<(), String> {
    let description = "30A Id at Tc=25°C, 650V Vds, 63mOhm max Rds(on) at VGS=6V, Id=9A, \
        Tj=25°C, bottom-side cooled enhancement-mode GaN transistor, GaNPX (4 pads), GS66508BTRXUMA1 discontinued (EOL)";
    let bodies = gan_bodies("GS66508B", description, 4, &[])?;
    for body in &bodies {
        for (pad, role, electrical, at, angle) in [
            ("1", "D", "passive", [6_350_000, 6_350_000], 270),
            ("2", "S", "passive", [6_350_000, -3_810_000], 90),
            ("3", "G", "input", [0, 0], 0),
            ("4", "SS", "passive", [0, -2_540_000], 0),
        ] {
            check(body, pad, role, electrical)?;
            let pin = body.terminal(pad).ok_or("missing pad")?;
            assert_eq!((pin.position_nm, pin.angle), (at, angle), "pad {pad}");
            assert_eq!(pin.shape, "line");
            assert_eq!(
                pin.length_nm,
                if angle == 0 { 2_540_000 } else { 3_048_000 }
            );
        }
    }
    let line = |points| Geometry::Polyline { points };
    let tip = [4_572_000, 1_270_000];
    let (upper, lower) = ([3_810_000, 1_651_000], [3_810_000, 889_000]);
    let (bend, sense) = ([3_302_000, 0], [5_461_000, -2_540_000]);
    let shared = [
        // The original gate line started 0.127 mm past the pin.
        line(vec![[2_540_000, 0], bend, [3_302_000, 1_270_000], tip]),
        line(vec![[4_572_000, 3_937_000], [4_572_000, 2_667_000]]),
        line(vec![[4_572_000, 1_905_000], [4_572_000, 635_000]]),
        line(vec![[4_572_000, -127_000], [4_572_000, -1_397_000]]),
        line(vec![[4_572_000, 3_302_000], [6_350_000, 3_302_000]]),
        line(vec![[4_572_000, -762_000], [6_350_000, -762_000]]),
        // The sense lead joins the source inside the symbol only.
        line(vec![[2_540_000, -2_540_000], sense, [5_461_000, -762_000]]),
    ];
    let arrows = [
        line(vec![tip, upper, lower, tip]),
        line(vec![upper, tip, lower]),
    ];
    check_gan_artwork(&bodies, &shared, &arrows);
    Ok(())
}

// Coordinates are CERN wire sites in nanometres. Probing a wire alone would
// also succeed if a pin moved away from its lead or swapped places with another.
fn check_gan_site(
    body: &tiara_parts::drawing::Drawing,
    pad: &str,
    role: &str,
    at: [i32; 2],
) -> Result<(), String> {
    let (electrical, angle, length) = match role {
        "G" => ("input", 0, 2_540_000),
        "SS" => ("passive", 0, 2_540_000),
        "D" => ("passive", 270, 3_048_000),
        "S" => ("passive", 90, 3_048_000),
        "EP" => ("passive", 180, 2_692_000),
        "NC" => ("no_connect", 90, 3_048_000),
        _ => return Err(format!("unknown role {role}")),
    };
    check(body, pad, role, electrical)?;
    let pin = body.terminal(pad).ok_or("missing pad")?;
    assert_eq!(pin.shape, "line");
    assert_eq!(
        (pin.position_nm, pin.angle, pin.length_nm),
        (at, angle, length),
        "pad {pad}"
    );
    Ok(())
}

// Roles are listed by CERN pad number, from 1 to 9.
fn check_gs065(
    model: &str,
    order_code: &str,
    description: &str,
    roles: &[&str; 9],
    bonds: &[&[&str]],
) -> Result<(), String> {
    let description = format!("{description}, {order_code} discontinued (EOL)");
    let bodies = gan_bodies(model, &description, roles.len(), bonds)?;
    let bottom = -3_810_000;
    let sites = [
        [
            if roles[0] == "NC" {
                11_430_000
            } else {
                7_620_000
            },
            bottom,
        ],
        [
            if roles[1] == "NC" {
                12_700_000
            } else {
                8_890_000
            },
            bottom,
        ],
        [0, -2_540_000],
        [0, 0],
        [6_350_000, 6_350_000],
        [7_620_000, 6_350_000],
        [8_890_000, 6_350_000],
        [10_160_000, 6_350_000],
        [
            if roles[0] == "NC" {
                7_620_000
            } else {
                10_160_000
            },
            bottom,
        ],
    ];
    for body in &bodies {
        for (pad, (role, at)) in (1..).zip(roles.iter().zip(sites)) {
            check_gan_site(body, &pad.to_string(), role, at)?;
        }
    }
    let line = |points| Geometry::Polyline { points };
    let drain = [4_572_000, 6_350_000, 7_620_000, 8_890_000, 10_160_000].map(|x| [x, 3_302_000]);
    let mut source = vec![[4_572_000, -762_000], [7_620_000, -762_000]];
    if roles[0] == "S" {
        source.extend([[8_890_000, -762_000], [10_160_000, -762_000]]);
    }
    let tip = [4_572_000, 1_270_000];
    let (upper, lower) = ([3_810_000, 1_651_000], [3_810_000, 889_000]);
    let (bend, sense) = ([3_302_000, 0], [5_461_000, -2_540_000]);
    let shared = [
        // The original gate line left a 0.127 mm gap after the pin.
        line(vec![[2_540_000, 0], bend, [3_302_000, 1_270_000], tip]),
        line(vec![[4_572_000, 3_937_000], [4_572_000, 2_667_000]]),
        line(vec![[4_572_000, 1_905_000], [4_572_000, 635_000]]),
        line(vec![[4_572_000, -127_000], [4_572_000, -1_397_000]]),
        line(drain.to_vec()),
        line(source),
        line(vec![[2_540_000, -2_540_000], sense, [5_461_000, -762_000]]),
    ];
    let arrows = [
        line(vec![tip, upper, lower, tip]),
        line(vec![upper, tip, lower]),
    ];
    // The exact graphic count also rules out a body diode.
    check_gan_artwork(&bodies, &shared, &arrows);
    Ok(())
}

#[test]
fn gs065_gan_symbols_bond_only_the_listed_pads() -> Result<(), String> {
    check_gs065(
        "GS-065-004-1-L",
        "GS0650041LTRXUMA1",
        "4A Id at Tc=25°C, 650V Vds, 570mOhm max Rds(on) at VGS=6V, Id=1.2A, Tj=25°C, bottom-side cooled enhancement-mode GaN transistor, 5x6mm, CERN pads 5-8 drain and 9 source correspond to datasheet terminals 5 and 6",
        &["NC", "NC", "SS", "G", "D", "D", "D", "D", "S"],
        &[&["5", "6", "7", "8"]],
    )?;
    check_gs065(
        "GS-065-030-2-L",
        "GS0650302LTRXUMA1",
        "30A Id at Tc=25°C, 650V Vds, 68mOhm max Rds(on) at VGS=6V, Id=5.5A, Tj=25°C, bottom-side cooled enhancement-mode GaN transistor, 8x8mm, join source pads 1, 2 and 9",
        &["S", "S", "SS", "G", "D", "D", "D", "D", "S"],
        &[&["1", "2", "9"], &["5", "6", "7", "8"]],
    )
}

// Covers metadata, wiring and artwork. Every pad has its own net because
// neither symbol declares bonded pads.
fn check_gs61008(
    model: &str,
    detail: &str,
    pads: &[(&str, &str, [i32; 2])],
    own: Vec<Geometry>,
) -> Result<(), String> {
    let description = format!(
        "90A Id at Tc=25°C, 100V Vds, 9.5mOhm max Rds(on) at VGS=6V, Id=27A, \
         Tj=25°C, {detail} discontinued (EOL)"
    );
    let bodies = gan_bodies(model, &description, pads.len(), &[])?;
    for body in &bodies {
        for &(pad, role, at) in pads {
            check_gan_site(body, pad, role, at)?;
        }
    }
    let line = |points| Geometry::Polyline { points };
    let (drain, source) = ([6_350_000, 2_794_000], [6_350_000, -254_000]);
    let common = [
        vec![[4_572_000, 3_302_000], [4_572_000, 2_286_000]],
        vec![[4_572_000, 1_778_000], [4_572_000, 762_000]],
        vec![[4_572_000, 254_000], [4_572_000, -762_000]],
        vec![[6_350_000, 3_302_000], drain, [4_572_000, 2_794_000]],
        vec![[6_350_000, -762_000], source, [4_572_000, -254_000]],
    ];
    let shared: Vec<_> = own.into_iter().chain(common.map(line)).collect();
    let back = if model == "GS61008P" {
        3_810_000
    } else {
        3_937_000
    };
    let (tip, upper, lower) = ([4_572_000, 1_270_000], [back, 1_651_000], [back, 889_000]);
    let arrows = [
        line(vec![tip, upper, lower, tip]),
        line(vec![upper, tip, lower]),
    ];
    check_gan_artwork(&bodies, &shared, &arrows);
    Ok(())
}

#[test]
fn gs61008p_separates_source_sense_and_exposed_substrate() -> Result<(), String> {
    let line = |points| Geometry::Polyline { points };
    let (bend, rise, turn) = (
        [3_302_000, 0],
        [3_302_000, 1_270_000],
        [5_080_000, -2_540_000],
    );
    let own = vec![
        // The original gate line left a 0.127 mm gap at the pin.
        line(vec![[2_540_000, 0], bend, rise, [4_572_000, 1_270_000]]),
        line(vec![[2_540_000, -2_540_000], turn, [5_080_000, -254_000]]),
        line(vec![[7_468_000, 1_270_000], [5_334_000, 1_270_000]]),
        line(vec![[5_334_000, 1_778_000], [5_334_000, 762_000]]),
    ];
    let detail = "bottom-side cooled enhancement-mode GaN transistor, GaNPX, \
        connect EP 5 externally to source 4, GS61008PTRXUMA1";
    let pads = [
        ("1", "D", [6_350_000, 6_350_000]),
        ("2", "G", [0, 0]),
        ("3", "SS", [0, -2_540_000]),
        ("4", "S", [6_350_000, -3_810_000]),
        ("5", "EP", [10_160_000, 1_270_000]),
    ];
    check_gs61008("GS61008P", detail, &pads, own)
}

#[test]
fn gs61008t_keeps_both_gate_pads_distinct() -> Result<(), String> {
    let line = |points| Geometry::Polyline { points };
    let (top, bottom) = ([3_302_000, 2_540_000], [3_302_000, 0]);
    let own = vec![
        line(vec![[2_540_000, 2_540_000], top, bottom, [2_540_000, 0]]),
        line(vec![[3_302_000, 1_270_000], [4_572_000, 1_270_000]]),
    ];
    let detail = "top-side cooled enhancement-mode GaN transistor, GaNPX, \
        drive either gate and leave the other floating or drive both, GS61008T";
    let pads = [
        ("1", "D", [6_350_000, 6_350_000]),
        ("2", "G", [0, 2_540_000]),
        ("3", "S", [6_350_000, -3_810_000]),
        ("4", "G", [0, 0]),
    ];
    check_gs61008("GS61008T", detail, &pads, own)
}

// Linework in micrometres. The Kelvin lead ends on the source line, and the
// gate arrow points toward the channel.
fn coolgan_lines(iec: bool) -> Vec<Vec<[i32; 2]>> {
    let common: &[&[[i32; 2]]] = &[
        &[[0, -7_620], [10_160, -7_620]],
        &[[0, -10_160], [12_700, -10_160]],
        &[
            [2_540, -12_700],
            [2_540, -11_430],
            [15_240, -11_430],
            [15_240, -12_700],
        ],
        &[[5_080, -12_700], [5_080, -11_430]],
        &[[7_620, -12_700], [7_620, -11_430]],
        &[[10_160, -12_700], [10_160, -11_430]],
    ];
    let own: &[&[[i32; 2]]] = if iec {
        &[
            &[[10_160, -5_588], [10_160, -6_604]],
            &[[10_160, -7_112], [10_160, -8_128]],
            &[[10_160, -8_636], [10_160, -9_652]],
            &[[12_700, 0], [12_700, -6_096], [10_160, -6_096]],
            &[[10_160, -9_144], [12_700, -9_144], [12_700, -12_700]],
            &[[8_890, -6_985], [10_160, -7_620], [8_890, -8_255]],
        ]
    } else {
        &[
            &[[10_160, -3_810], [10_160, -5_842]],
            &[[10_160, -6_604], [10_160, -8_636]],
            &[[12_700, 0], [12_700, -4_826], [10_160, -4_826]],
            &[[10_160, -7_620], [12_700, -7_620], [12_700, -12_700]],
            &[
                [10_160, -7_620],
                [8_890, -6_985],
                [8_890, -8_255],
                [10_160, -7_620],
            ],
        ]
    };
    let scale = |line: &&[[i32; 2]]| line.iter().map(|p| p.map(|v| v * 1_000)).collect();
    common.iter().chain(own).map(scale).collect()
}

fn check_coolgan_artwork(body: &tiara_parts::drawing::Drawing) {
    use tiara_parts::drawing::Fill;
    let standard = body.style == 1;
    let expected = coolgan_lines(!standard);
    let graphics = &body.artwork.graphics;
    assert!(body.artwork.show_numbers && !body.artwork.show_names);
    assert_eq!(graphics.len(), expected.len() + 5 + 4);
    for points in expected {
        let filled_arrow = standard && points.first() == points.last();
        let line = Geometry::Polyline { points };
        let Some(graphic) = graphics.iter().find(|g| g.geometry == line) else {
            panic!("style {} missing line {line:?}", body.style)
        };
        assert_eq!(
            graphic.fill,
            if filled_arrow {
                Fill::Outline
            } else {
                Fill::None
            }
        );
        assert_eq!(
            graphic.stroke.width_nm,
            if standard { 254_000 } else { 203_200 }
        );
    }
    for center in [
        [12_700_000, -10_160_000],
        [5_080_000, -11_430_000],
        [7_620_000, -11_430_000],
        [10_160_000, -11_430_000],
        [12_700_000, -11_430_000],
    ] {
        let dot = Geometry::Circle {
            center,
            radius_nm: 254_000,
        };
        assert!(
            graphics
                .iter()
                .any(|g| g.geometry == dot && g.fill == Fill::Outline)
        );
    }
    for text in ["G", "SK", "D", "S"] {
        assert!(
            graphics
                .iter()
                .any(|g| matches!(&g.geometry, Geometry::Text { label } if label.value == text))
        );
    }
}

fn check_coolgan(model: &str, package: &str, ratings: &str) -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("coolgan.tsm");
    let items = library("Transistors")?;
    let item = find(&items, model)?;
    let super::Asset::Symbol(symbol) = &item.asset else {
        return Err(model.to_owned());
    };
    let footprint = format!("ICs And Semiconductors SMD:INFINEON_{package}");
    // The exact text also rules out an unsupported lifecycle claim.
    let description =
        format!("{ratings}, CoolGaN enhancement-mode transistor, Kelvin source, {package}");
    assert_eq!(symbol.field("Value"), model);
    assert_eq!(symbol.field("Footprint"), footprint, "{model}");
    assert_eq!(symbol.field("Description"), description, "{model}");
    assert_eq!(symbol.field("ki_fp_filters"), format!("INFINEON_{package}"));
    assert_eq!(
        symbol.field("ki_keywords"),
        format!("GaN CoolGaN enhancement normally-off Infineon Kelvin TOLL {model}")
    );
    assert!(
        symbol
            .field("Datasheet")
            .to_lowercase()
            .contains(&model.to_lowercase())
    );
    let bonds: &[&[&str]] = &[&["1", "2", "3", "4", "5", "6"]];
    let iec = verify_bonded_styles(item, 1, &path, bonds)?;
    let (_, standard) = probe_groups(item, 1, 1, &[], &path, bonds)?;
    let mut sites = vec![
        (
            "7".to_owned(),
            "SK",
            "passive",
            [-5_080_000, -10_160_000],
            0,
        ),
        ("8".to_owned(), "G", "input", [-5_080_000, -7_620_000], 0),
        ("9".to_owned(), "D", "passive", [12_700_000, 5_080_000], 270),
    ];
    sites.extend((1..=6).map(|n: i32| {
        let at = [n * 2_540_000, -17_780_000];
        (n.to_string(), "S", "passive", at, 90)
    }));
    for body in [&standard, &iec] {
        assert_eq!(body.pins.len(), sites.len(), "{model}");
        for (pad, role, electrical, at, angle) in &sites {
            check(body, pad, role, electrical)?;
            let pin = body.terminal(pad).ok_or("missing pad")?;
            assert_eq!((pin.position_nm, pin.angle), (*at, *angle), "pad {pad}");
            assert_eq!((pin.shape.as_str(), pin.length_nm), ("line", 5_080_000));
        }
        check_coolgan_artwork(body);
    }
    Ok(())
}

#[test]
fn coolgan_toll_symbols_bond_six_sources_and_separate_kelvin() -> Result<(), String> {
    check_coolgan(
        "IGT60R190D1S",
        "PG-HSOF-8-3",
        "12.5A continuous Id at Tc=25°C and Tj=max, 600V Vds, 190mOhm max Rds(on) tested at IG=9.6mA, Id=5A, Tj=25°C",
    )?;
    check_coolgan(
        "IGT65R140D2",
        "PG-HSOF-8",
        "13A continuous Id at Tc=25°C and Tj=max, 650V Vds, 170mOhm max Rds(on) tested at IG=10mA, Id=3.1A, Tj=25°C",
    )
}
