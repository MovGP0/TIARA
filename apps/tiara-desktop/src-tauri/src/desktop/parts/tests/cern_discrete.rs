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
