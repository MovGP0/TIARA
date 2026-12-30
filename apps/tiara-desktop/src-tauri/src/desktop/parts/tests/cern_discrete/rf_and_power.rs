use super::{Fixture, check, find, library, verify_bonded_styles};

#[test]
fn rf_devices_keep_gate_drain_and_source_groups_separate() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Transistors")?;
    // The source polygon includes all four corner terminals and thermal land 9.
    let device = find(&items, "BLF202")?;
    let body = verify_bonded_styles(
        device,
        1,
        &f.0.join("blf.tsm"),
        &[&["1", "4", "5", "8", "9"], &["2", "3"], &["6", "7"]],
    )?;
    assert_eq!(body.pins.len(), 9);
    for pin in ["1", "4", "5", "8"] {
        check(&body, pin, "S", "passive")?;
    }
    for pin in ["2", "3"] {
        check(&body, pin, "G", "passive")?;
    }
    for pin in ["6", "7"] {
        check(&body, pin, "D", "passive")?;
    }
    check(&body, "9", "EP", "passive")?;

    let device = find(&items, "QPD1013")?;
    let body = verify_bonded_styles(
        device,
        1,
        &f.0.join("qpd.tsm"),
        &[&["1", "2", "3"], &["4", "5", "6"]],
    )?;
    assert_eq!(body.pins.len(), 7);
    for pin in ["1", "2", "3"] {
        check(&body, pin, "VG", "passive")?;
    }
    for pin in ["4", "5", "6"] {
        check(&body, pin, "VD", "passive")?;
    }
    check(&body, "7", "VS/GND", "power_in")?;
    Ok(())
}

#[test]
fn gan_switch_and_isolated_igbt_keep_gate_and_return_leads() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Transistors")?;
    let device = find(&items, "IGC037S12S1")?;
    let body = verify_bonded_styles(
        device,
        1,
        &f.0.join("gan.tsm"),
        &[&["2", "4"], &["3", "5", "6"]],
    )?;
    assert_eq!(body.pins.len(), 6);
    check(&body, "1", "G", "input")?;
    for pin in ["2", "4"] {
        check(&body, pin, "D", "passive")?;
    }
    for pin in ["3", "5", "6"] {
        check(&body, pin, "S", "passive")?;
    }
    let device = find(&items, "VS-GB75DA120UP")?;
    let body = verify_bonded_styles(device, 1, &f.0.join("igbt.tsm"), &[&["1", "4"]])?;
    assert_eq!(body.pins.len(), 4);
    for (pin, label) in [("1", "E"), ("2", "G"), ("3", "C"), ("4", "E")] {
        check(&body, pin, label, "passive")?;
    }
    Ok(())
}
