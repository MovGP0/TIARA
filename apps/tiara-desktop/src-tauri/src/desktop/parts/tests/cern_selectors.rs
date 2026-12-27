use super::cern::{check, library};
use super::wiring::{probe_groups, probe_unit, verify_wired_styles};
use super::{Asset, Fixture, Item};

fn find<'a>(items: &'a [Item], name: &str) -> Result<&'a Item, String> {
    items
        .iter()
        .find(|i| i.name == name)
        .ok_or_else(|| name.to_owned())
}

#[test]
fn selectors_keep_separate_throws_and_correct_wiper_landings() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("selector.tsm");
    let items = library("Switches")?;
    let mut total = (0, 0);
    for (name, units) in [
        ("SW DPDT 1NC-2C-3NO-4NC-5C-6NO", 2),
        ("SW DPDT 1NC-2C-3NO-4NO-5C-6NC", 2),
        ("SW DPDT 1NC-2NO-3C-4NC-5NO-6C", 2),
        ("SW DPDT 1NO-2C-3NC-4NO-5C-6NC", 2),
        ("SW Rotary 1 2 4 8 C", 1),
        ("SW Rotary 1 2 4 C", 1),
        ("SW Rotary 1 Poles 2 Ways 1 OFF", 1),
        ("SW Rotary 2 Poles 2 Ways 1 OFF", 1),
        ("SW Rotary 2 Poles 6 Ways Type1", 1),
        ("SW Rotary 2 Poles 6 Ways Type1_a", 2),
        ("SW Rotary 3 Poles 4 Ways Type1", 1),
        ("SW Rotary 4 Poles 3 Ways Type1", 1),
        ("SW SPDT 1C-2NO-3NC", 1),
        ("SW SPDT 1NC-2C-3NO", 1),
        ("SW SPDT 1NC-2C-3NO (ON-OFF-ON)", 1),
        ("SW SPDT 1NC-2C-3NO_4CASE", 1),
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(component) = &item.asset else {
            return Err(name.to_owned());
        };
        assert!(
            component.artwork.graphics.iter().all(|g| g.unit <= units),
            "{name} has a stray drawing unit"
        );
        for unit in 1..=units {
            let body = verify_wired_styles(item, unit, &path)?;
            assert!(
                body.pins.iter().all(|p| p.electrical == "passive"),
                "{name}"
            );
            total.0 += 1;
            total.1 += body.pins.len();
            match name {
                // Nidec CS-4-12XA has its common on the side opposite both throws.
                "SW Rotary 1 Poles 2 Ways 1 OFF" => {
                    check(&body, "3", "C1", "passive")?;
                    for (n, x) in [("1", -5_080_000), ("2", -5_080_000), ("3", 20_320_000)] {
                        assert_eq!(
                            body.terminal(n).ok_or("missing CS-4 lead")?.position_nm[0],
                            x
                        );
                    }
                }
                "SW Rotary 2 Poles 2 Ways 1 OFF" => {
                    check(&body, "2", "C1", "passive")?;
                    check(&body, "5", "C2", "passive")?;
                }
                "SW Rotary 4 Poles 3 Ways Type1" => {
                    for n in 1..=12 {
                        let p = body
                            .terminal(&n.to_string())
                            .ok_or("missing CK1052 throw")?;
                        assert_eq!((p.position_nm[0], p.angle), (-5_080_000, 0), "{n}");
                    }
                }
                _ => {}
            }
        }
    }
    assert_eq!(total, (21, 114));
    Ok(())
}

#[test]
fn bridge_phases_are_isolated_and_only_the_duplicate_negative_is_bonded() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("bridge.tsm");
    let items = library("Diodes")?;
    for (name, ac, plus, minus) in [
        ("Bridge Rectifier 1+ 2AC 3- 4AC", ["2", "4"], "1", "3"),
        ("Bridge Rectifier 1- 2AC 3AC 4+", ["2", "3"], "4", "1"),
        ("Bridge Rectifier 1AC 2AC 3+ 4-", ["1", "2"], "3", "4"),
    ] {
        let body = verify_wired_styles(find(&items, name)?, 1, &path)?;
        for pad in ac {
            check(&body, pad, "AC", "passive")?;
        }
        check(&body, plus, "+", "passive")?;
        check(&body, minus, "-", "passive")?;
    }
    let item = find(&items, "DDB6U145N16L")?;
    // The EUPEC circuit drawing shows three AC taps and two terminals on the anode bus.
    for style in [1, 2] {
        let (_, body) = probe_groups(item, 1, style, &[], &path, &[&["5", "6"]])?;
        assert_eq!(body.pins.len(), 6);
        for pad in ["1", "2", "3"] {
            check(&body, pad, &format!("AC{pad}"), "passive")?;
        }
        check(&body, "4", "+", "passive")?;
        for pad in ["5", "6"] {
            check(&body, pad, "-", "passive")?;
        }
    }
    Ok(())
}

#[test]
fn protection_arrays_distinguish_signal_ground_and_unused_pads() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("tvs.tsm");
    let items = library("Diodes")?;
    let (_, body) = probe_groups(find(&items, "BZA462A")?, 1, 1, &[], &path, &[&["2", "5"]])?;
    for pad in ["2", "5"] {
        check(&body, pad, "A", "passive")?;
    }
    let probe = |name: &str| probe_unit(find(&items, name)?, 1, 1, &[], &path);
    let (_, p) = probe("824015")?;
    check(&p, "5", "VDD", "power_in")?;
    let (_, p) = probe("D3V3F4U6S")?;
    check(&p, "2", "VN", "power_in")?;
    check(&p, "5", "VP", "power_in")?;
    let (_, p) = probe_groups(
        find(&items, "CDNBS08-SRDA")?,
        1,
        1,
        &[],
        &path,
        &[&["2", "3"], &["5", "8"]],
    )?;
    for pad in ["2", "3"] {
        check(&p, pad, "REF1", "power_in")?;
    }
    for pad in ["5", "8"] {
        check(&p, pad, "REF2", "power_in")?;
    }
    let (_, p) = probe("CDDFN10-0506N")?;
    for pad in ["3", "8"] {
        check(&p, pad, "NC", "no_connect")?;
    }
    for pad in ["9", "11"] {
        check(&p, pad, "GND", "power_in")?;
    }
    for (index, pad) in ["1", "10", "4", "7", "5", "6"].iter().enumerate() {
        check(&p, pad, &format!("IO{}", index + 1), "bidirectional")?;
    }
    let (_, p) = probe("CDSOT23-SLVU2.8")?;
    check(&p, "3", "COM", "passive")?;
    let (_, p) = probe("CDSOT23-SR208")?;
    check(&p, "2", "REF1", "power_in")?;
    check(&p, "5", "REF2", "power_in")?;
    Ok(())
}

#[test]
fn laser_array_shares_cathodes_and_keeps_each_drive_independent() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("vcsel.tsm");
    let items = library("Diodes")?;
    let item = find(&items, "APA4401040001")?;
    for style in [1, 2] {
        let (_, body) = probe_groups(item, 1, style, &[], &path, &[&["N1", "N2", "N3", "N4"]])?;
        assert_eq!(body.pins.len(), 13);
        for n in 1..=4 {
            let m = format!("M{n}");
            check(&body, &m, &m, "no_connect")?;
            for prefix in ["P", "N"] {
                let key = format!("{prefix}{n}");
                check(&body, &key, &key, "passive")?;
            }
        }
        check(&body, "DIEPAD", "DiePad", "passive")?;
    }
    Ok(())
}

#[test]
fn clock_views_preserve_control_and_output_roles() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("clock.tsm");
    let items = library("Crystals & Oscillators")?;
    let clk = verify_wired_styles(find(&items, "OSC_CRYSTEK_CCLD-033")?, 1, &path)?;
    check(&clk, "2", "NC", "no_connect")?;
    check(&clk, "4", "OUT", "tri_state")?;
    check(&clk, "5", "COUT", "tri_state")?;
    for name in [
        "Oscillator 1AFC 2GND 3OUT 4VDD",
        "Oscillator 1E 2GND 3OUT 4VDD",
        "Oscillator 1E 2GND 3OUT 4Vs",
        "Oscillator 1E/D 2GND 3OUT 4VDC",
        "Oscillator 1INH 2GND 3OUT 4VCC",
        "Oscillator 1NC 2GND 3OUT 4+Vs",
        "Oscillator 1NC 2GND 3OUT 4VDD",
        "Oscillator 1NC 4GND 5OUT 8+VS",
        "Oscillator 1NC 4GND 5OUT 8VDD",
        "Oscillator 1NC 7GND 8OUT 14Vs",
        "Oscillator 1OE 2GND 3CLK 4VDD",
        "Oscillator 1OE 2GND 3OUT 4VCC",
        "Oscillator 1ST 2GND 3OUT 4+Vs",
        "Oscillator 1ST 2GND 3OUT 4VCC",
    ] {
        let body = verify_wired_styles(find(&items, name)?, 1, &path)?;
        assert_eq!(body.pins.len(), 4);
        if name.starts_with("Oscillator 1OE ") {
            check(&body, "1", "OE", "input")?;
            check(
                &body,
                "3",
                if name.contains("3CLK") { "CLK" } else { "OUT" },
                "tri_state",
            )?;
        }
    }
    Ok(())
}
