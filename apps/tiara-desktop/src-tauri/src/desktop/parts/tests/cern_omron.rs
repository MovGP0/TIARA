use super::Fixture;
use super::cern::{check, find, library};
use super::wiring::{probe_groups, verify_wired_styles};

#[test]
fn omron_coils_retain_polarity_and_unused_terminals() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("coils.tsm");
    let items = library("Relays")?;
    for (models, left, right, labels) in [
        (
            "G2R-1A-E G2RG-2A4 G2RL-24 G2RL-2A",
            "1",
            "8",
            ["COIL", "COIL"],
        ),
        ("G5Q-1 G6RL-1", "1", "5", ["COIL", "COIL"]),
        ("G5V-1", "2", "9", ["COIL", "COIL"]),
        ("G5V-2", "1", "16", ["COIL", "COIL"]),
        ("G6L", "8", "5", ["COIL", "COIL"]),
        ("G6A-2 G6A-434", "1", "16", ["COIL+", "COIL-"]),
        ("G6B-1114P", "6", "1", ["COIL+", "COIL-"]),
        (
            "G6B-2014P G6B-2114P G6B-2214P G6C-1 G6C-2",
            "8",
            "1",
            ["COIL+", "COIL-"],
        ),
        ("G6E-134P", "1", "6", ["COIL+", "COIL-"]),
        ("G6H-2", "1", "10", ["COIL+", "COIL-"]),
        (
            "G6J-2 G6J-Y G6K-2 G6K-2F-RF G6K-2F-RF-T",
            "1",
            "8",
            ["COIL+", "COIL-"],
        ),
        ("G6S-2 G6S-2F G6S-2G", "1", "12", ["COIL+", "COIL-"]),
        ("G6AK-2", "1", "16", ["SET+", "SET-"]),
        ("G6AU-2", "1", "16", ["SET+/RESET-", "SET-/RESET+"]),
        (
            "G6KU-2F-RF G6KU-2F-Y",
            "1",
            "8",
            ["SET+/RESET-", "SET-/RESET+"],
        ),
        ("G6SU-2G", "1", "12", ["SET+/RESET-", "SET-/RESET+"]),
    ] {
        for model in models.split_whitespace() {
            let item = find(&items, &format!("REL_OMRON_{model}"))?;
            let coil = verify_wired_styles(item, 1, &path)?;
            check(&coil, left, labels[0], "passive")?;
            check(&coil, right, labels[1], "passive")?;
            assert_eq!(coil.pins.len(), if model == "G6H-2" { 4 } else { 2 });
            if model == "G6H-2" {
                for pad in ["5", "6"] {
                    check(&coil, pad, "NU", "no_connect")?;
                }
            } else if model == "G6AK-2" {
                let reset = verify_wired_styles(item, 2, &path)?;
                check(&reset, "2", "RESET+", "passive")?;
                check(&reset, "15", "RESET-", "passive")?;
            }
        }
    }
    Ok(())
}

#[test]
fn omron_transfer_contacts_keep_common_break_make_order() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("transfer.tsm");
    let items = library("Relays")?;
    for (models, poles) in [
        ("G2RL-24", &[[3, 2, 4], [6, 7, 5]][..]),
        ("G5Q-1 G6RL-1", &[[2, 4, 3]]),
        ("G5V-2 G6A-2 G6AK-2 G6AU-2", &[[4, 6, 8], [13, 11, 9]]),
        (
            "G6A-434",
            &[[4, 6, 8], [13, 11, 9], [14, 12, 10], [3, 5, 7]],
        ),
        ("G6E-134P", &[[7, 10, 12]]),
        ("G6H-2", &[[3, 2, 4], [8, 9, 7]]),
        (
            "G6J-2 G6J-Y G6K-2 G6K-2F-RF G6K-2F-RF-T G6KU-2F-RF G6KU-2F-Y",
            &[[3, 2, 4], [6, 7, 5]],
        ),
        ("G6S-2 G6S-2F G6S-2G G6SU-2G", &[[4, 3, 5], [9, 10, 8]]),
    ] {
        for model in models.split_whitespace() {
            let item = find(&items, &format!("REL_OMRON_{model}"))?;
            let first = if model == "G6AK-2" { 3 } else { 2 };
            for (unit, pads) in (first..).zip(poles) {
                let pole = verify_wired_styles(item, unit, &path)?;
                assert_eq!(pole.pins.len(), 3);
                for (pad, label) in pads.iter().zip(["C", "NC", "NO"]) {
                    check(&pole, &pad.to_string(), label, "passive")?;
                }
            }
        }
    }
    Ok(())
}

#[test]
fn omron_make_and_break_poles_have_distinct_resting_states() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("contact.tsm");
    let items = library("Relays")?;
    for (model, first, second) in [
        ("G2RG-2A4", "NO", Some("NO")),
        ("G2RL-2A", "NO", Some("NO")),
        ("G6B-1114P", "NO", None),
        ("G6B-2014P", "NC", Some("NC")),
        ("G6B-2114P", "NO", Some("NC")),
        ("G6B-2214P", "NO", Some("NO")),
        ("G6C-1", "NO", None),
        ("G6C-2", "NO", Some("NC")),
        ("G6L", "NO", None),
    ] {
        let item = find(&items, &format!("REL_OMRON_{model}"))?;
        let pole = verify_wired_styles(item, 2, &path)?;
        assert_eq!(pole.pins.len(), 2);
        check(
            &pole,
            if model == "G6L" { "2" } else { "3" },
            "C",
            "passive",
        )?;
        check(&pole, "4", first, "passive")?;
        if let Some(label) = second {
            let pole = verify_wired_styles(item, 3, &path)?;
            assert_eq!(pole.pins.len(), 2);
            check(&pole, "6", "C", "passive")?;
            check(&pole, "5", label, "passive")?;
        }
    }
    Ok(())
}

#[test]
fn parallel_contacts_and_rf_shields_join_only_their_own_pads() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("bonds.tsm");
    let items = library("Relays")?;
    let shield: &[&[&str]] = &[&["C1", "C2"]];
    let wide: &[&[&str]] = &[&["C1", "C10", "C2", "C3", "C4", "C5", "C6", "C7", "C8", "C9"]];
    let pairs: &[&[&str]] = &[&["3", "6"], &["4", "5"]];
    let common: &[&[&str]] = &[&["5", "6"]];
    for (model, unit, groups) in [
        ("G2R-1A-E", 2, pairs),
        ("G5V-1", 2, common),
        ("G6K-2F-RF", 4, shield),
        ("G6KU-2F-RF", 4, shield),
        ("G6K-2F-RF-T", 4, wide),
    ] {
        let item = find(&items, &format!("REL_OMRON_{model}"))?;
        let (original, _) = probe_groups(item, unit, 1, &[], &path, groups)?;
        let (alternative, body) = probe_groups(item, unit, 2, &[], &path, groups)?;
        assert_eq!(original, alternative);
        for (index, pads) in groups.iter().enumerate() {
            let label = if unit == 4 {
                "CASE"
            } else if index == 0 {
                "C"
            } else {
                "NO"
            };
            for pad in *pads {
                check(&body, pad, label, "passive")?;
            }
        }
        if model == "G5V-1" {
            check(&body, "1", "NC", "passive")?;
            check(&body, "10", "NO", "passive")?;
        }
    }
    Ok(())
}

#[test]
fn mrf101_mirror_packages_bond_the_tab_only_when_present() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("mrf.tsm");
    let items = library("Transistors")?;
    for (order, gate, drain) in [("1G 2S 3D", "1", "3"), ("1D 2S 3G", "3", "1")] {
        for tab in [false, true] {
            let suffix = if tab { " 4S" } else { "" };
            let item = find(&items, &format!("N-MOSFET-D {order}{suffix}"))?;
            let groups: &[&[&str]] = if tab { &[&["2", "4"]] } else { &[] };
            let (_, body) = probe_groups(item, 1, 1, &[], &path, groups)?;
            assert_eq!(body.pins.len(), if tab { 4 } else { 3 });
            check(&body, gate, "G", "passive")?;
            check(&body, drain, "D", "passive")?;
            check(&body, "2", "S", "passive")?;
            if tab {
                check(&body, "4", "S", "passive")?;
            }
        }
    }
    Ok(())
}
