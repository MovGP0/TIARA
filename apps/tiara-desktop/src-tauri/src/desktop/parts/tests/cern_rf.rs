use super::cern::{check, find, library};
use super::wiring::{probe_unit, verify_bonded_styles};
use super::{Asset, Fixture};
use tiara_parts::drawing::Geometry;

#[test]
fn reed_relay_diode_faces_positive_coil_and_contact_stays_isolated() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("reed.tsm");
    let items = library("Relays")?;
    let relay = find(&items, "REL_COTO_9117-XX-11")?;
    let (_, coil) = probe_unit(relay, 1, 1, &[], &path)?;
    assert_eq!(coil.pins.len(), 2);
    check(&coil, "1", "COIL+", "passive")?;
    check(&coil, "2", "COIL-", "passive")?;
    // Coto 9117, note 2. The triangle points left onto the cathode bar on pin 1's side.
    let segments: Vec<_> = coil
        .artwork
        .graphics
        .iter()
        .filter_map(|g| match &g.geometry {
            Geometry::Polyline { points } => Some(points.as_slice()),
            _ => None,
        })
        .collect();
    assert!(segments.iter().any(|points| {
        matches!(points, [base, [tip, y], opposite, end]
            if base == end && base[0] == opposite[0] && tip < &base[0]
                && segments.iter().any(|line| matches!(line, [[a, top], [b, bottom]]
                    if a == tip && b == tip && top.min(bottom) < y && y < top.max(bottom))))
    }));
    let (_, contact) = probe_unit(relay, 2, 1, &[], &path)?;
    assert_eq!(contact.pins.len(), 2);
    check(&contact, "4", "C", "passive")?;
    check(&contact, "3", "NO", "passive")
}

#[test]
fn differential_filter_outputs_stay_distinct_from_returns_and_isolated_lands() -> Result<(), String>
{
    let fixture = Fixture::new()?;
    let path = fixture.0.join("filter.tsm");
    let items = library("Inductors & Transformers")?;
    for model in ["DLFCN-290", "LFCN-291-1PM", "DLFCG-540"] {
        let filter = find(&items, &format!("FIL_MINI-CIRCUITS_{model}"))?;
        let (_, body) = probe_unit(filter, 1, 1, &[], &path)?;
        assert_eq!(body.pins.len(), 6);
        for (number, name) in [
            ("1", "RFIN1"),
            ("6", "RFIN2"),
            ("3", "RFOUT1"),
            ("4", "RFOUT2"),
        ] {
            check(&body, number, name, "passive")?;
        }
        for pad in ["2", "5"] {
            if model == "DLFCG-540" {
                check(&body, pad, "NC", "no_connect")?;
            } else {
                check(&body, pad, "GND", "passive")?;
            }
        }
    }
    Ok(())
}

#[test]
fn bias_tee_dc_feed_is_separate_from_rf_and_unused_pad() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let item = find(&items, "FIL_MINI-CIRCUITS_TCBT-2R5G+")?;
    let (_, body) = probe_unit(item, 1, 1, &[], &fixture.0.join("bias-tee.tsm"))?;
    assert_eq!(body.pins.len(), 4);
    check(&body, "1", "DC", "passive")?;
    check(&body, "2", "ISOLATE", "no_connect")?;
    check(&body, "3", "RF+DC", "passive")?;
    check(&body, "4", "RF", "passive")
}

#[test]
fn passive_rf_filters_route_signal_pads_separately_from_all_package_returns() -> Result<(), String>
{
    let fixture = Fixture::new()?;
    let path = fixture.0.join("passband.tsm");
    let items = library("Inductors & Transformers")?;
    for (model, count, input, output) in [
        ("BFCN-1801", 3, 1, 3),
        ("BFCN-2500", 4, 1, 3),
        ("BFCN-3085", 4, 1, 3),
        ("BFCN-3600", 4, 1, 3),
        ("BFCN-4100", 4, 1, 3),
        ("BFCN-4800", 4, 1, 3),
        ("BFCN-8000+", 4, 1, 3),
        ("BFCN-8350+", 4, 1, 3),
        ("BPGE-542R", 4, 1, 3),
        ("HFCN-103+", 4, 1, 3),
        ("HFCN-2100+", 4, 1, 3),
        ("LFCN", 4, 1, 3),
        ("BPF-F200+", 18, 18, 9),
        ("JCBP-900", 14, 2, 9),
        ("LFCG", 8, 8, 4),
        ("SXBP", 8, 1, 8),
        ("SYBP-1275", 6, 4, 6),
        ("SYBP-92+", 6, 4, 6),
    ] {
        let filter = find(&items, &format!("FIL_MINI-CIRCUITS_{model}"))?;
        let (_, body) = probe_unit(filter, 1, 1, &[], &path)?;
        assert_eq!(body.pins.len(), count);
        for terminal in &body.pins {
            for coord in terminal.position_nm {
                assert_eq!(coord % 1_270_000, 0, "{model} pad {}", terminal.number);
            }
        }
        for pad in 1..=count {
            let (label, kind) = match pad {
                n if n == input => ("RFIN", "passive"),
                n if n == output => ("RFOUT", "passive"),
                2 | 11 if model == "BPF-F200+" => ("NC", "no_connect"),
                _ => ("GND", "passive"),
            };
            check(&body, &pad.to_string(), label, kind)?;
        }
    }
    Ok(())
}

#[test]
fn filter_artwork_reaches_ground_pins_and_marks_both_output_coils() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("filter-geometry.tsm");
    let items = library("Inductors & Transformers")?;
    for model in [
        "BFCN-3085",
        "BFCN-3600",
        "BFCN-4100",
        "BFCN-4800",
        "BPF-F200+",
        "BPGE-542R",
    ] {
        let item = find(&items, &format!("FIL_MINI-CIRCUITS_{model}"))?;
        let (_, body) = probe_unit(item, 1, 1, &[], &path)?;
        let pad = body
            .terminal(if model == "BPF-F200+" { "14" } else { "4" })
            .ok_or("missing ground pin")?;
        let [x, y] = pad.position_nm;
        let endpoint = [x - pad.length_nm, y];
        assert!(
            body.artwork.graphics.iter().any(
                |g| matches!(&g.geometry,Geometry::Polyline{points} if points.contains(&endpoint))
            ),
            "{model}"
        );
    }
    let item = find(&items, "FIL_MINI-CIRCUITS_LFCN-291-1PM")?;
    let (_, body) = probe_unit(item, 1, 1, &[], &path)?;
    let mut dots: Vec<_> = body
        .artwork
        .graphics
        .iter()
        .filter_map(|g| match g.geometry {
            Geometry::Circle {
                center,
                radius_nm: 127_000,
            } => Some(center),
            _ => None,
        })
        .collect();
    dots.sort_unstable();
    assert_eq!(dots.len(), 4);
    assert_eq!(dots[0][0], dots[1][0]);
    assert_eq!(dots[2][0], dots[3][0]);
    assert_eq!(dots[0][1], dots[2][1]);
    assert_eq!(dots[1][1], dots[3][1]);
    assert!(dots[0][0] < dots[2][0] && dots[0][1] < dots[1][1]);
    Ok(())
}

#[test]
fn paired_emitters_share_a_net_after_reload() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("emitter.tsm");
    let items = library("Transistors")?;
    let transistor = find(&items, "BFP720")?;
    let body = verify_bonded_styles(transistor, 1, &path, &[&["2", "4"]])?;
    assert_eq!(body.pins.len(), 4);
    for (pad, name) in [("1", "B"), ("2", "E"), ("3", "C"), ("4", "E")] {
        check(&body, pad, name, "passive")?;
    }
    Ok(())
}

#[test]
fn planar_cores_are_board_parts_without_electrical_terminals() -> Result<(), String> {
    let items = library("Inductors & Transformers")?;
    for name in ["Core_E", "Core_I"] {
        let Asset::Symbol(core) = &find(&items, name)?.asset else {
            return Err(name.to_owned());
        };
        assert!(core.exclude_from_sim && core.on_board && core.include_in_bom);
        assert!(core.pins.is_empty());
    }
    Ok(())
}
