use super::Fixture;
use super::cern::{check, find, library};
use super::wiring::{probe_groups, probe_unit, verify_wired_styles};

#[test]
fn surge_protection_and_attenuators_follow_the_package_pinouts() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("protection.tsm");
    let items = library("Diodes")?;
    for (name, labels) in [
        ("DRTR5V0U2SR", &["GND", "I/O1", "I/O2", "VCC"][..]),
        (
            "DRTR5V0U4SL",
            &["I/O1", "I/O2", "GND", "I/O3", "I/O4", "NC"],
        ),
        ("CDSOT23-T03LC", &["TVS", "D", "COM"]),
        ("Dual Diode ESD", &["GND", "I/O1", "I/O2"]),
        ("HSMP-3866", &["RF1", "SERIES", "RF2", "SHUNT2", "SHUNT1"]),
        ("FP-1310-5I-XXX", &["GND", "LDC", "PDA", "LDA/PDC", "CASE"]),
        ("MEMS-VOA-5.5", &["-", "+", "GND"]),
        ("VS-40HF100", &["C"]),
        ("VS-70HFR", &["A"]),
    ] {
        let (_, body) = probe_unit(find(&items, name)?, 1, 1, &[], &path)?;
        assert_eq!(body.pins.len(), labels.len(), "{name}");
        for (index, label) in labels.iter().enumerate() {
            let role = match (*label, name.starts_with("DRTR")) {
                ("NC", _) => "no_connect",
                ("GND" | "VCC", true) => "power_in",
                (_, true) => "bidirectional",
                ("GND", false) if name == "MEMS-VOA-5.5" => "power_in",
                _ => "passive",
            };
            check(&body, &(index + 1).to_string(), label, role)?;
        }
    }
    let (_, thin) = probe_groups(
        find(&items, "IDL08G65C5")?,
        1,
        1,
        &[],
        &path,
        &[&["3", "4"]],
    )?;
    for pad in ["1", "2"] {
        check(&thin, pad, "NC", "no_connect")?;
    }
    for pad in ["3", "4"] {
        check(&thin, pad, "A", "passive")?;
    }
    check(&thin, "5", "C", "passive")?;
    let (_, lc) = probe_groups(
        find(&items, "LC03-3.3B")?,
        1,
        1,
        &[],
        &path,
        &[&["1", "8"], &["2", "3", "6", "7"], &["4", "5"]],
    )?;
    assert_eq!(lc.pins.len(), 8);
    assert!(lc.pins.iter().all(|p| p.electrical == "passive"));
    Ok(())
}

#[test]
fn bridge_and_dual_rectifiers_preserve_independent_ac_and_common_leads() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("diodes.tsm");
    let items = library("Diodes")?;
    for (name, ac, negative) in [
        ("Bridge Rectifier 1+ 2- 3AC 4AC", ["3", "4"], "2"),
        ("Bridge Rectifier 1+ 2AC 3AC 4-", ["2", "3"], "4"),
        ("Bridge Rectifier 1+ 3- 4AC 6AC", ["4", "6"], "3"),
    ] {
        let (_, body) = probe_unit(find(&items, name)?, 1, 1, &[], &path)?;
        for pad in ac {
            check(&body, pad, "AC", "passive")?;
        }
        check(&body, "1", "+", "passive")?;
        check(&body, negative, "-", "passive")?;
    }
    for (name, common) in [
        ("Diode x2 A1C2C4_A3C2C4", "COMC"),
        ("Diode x2 C1A2A4_C3A2A4", "COMA"),
    ] {
        for unit in [1, 2] {
            let (_, body) = probe_groups(find(&items, name)?, unit, 1, &[], &path, &[&["2", "4"]])?;
            assert_eq!(body.pins.len(), 3);
            for pad in ["2", "4"] {
                check(&body, pad, common, "passive")?;
            }
        }
    }
    Ok(())
}

#[test]
fn sitime_enable_and_thermal_contacts_depend_on_the_order_code() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("sitime.tsm");
    let items = library("Crystals & Oscillators")?;
    for model in [
        "SIT9120",
        "SIT9121",
        "SIT9365",
        "SIT9365-B",
        "SiT3372AC-2B2",
        "SiT3372AC-2E2",
    ] {
        let item = find(&items, &format!("Oscillator SI-TIME_{model}"))?;
        let body = if model == "SiT3372AC-2E2" {
            // SiT3372 package E bonds its center pad to GND. SiT9365 does not.
            let groups: &[&[&str]] = &[&["3", "7"]];
            let (standard, _) = probe_groups(item, 1, 1, &[], &path, groups)?;
            let (alternative, body) = probe_groups(item, 1, 2, &[], &path, groups)?;
            assert_eq!(standard, alternative);
            check(&body, "7", "EP/GND", "power_in")?;
            body
        } else {
            verify_wired_styles(item, 1, &path)?
        };
        if model == "SIT9365" {
            check(&body, "7", "EP", "passive")?;
        }
        let vcxo = model.starts_with("SiT3372");
        check(&body, "1", if vcxo { "VIN" } else { "OE" }, "input")?;
        check(&body, "2", "NC", "no_connect")?;
        for (pad, label) in [("4", "OUT+"), ("5", "OUT-")] {
            check(&body, pad, label, if vcxo { "output" } else { "tri_state" })?;
        }
    }
    Ok(())
}

#[test]
fn programmable_clock_options_keep_enable_and_cmos_contacts_distinct() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("xo.tsm");
    let items = library("Crystals & Oscillators")?;
    for model in [
        "Si510-4N",
        "Si510-6N",
        "Si511-6N",
        "Si514",
        "Si515-CAA",
        "Si530_a",
        "Si531",
        "Si545",
        "Si570",
        "Si570-CMOS",
    ] {
        let body = verify_wired_styles(
            find(&items, &format!("Oscillator SILICON-LAB_{model}"))?,
            1,
            &path,
        )?;
        match model {
            "Si510-4N" => {
                check(&body, "1", "OE", "input")?;
                check(&body, "3", "CLK", "tri_state")?;
                continue;
            }
            "Si514" => {
                check(&body, "1", "SDA", "bidirectional")?;
                check(&body, "2", "SCL", "input")?;
            }
            "Si515-CAA" => {
                check(&body, "1", "Vc", "input")?;
                check(&body, "2", "OE", "input")?;
            }
            "Si511-6N" | "Si531" | "Si545" => {
                check(&body, "1", "OE", "input")?;
                check(&body, "2", "NC", "no_connect")?;
            }
            _ => {
                check(&body, "1", "NC", "no_connect")?;
                check(&body, "2", "OE", "input")?;
            }
        }
        if model.starts_with("Si570") {
            check(&body, "7", "SDA", "bidirectional")?;
            check(&body, "8", "SCL", "input")?;
        }
        if matches!(model, "Si570-CMOS" | "Si515-CAA") {
            check(&body, "4", "CLK", "tri_state")?;
            check(&body, "5", "NC", "no_connect")?;
        } else {
            for (pad, label) in [("4", "CLK+"), ("5", "CLK-")] {
                check(
                    &body,
                    pad,
                    label,
                    if model == "Si514" {
                        "output"
                    } else {
                        "tri_state"
                    },
                )?;
            }
        }
    }
    Ok(())
}
