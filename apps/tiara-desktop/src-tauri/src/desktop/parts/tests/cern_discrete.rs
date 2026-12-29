use super::Fixture;
use super::cern::{check, find, library};
use super::wiring::{probe_groups, probe_unit, verify_wired_styles};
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
