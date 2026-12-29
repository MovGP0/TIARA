use super::Fixture;
use super::cern::{check, find, library};
use super::wiring::{probe_groups, probe_unit, verify_bonded_styles, verify_wired_styles};

#[test]
fn finder_coils_and_transfer_poles_retain_unit_and_terminal_numbers() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("finder.tsm");
    let items = library("Relays")?;
    for (model, poles) in [
        ("30.22", 2),
        ("32.21", 1),
        ("36.11-4001", 1),
        ("40.51", 1),
        ("40.52", 2),
        ("40.62", 2),
        ("41.52", 2),
        ("50.12", 2),
        ("55.12", 2),
        ("55.13", 3),
        ("55.32", 2),
        ("55.33", 3),
        ("55.34", 4),
        ("62.22", 2),
        ("62.23", 3),
        ("66.22", 2),
    ] {
        let relay = find(&items, &format!("REL_FINDER_{model}"))?;
        let coil = verify_wired_styles(relay, 1, &path)?;
        assert_eq!(coil.pins.len(), 2);
        for pole in 1..=poles {
            let switch = verify_wired_styles(relay, pole + 1, &path)?;
            assert_eq!(switch.pins.len(), 3);
            let pads = match model {
                "36.11-4001" => [3, 5, 4],
                "55.12" | "55.32" if pole == 2 => [12, 4, 8],
                "55.12" | "55.32" | "55.34" => [pole + 8, pole, pole + 4],
                "55.13" | "55.33" => [pole + 6, pole, pole + 3],
                "62.22" if pole == 2 => [7, 1, 4],
                "62.22" | "62.23" => [10 - pole, 4 - pole, 7 - pole],
                _ => [10 * pole + 1, 10 * pole + 2, 10 * pole + 4],
            };
            for pad in pads {
                let terminal = switch
                    .terminal(&pad.to_string())
                    .ok_or_else(|| format!("{model} unit {pole} missing {pad}"))?;
                assert_eq!(terminal.electrical, "passive");
            }
        }
    }
    Ok(())
}

#[test]
fn single_pole_finder_pairs_share_three_nets_in_both_styles() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("pairs.tsm");
    let items = library("Relays")?;
    for name in ["REL_FINDER_40.61", "REL_FINDER_41.61"] {
        let relay = find(&items, name)?;
        verify_wired_styles(relay, 1, &path)?;
        let groups: &[&[&str]] = &[&["11", "21"], &["12", "22"], &["14", "24"]];
        let (original, _) = probe_groups(relay, 2, 1, &[], &path, groups)?;
        let (alternative, body) = probe_groups(relay, 2, 2, &[], &path, groups)?;
        assert_eq!(original, alternative);
        assert_eq!(body.pins.len(), 6);
        for (pair, label) in groups.iter().zip(["C", "NC", "NO"]) {
            for number in *pair {
                check(&body, number, label, "passive")?;
            }
        }
    }
    Ok(())
}

#[test]
fn finder_make_and_break_variants_remain_independent() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("contact.tsm");
    let items = library("Relays")?;
    for (model, breaks, makes) in [
        ("32.21.X.XXX.X300", 0, 1),
        ("50.14-X22X", 2, 2),
        ("50.16-X42X", 2, 4),
        ("66.22-X30X", 0, 2),
        ("67.23", 0, 3),
    ] {
        let relay = find(&items, &format!("REL_FINDER_{model}"))?;
        verify_wired_styles(relay, 1, &path)?;
        for pole in 1..=breaks + makes {
            let contact = verify_wired_styles(relay, pole + 1, &path)?;
            assert_eq!(contact.pins.len(), 2);
            let expected = if pole <= breaks { "NC" } else { "NO" };
            assert!(contact.pins.iter().all(|p| p.electrical == "passive"));
            let base = 10 * pole;
            let make_offset = if model.starts_with("50.") && pole > breaks {
                3
            } else {
                1
            };
            check(&contact, &(base + make_offset).to_string(), "C", "passive")?;
            check(
                &contact,
                &(base + if pole <= breaks { 2 } else { 4 }).to_string(),
                expected,
                "passive",
            )?;
        }
    }
    Ok(())
}

#[test]
fn paired_emitter_numbers_follow_the_actual_package() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("emitters.tsm");
    let items = library("Transistors")?;
    for (name, control, collector, emitters) in [
        ("IXDN75N120", "2", "3", ["1", "4"]),
        ("NPN C1 E2 B3 E4", "3", "1", ["2", "4"]),
        ("NPN E1 B2 E3 C4", "2", "4", ["1", "3"]),
    ] {
        let item = find(&items, name)?;
        let body = verify_bonded_styles(item, 1, &path, &[&emitters])?;
        assert_eq!(body.pins.len(), 4);
        for number in emitters {
            check(&body, number, "E", "passive")?;
        }
        check(
            &body,
            control,
            if name == "IXDN75N120" { "G" } else { "B" },
            "passive",
        )?;
        check(&body, collector, "C", "passive")?;
    }
    Ok(())
}

#[test]
fn sytx2_isolated_configuration_uses_opposite_dot_positions_to_sytx1() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let item = find(&items, "XFMR_MINI-CIRCUITS_SYTX2-451-5W")?;
    let (_, body) = probe_unit(item, 1, 1, &[], &fixture.0.join("sytx2.tsm"))?;
    assert_eq!(body.pins.len(), 8);
    for (number, name) in [
        ("4", "PRI_DOT"),
        ("1", "PRI"),
        ("5", "SEC_DOT"),
        ("8", "SEC"),
    ] {
        check(&body, number, name, "passive")?;
    }
    for pad in ["2", "3", "6", "7"] {
        check(&body, pad, "GND", "passive")?;
    }
    Ok(())
}
