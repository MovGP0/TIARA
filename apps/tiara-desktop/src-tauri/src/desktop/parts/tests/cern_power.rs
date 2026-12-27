use super::Fixture;
use super::cern::{check, find, library};
use super::wiring::{probe_groups, probe_unit, verify_wired_styles};
use tiara_parts::drawing::Geometry;

#[test]
fn single_mosfets_keep_gate_source_drain_order_and_channel_mode() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("mosfet.tsm");
    let items = library("Transistors")?;
    for model in [
        "NTA4153NT1G",
        "NTE4151PT1G",
        "NTE4153NT1G",
        "NX138BKW",
        "PMV280ENEA",
        "LND150N8",
    ] {
        let item = find(&items, model)?;
        let body = verify_wired_styles(item, 1, &path)?;
        assert_eq!(body.pins.len(), 3);
        check(&body, "1", "G", "passive")?;
        check(&body, "2", "S", "passive")?;
        check(&body, "3", "D", "passive")?;
        // A normally-on channel is a single continuous stroke, enhancement has three.
        let x = if model == "LND150N8" {
            3_810_000
        } else {
            5_080_000
        };
        let strokes=body.artwork.graphics.iter().filter(|g|matches!(&g.geometry,Geometry::Polyline{points} if matches!(points.as_slice(),[[a,_],[b,_]] if *a==x && *b==x))).count();
        assert_eq!(strokes, if model == "LND150N8" { 1 } else { 3 }, "{model}");
    }
    Ok(())
}

#[test]
fn nta_and_nte4153_clamp_the_input_before_the_gate_resistor() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("clamp.tsm");
    let items = library("Transistors")?;
    for model in ["NTA4153NT1G", "NTE4153NT1G"] {
        let (_, drawing) = probe_unit(find(&items, model)?, 1, 1, &[], &path)?;
        // onsemi NTA4153N/D, page 1. Pin 1 branches at the zeners,
        // with only the resistor's other end feeding the insulated gate.
        let branch = [4_064_000, -3_048_000];
        let contact = [4_064_000, 0];
        let gate = [5_080_000, 0];
        let mut junctions = Vec::new();
        let mut segments = Vec::new();
        for graphic in &drawing.artwork.graphics {
            match &graphic.geometry {
                Geometry::Circle { center, .. } => junctions.push(*center),
                Geometry::Polyline { points } => segments.push(points.as_slice()),
                _ => {}
            }
        }
        assert!(junctions.contains(&branch));
        assert!(!junctions.contains(&contact));
        assert!(
            segments.contains(
                &[
                    [1_270_000, 0],
                    [2_032_000, 0],
                    [2_032_000, -3_048_000],
                    branch
                ]
                .as_slice()
            )
        );
        assert!(segments.contains(&[contact, gate].as_slice()));
        assert!(segments.contains(&[[4_064_000, -2_286_000], branch].as_slice()));
        assert!(segments.contains(&[contact, [4_064_000, -762_000]].as_slice()));
    }
    Ok(())
}

#[test]
fn dual_mosfet_units_keep_independent_pads_and_polarity() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("dual.tsm");
    let items = library("Transistors")?;
    for model in ["NTZD3155CT1G", "NX138AKS", "PMGD280UN"] {
        let item = find(&items, model)?;
        for (unit, pads) in [(1, ["1", "2", "6"]), (2, ["4", "5", "3"])] {
            let drawing = verify_wired_styles(item, unit, &path)?;
            assert_eq!(drawing.pins.len(), 3);
            for (pad, role) in pads.into_iter().zip(["S", "G", "D"]) {
                check(&drawing, pad, &format!("{role}{unit}"), "passive")?;
            }
            let p_channel = model == "NTZD3155CT1G" && unit == 2;
            assert!(drawing.artwork.graphics.iter().any(|g| matches!(&g.geometry,
                Geometry::Polyline { points } if matches!(points.as_slice(),[[tail,top],[tip,_],[end,bottom]] if tail==end && top>bottom && (*tip>*tail)==p_channel)
            )), "{model} unit {unit}");
        }
    }
    Ok(())
}

#[test]
fn power_mosfet_gate_stays_separate_from_both_lead_groups() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("power.tsm");
    let items = library("Transistors")?;
    for model in ["NTMFS002P03P8Z", "NTTFS5116PL"] {
        let item = find(&items, model)?;
        let groups: &[&[&str]] = &[&["1", "2", "3"], &["5", "6", "7", "8", "9"]];
        let (standard, _) = probe_groups(item, 1, 1, &[], &path, groups)?;
        let (alternative, body) = probe_groups(item, 1, 2, &[], &path, groups)?;
        assert_eq!(standard, alternative);
        assert_eq!(body.pins.len(), 9);
        check(&body, "4", "G", "passive")?;
        for (pads, role) in groups.iter().zip(["S", "D"]) {
            for pad in *pads {
                check(&body, pad, role, "passive")?;
            }
        }
    }
    Ok(())
}

#[test]
fn integrated_drivers_retain_the_correct_gate_network_per_channel() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("drivers.tsm");
    let items = library("Transistors")?;
    for (model, series, pull_down) in [
        ("NUD3105LT1G", "1k", "300k"),
        ("NUD3124D", "10k", "100k"),
        ("NUD3124L", "10k", "100k"),
        ("NUD3160LT1G", "10k", "100k"),
    ] {
        let item = find(&items, model)?;
        let dual = model == "NUD3124D";
        for unit in 1..=if dual { 2 } else { 1 } {
            let mut original = None;
            for style in 1..=2 {
                let (probes, body) = probe_unit(item, unit, style, &[], &path)?;
                if let Some(first) = original.replace(probes.clone()) {
                    assert_eq!(first, probes);
                }
                let labels: Vec<_> = body
                    .artwork
                    .graphics
                    .iter()
                    .filter_map(|g| match &g.geometry {
                        Geometry::Text { label } if label.value.ends_with('k') => {
                            Some(label.value.as_str())
                        }
                        _ => None,
                    })
                    .collect();
                assert_eq!(labels.len(), 2);
                assert!(
                    labels.contains(&series) && labels.contains(&pull_down),
                    "{model} {labels:?}"
                );
                let pads = match (dual, unit) {
                    (false, _) => ["1", "2", "3"],
                    (true, 1) => ["2", "1", "6"],
                    _ => ["5", "4", "3"],
                };
                for (pad, label) in pads.into_iter().zip(["G", "S", "D"]) {
                    let name = if dual {
                        format!("{label}{unit}")
                    } else {
                        label.to_owned()
                    };
                    check(&body, pad, &name, "passive")?;
                }
            }
        }
    }
    Ok(())
}

#[test]
fn saved_cern_symbols_keep_bonded_and_unused_pads_after_reopening() -> Result<(), String> {
    use super::Store;
    use std::{fs, path::Path};

    let fixture = Fixture::new()?;
    let database = fixture.0.join("symbols-v1");
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries/cern/SchLib");
    let names = [
        ("Transistors", "NTTFS5116PL"),
        ("Inductors & Transformers", "XFMR_MURATA_786-3"),
    ];
    {
        let session = Store::new(database.clone());
        for (library, _) in names {
            let filename = format!("{library}.kicad_sym");
            let temporary = fixture.0.join(&filename);
            fs::copy(source.join(filename), &temporary).map_err(|why| why.to_string())?;
            session.import(&temporary, None)?;
            fs::remove_file(temporary).map_err(|why| why.to_string())?;
        }
    }

    let store = Store::new(database);
    let path = fixture.0.join("reopened.tsm");
    for (library, name) in names {
        let hits = store.find(name, 0, false, true, Some(library))?;
        let [row] = hits.rows.as_slice() else {
            return Err(format!("Expected one saved {name}, found {}", hits.total));
        };
        let item = store.item(row.id)?;
        assert_eq!(item.name, name);
        if library == "Transistors" {
            let groups: &[&[&str]] = &[&["1", "2", "3"], &["5", "6", "7", "8", "9"]];
            let (original, _) = probe_groups(&item, 1, 1, &[], &path, groups)?;
            let (alternative, _) = probe_groups(&item, 1, 2, &[], &path, groups)?;
            assert_eq!(original, alternative);
        } else {
            let body = verify_wired_styles(&item, 1, &path)?;
            check(&body, "2", "PRI_CT", "passive")?;
            check(&body, "5", "NU", "no_connect")?;
        }
    }
    Ok(())
}

#[test]
fn murata_center_taps_and_independent_secondaries_survive_reload() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("murata.tsm");
    let items = library("Inductors & Transformers")?;
    for (model, pads, arcs) in [
        ("5600", &["SEC_DOT", "NF", "SEC"][..], 2),
        (
            "786-3",
            &["PRI_DOT", "PRI_CT", "PRI", "SEC", "NU", "SEC_DOT"],
            8,
        ),
        (
            "78602",
            &["PRI_DOT", "SEC1_DOT", "SEC2_DOT", "SEC2", "SEC1", "PRI"],
            12,
        ),
    ] {
        let item = find(&items, &format!("XFMR_MURATA_{model}"))?;
        let body = verify_wired_styles(item, 1, &path)?;
        assert_eq!(body.pins.len(), pads.len());
        for (number, label) in (1..).zip(pads) {
            let role = if matches!(*label, "NF" | "NU") {
                "no_connect"
            } else {
                "passive"
            };
            check(&body, &number.to_string(), label, role)?;
        }
        let count = body
            .artwork
            .graphics
            .iter()
            .filter(|g| matches!(g.geometry, Geometry::Arc { .. }))
            .count();
        assert_eq!(count, arcs);
    }
    Ok(())
}
