use super::Fixture;
use super::cern::{check, find, library};
use super::wiring::{probe_groups, probe_unit, verify_wired_styles};

#[test]
fn quartz_plates_stay_isolated_from_reserved_and_case_lands() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("crystal.tsm");
    let items = library("Crystals & Oscillators")?;
    let (_, pair) = probe_unit(find(&items, "Quartz Crystal")?, 1, 1, &[], &path)?;
    assert_eq!(pair.pins.len(), 2);
    for (name, plates, extra, label, kind, bonded) in [
        (
            "Quartz Crystal 1X 2-3NC 4X",
            ["1", "4"],
            &["2", "3"][..],
            "NC",
            "no_connect",
            false,
        ),
        // JGC49-3423B figure 1 shows a diagonal trace between the two unused corners.
        (
            "Quartz Crystal 1X 2-4NC 3X",
            ["1", "3"],
            &["2", "4"],
            "NC",
            "no_connect",
            true,
        ),
        (
            "Quartz Crystal 1X 2CASE 3CASE 4X",
            ["1", "4"],
            &["2", "3"],
            "CASE",
            "passive",
            true,
        ),
        (
            "Quartz Crystal 1X 2GND 3X 4GND",
            ["1", "3"],
            &["2", "4"],
            "GND",
            "passive",
            false,
        ),
        (
            "Quartz Crystal 1X 2X 3GND",
            ["1", "2"],
            &["3"],
            "GND",
            "passive",
            false,
        ),
    ] {
        let groups: &[&[&str]] = if bonded { &[extra] } else { &[] };
        let (_, body) = probe_groups(find(&items, name)?, 1, 1, &[], &path, groups)?;
        assert_eq!(body.pins.len(), plates.len() + extra.len());
        for pad in plates {
            check(&body, pad, "X", "passive")?;
        }
        for pad in extra {
            check(&body, pad, label, kind)?;
        }
    }
    Ok(())
}

#[test]
fn wenzel_case_returns_and_tuning_inputs_survive_both_views() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("wenzel.tsm");
    let items = library("Crystals & Oscillators")?;
    let sprinter = find(&items, "Oscillator WENZEL 501-27514-X4")?;
    let groups: &[&[&str]] = &[&["4", "5", "6"]];
    let (a, _) = probe_groups(sprinter, 1, 1, &[], &path, groups)?;
    let (b, body) = probe_groups(sprinter, 1, 2, &[], &path, groups)?;
    assert_eq!(a, b);
    check(&body, "1", "Output", "output")?;
    check(&body, "2", "VS", "power_in")?;
    check(&body, "3", "ET", "input")?;
    for pad in ["4", "5", "6"] {
        check(&body, pad, "GND", "power_in")?;
    }
    let onyx = verify_wired_styles(
        find(&items, "Oscillator 1OUT 2GND 3TUNE 4NC 5+VS")?,
        1,
        &path,
    )?;
    check(&onyx, "3", "TUNE", "input")?;
    check(&onyx, "4", "NC", "no_connect")?;
    check(&onyx, "5", "+Vs", "power_in")?;
    Ok(())
}

#[test]
fn control_functions_and_output_types_match_clock_packages() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("clock.tsm");
    let items = library("Crystals & Oscillators")?;
    for (model, control, name, out, output) in [
        ("1E/D 2GND 3OUT 4VDD", "1", "E/D", "3", "tri_state"),
        ("1OE 2GND 3OUT 4VDD", "1", "OE", "3", "tri_state"),
        ("1OE 3GND 4OUT 6VCC", "1", "OE", "4", "tri_state"),
        (
            "1S{backslash}T{backslash} 2GND 3OUT 4VCC",
            "1",
            "~{ST}",
            "3",
            "tri_state",
        ),
        (
            "1S{backslash}T{backslash} 2GND 3OUT 4VDD",
            "1",
            "~{ST}",
            "3",
            "tri_state",
        ),
        ("1VC 2GND 3OUT 4VDD", "1", "VC", "3", "output"),
        ("1VC 2GND 3CLK 4VDD", "1", "VC", "3", "output"),
        ("TXC_BJ", "2", "EN", "4", "tri_state"),
        ("VECTRON_VX-501-0253", "1", "VC", "4", "output"),
    ] {
        let body = verify_wired_styles(find(&items, &format!("Oscillator {model}"))?, 1, &path)?;
        check(&body, control, name, "input")?;
        check(
            &body,
            out,
            if model.contains("3CLK") { "CLK" } else { "OUT" },
            output,
        )?;
        if model.starts_with("VECTRON") {
            check(&body, "5", "NC", "no_connect")?;
        }
        if model.starts_with("1OE 3GND") {
            assert_eq!(body.pins.len(), 4);
            check(&body, "6", "VCC", "power_in")?;
        }
    }
    for (model, data, clock, role) in [
        ("TEXAS_LMK61E07-SIA", "1", "2", "output"),
        ("TEXAS_LMK61E2-SIA", "7", "8", "tri_state"),
        ("SILICON-LAB_Si571", "7", "8", "tri_state"),
    ] {
        let body = verify_wired_styles(find(&items, &format!("Oscillator {model}"))?, 1, &path)?;
        check(&body, data, "SDA", "bidirectional")?;
        check(&body, clock, "SCL", "input")?;
        let labels = if model.starts_with("TEXAS") {
            ["OUTP", "OUTN"]
        } else {
            ["CLK+", "CLK-"]
        };
        check(&body, "4", labels[0], role)?;
        check(&body, "5", labels[1], role)?;
    }
    Ok(())
}

#[test]
fn resolver_lc_and_rf_package_contacts_preserve_their_roles() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("analog.tsm");
    let items = library("Crystals & Oscillators")?;
    let resolver = verify_wired_styles(find(&items, "AD2S99")?, 1, &path)?;
    check(&resolver, "11", "LOS", "open_collector")?;
    for pad in ["4", "8", "9", "13", "14", "15"] {
        check(&resolver, pad, "NC", "no_connect")?;
    }
    let (_, lc) = probe_unit(find(&items, "MC100EL1648DTG")?, 1, 1, &[], &path)?;
    for (pad, label) in [("1", "TANK"), ("5", "AGC"), ("8", "BIAS")] {
        check(&lc, pad, label, "passive")?;
    }
    let ros = verify_wired_styles(find(&items, "ROS-XXXXX")?, 1, &path)?;
    check(&ros, "2", "VTUNE", "input")?;
    check(&ros, "10", "RFOUT", "output")?;
    check(&ros, "14", "VCC", "power_in")?;
    let switches = library("Diodes")?;
    // The PCB footprint has five areas of copper numbered 1. RF and control use cables.
    for name in ["ZMSW-1211", "ZMSW-1211_a"] {
        let (_, body) = probe_unit(find(&switches, name)?, 1, 1, &[], &path)?;
        assert_eq!(body.pins.len(), 1);
        check(&body, "1", "CASE", "passive")?;
    }
    Ok(())
}
