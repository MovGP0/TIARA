use super::Fixture;
use super::cern::{check, find, library};
use super::wiring::{probe_unit, verify_bonded_styles, verify_wired_styles};
use tiara_parts::drawing::Geometry;

#[test]
fn solid_state_finder_devices_keep_polarity_and_spare_socket_terminal() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("static.tsm");
    let items = library("Relays")?;
    let relay = find(&items, "REL_FINDER_34.81")?;
    for (unit, terminals) in [
        (1, [("A1", "IN+"), ("A2", "IN-")]),
        (2, [("13", "OUT+"), ("14", "OUT-")]),
    ] {
        let body = verify_wired_styles(relay, unit, &path)?;
        assert_eq!(body.pins.len(), 2);
        for (number, name) in terminals {
            check(&body, number, name, "passive")?;
        }
    }
    let overlay = find(&items, "RELS_FINDER_93.11")?;
    let (_, body) = probe_unit(overlay, 1, 1, &[], &path)?;
    assert_eq!(body.pins.len(), 3);
    check(&body, "12", "NC", "no_connect")?;
    let socket = find(&items, "RELS_FINDER_93.11_a")?;
    let (_, body) = probe_unit(socket, 1, 1, &[], &path)?;
    assert_eq!(body.pins.len(), 5);
    check(&body, "13", "11", "passive")?;
    for pad in ["A1", "A2", "12", "14"] {
        check(&body, pad, pad, "passive")?;
    }
    Ok(())
}

#[test]
fn finder_socket_overlays_and_standalone_socket_pads_are_distinct() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("bases.tsm");
    let items = library("Relays")?;
    for model in ["94.12", "94.13", "94.14", "97.12", "94.12_a", "94.14_a"] {
        let socket = find(&items, &format!("RELS_FINDER_{model}"))?;
        let (_, body) = probe_unit(socket, 1, 1, &[], &path)?;
        let coil = if model == "97.12" {
            ["A1", "A2"]
        } else {
            ["13", "14"]
        };
        check(&body, coil[0], "A1", "passive")?;
        check(&body, coil[1], "A2", "passive")?;
        let poles: &[u16] = match model {
            "94.12_a" => &[1, 4],
            "94.14_a" => &[1, 2, 3, 4],
            _ => &[],
        };
        assert_eq!(body.pins.len(), 2 + 3 * poles.len());
        for &pole in poles {
            for (offset, code) in [(8, 1), (0, 2), (4, 4)] {
                check(
                    &body,
                    &(offset + pole).to_string(),
                    &(10 * pole + code).to_string(),
                    "passive",
                )?;
            }
        }
    }
    Ok(())
}

#[test]
fn dual_transistors_isolate_units_and_join_only_documented_collector_pairs() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let items = library("Transistors")?;
    let path = fixture.0.join("dual.tsm");
    for name in [
        "BC847BS", "BC847BV", "BC847PN", "BC848CP", "BC857BS", "BC857BV", "BC857RA",
    ] {
        let item = find(&items, name)?;
        for (unit, base, emitter, collectors) in
            [(1, "2", "1", ["6", "7"]), (2, "5", "4", ["3", "8"])]
        {
            let body = if name == "BC857RA" {
                verify_bonded_styles(item, unit, &path, &[&collectors])?
            } else {
                verify_wired_styles(item, unit, &path)?
            };
            assert_eq!(body.pins.len(), if name == "BC857RA" { 4 } else { 3 });
            check(&body, base, "B", "passive")?;
            check(&body, emitter, "E", "passive")?;
            check(&body, collectors[0], "C", "passive")?;
            if name == "BC857RA" {
                check(&body, collectors[1], "C", "passive")?;
            }
        }
    }
    for name in ["BCV61", "BCV62"] {
        let body = verify_wired_styles(find(&items, name)?, 1, &path)?;
        for (num, label) in [("1", "C2/B1/B2"), ("2", "C1"), ("3", "E1"), ("4", "E2")] {
            check(&body, num, label, "passive")?;
        }
    }
    Ok(())
}

#[test]
fn mini_circuits_winding_polarity_and_center_taps_follow_each_pin_table() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let path = fixture.0.join("rf.tsm");
    // Ordered as dotted primary, primary return, dotted secondary, secondary return,
    // then the two middle package leads in numerical order.
    for (name, ends, middle) in [
        ("ADT1-1+", ["3", "1", "4", "6"], ["NC", "NC"]),
        ("ADT1-1WT+", ["3", "1", "6", "4"], ["SEC_CT", "NC"]),
        ("ADT1.5-1+", ["1", "3", "4", "6"], ["SEC_CT", "NC"]),
        ("ADT16-1T+", ["3", "1", "4", "6"], ["NC", "SEC_CT"]),
        ("ADT2-1T+", ["3", "1", "6", "4"], ["NC", "SEC_CT"]),
        ("ADT2-1T-1P+", ["3", "1", "4", "6"], ["NC", "SEC_CT"]),
        ("ADT4-1WT+", ["3", "1", "4", "6"], ["NC", "SEC_CT"]),
        ("ADT9-1T+", ["3", "1", "4", "6"], ["NC", "SEC_CT"]),
        ("ADTL1-12", ["1", "3", "6", "4"], ["NC", "NC"]),
        ("ADTT1-1+", ["3", "1", "4", "6"], ["PRI_CT", "SEC_CT"]),
    ] {
        let item = find(&items, &format!("XFMR_MINI-CIRCUITS_{name}"))?;
        let (_, body) = probe_unit(item, 1, 1, &[], &path)?;
        assert_eq!(body.pins.len(), 6);
        for (pad, label) in ends.into_iter().zip(["PRI_DOT", "PRI", "SEC_DOT", "SEC"]) {
            check(&body, pad, label, "passive")?;
        }
        for (pad, label) in ["2", "5"].into_iter().zip(middle) {
            check(
                &body,
                pad,
                label,
                if label == "NC" {
                    "no_connect"
                } else {
                    "passive"
                },
            )?;
        }
        let dots: Vec<_> = body
            .artwork
            .graphics
            .iter()
            .filter_map(|g| match g.geometry {
                Geometry::Circle { center, .. } => Some(center),
                _ => None,
            })
            .collect();
        assert_eq!(dots.len(), 2, "{name}");
        for (dot, plain) in [(ends[0], ends[1]), (ends[2], ends[3])] {
            let [x, y] = body.terminal(dot).ok_or("missing dot")?.position_nm;
            let other = body.terminal(plain).ok_or("missing return")?.position_nm;
            assert_eq!(
                dots.iter()
                    .filter(|d| d[0].abs_diff(x) < 10_000_000
                        && d[1].abs_diff(y) < d[1].abs_diff(other[1]))
                    .count(),
                1,
                "{name} pad {dot}"
            );
        }
    }
    Ok(())
}
