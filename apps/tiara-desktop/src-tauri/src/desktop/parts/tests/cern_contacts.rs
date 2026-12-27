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
fn illuminated_and_navigation_keys_bond_only_the_two_sides_of_each_contact() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("key.tsm");
    let items = library("Switches")?;
    for name in ["PB_CTS_228ADS2AAWFCMBA", "PB_CTS_228ADS2ARGFCMBA"] {
        let item = find(&items, name)?;
        for style in [1, 2] {
            let (_, body) = probe_groups(item, 1, style, &[], &path, &[&["1", "2"], &["3", "4"]])?;
            assert_eq!(body.pins.len(), 4);
            for (pad, label) in [("1", "C"), ("2", "C"), ("3", "NO"), ("4", "NO")] {
                check(&body, pad, label, "passive")?;
            }
        }
        let leds = verify_wired_styles(item, 2, &path)?;
        assert_eq!(leds.pins.len(), 2);
        for pad in ["L1", "L2"] {
            check(&leds, pad, pad, "passive")?;
        }
    }
    let item = find(&items, "PB_MEC_NAVIKITTH30WL")?;
    let groups: &[&[&str]] = &[
        &["L1", "L2"],
        &["L3", "L4"],
        &["R1", "R2"],
        &["R3", "R4"],
        &["U1", "U2"],
        &["U3", "U4"],
        &["D1", "D2"],
        &["D3", "D4"],
        &["C1", "C2"],
        &["C3", "C4"],
    ];
    let (pins, body) = probe_groups(item, 1, 1, &[], &path, groups)?;
    assert_eq!(body.pins.len(), 20);
    assert_eq!(pins, probe_groups(item, 1, 2, &[], &path, groups)?.0);
    Ok(())
}

#[test]
fn encoder_and_selectors_retain_distinct_poles_and_omit_empty_units() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("switch.tsm");
    let items = library("Switches")?;
    for (name, units, count) in [
        ("PB_SCHNEIDER_ZB6E2A", 1, 2),
        ("SMD Solder Jumper", 1, 2),
        ("SW SPDT 1NC-2NO-3C", 1, 3),
        ("SW SPDT 1NO-2C-3NC", 1, 3),
        ("SW SPDT 1NO-2C-3NC (ON-OFF-ON)", 1, 3),
        ("SW SPDT 1ON-3C (OFF-ON)", 1, 2),
        ("SW SPDT 4NO-5C-6NC", 1, 3),
        ("SW_ALPS_EC11B15242AE", 1, 5),
        ("SW_ALPS_SRBM131300", 2, 5),
        ("SW_ALPS_SRBM140700", 2, 5),
        ("SW_C&K_A12542MNCQ", 1, 9),
        ("SW_C&K_OS202011MA0Q", 1, 6),
        ("SW_C&K_PCM13SMTR", 1, 4),
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(component) = &item.asset else {
            return Err(name.to_owned());
        };
        assert!(
            component.artwork.graphics.iter().all(|g| g.unit <= units),
            "{name}"
        );
        for unit in 1..=units {
            let body = verify_wired_styles(item, unit, &path)?;
            assert_eq!(body.pins.len(), count, "{name}");
            if name == "SW_ALPS_SRBM131300" {
                check(
                    &body,
                    if unit == 1 { "F5" } else { "R4" },
                    "NC",
                    "no_connect",
                )?;
            } else {
                assert!(
                    body.pins.iter().all(|p| p.electrical == "passive"),
                    "{name}"
                );
            }
            if name == "SW SPDT 1ON-3C (OFF-ON)" {
                check(&body, "1", "NO", "passive")?;
            }
        }
    }
    Ok(())
}

#[test]
fn esd_polarity_and_reference_rails_survive_reload() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("protect.tsm");
    let items = library("Diodes")?;
    let probe = |name: &str| probe_unit(find(&items, name)?, 1, 1, &[], &path);
    let (_, p) = probe("ESD5V3L1U-02LRH")?;
    check(&p, "1", "I/O1", "passive")?;
    check(&p, "2", "GND", "passive")?;
    let (_, p) = probe("DS9503P+")?;
    for pad in ["3", "4"] {
        check(&p, pad, "NC", "no_connect")?;
    }
    for name in ["DVIULC6-4SC6", "HDMIULC6-4SC6", "NUP4114"] {
        let (_, p) = probe(name)?;
        check(&p, "2", "GND", "power_in")?;
        check(&p, "5", "VBUS", "power_in")?;
    }
    let (_, p) = probe_groups(
        find(&items, "NUP4201DR2G")?,
        1,
        1,
        &[],
        &path,
        &[&["2", "3"], &["5", "8"]],
    )?;
    assert_eq!(p.pins.len(), 8);
    let (_, p) = probe_groups(find(&items, "PESD1LVDS")?, 1, 1, &[], &path, &[&["3", "8"]])?;
    for pad in ["6", "7", "9", "10"] {
        check(&p, pad, "NC", "no_connect")?;
    }
    for (pad, label) in [("1", "CH1-"), ("2", "CH1+"), ("4", "CH2-"), ("5", "CH2+")] {
        check(&p, pad, label, "bidirectional")?;
    }
    for (unit, a, b) in [(1, "1", "8"), (2, "2", "7"), (3, "3", "6"), (4, "4", "5")] {
        let (_, body) = probe_unit(
            find(&items, "Diode x4 DIL TVS Bi-Directional")?,
            unit,
            1,
            &[],
            &path,
        )?;
        for pad in [a, b] {
            check(&body, pad, &format!("IO{pad}"), "passive")?;
        }
    }
    Ok(())
}

#[test]
fn clocks_distinguish_io_supplies_references_and_control_inputs() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("clock.tsm");
    let items = library("Crystals & Oscillators")?;
    for (name, pad, label, role) in [
        ("1STBY 2GND 3OUT 4VDD", "3", "OUT", "tri_state"),
        ("1TS 2GND 3OUT 4VDD", "3", "OUT", "tri_state"),
        ("1TS 3GND 4OUT 6VDD", "4", "OUT", "tri_state"),
        ("1VC 2GND 3CLK 4VDD", "1", "VC", "input"),
        ("1VC 2GND 3OUT 4+Vs", "4", "+Vs", "power_in"),
        ("1VC 2GND 3OUT 4VCC", "4", "VCC", "power_in"),
        ("1VCC 3GND 4OUT 6VDD", "1", "VC", "input"),
        ("1VCO 2GND 3OUT 4VCC", "1", "VCO", "input"),
        ("1VCO 3GND 4OUT 6VCC", "6", "VDD", "power_in"),
        ("1VIO 2GND 3OUT 4VCC", "1", "VIO", "power_in"),
        ("4GND 5OUT 8E/D 9VCC", "5", "OUT", "tri_state"),
        ("4GND 5OUT 8OE 9VCC 10VC", "10", "VC", "input"),
        ("ABRACON_AK2A_1", "2", "NC", "no_connect"),
        ("ABRACON_AK7_1", "2", "NC", "no_connect"),
        ("ABRACON_AOCJY", "2", "VREF", "power_out"),
        ("ABRACON_AOCJY1", "1", "CTRLV", "input"),
        ("ABRACON_ASG-D-V", "2", "OE", "input"),
        ("ABRACON_ASG-D-X", "2", "NC", "no_connect"),
        ("ABRACON_ASGTX-D-X", "1", "NC", "no_connect"),
    ] {
        let p = verify_wired_styles(find(&items, &format!("Oscillator {name}"))?, 1, &path)?;
        check(&p, pad, label, role)?;
        if name.starts_with("ABRACON_AK") {
            check(&p, "4", "OUT", "tri_state")?;
            check(&p, "5", "COUT", "tri_state")?;
        } else if name.starts_with("ABRACON_ASG-D-") {
            check(&p, "4", "OUT", "tri_state")?;
            check(&p, "5", "~{OUT}", "tri_state")?;
        }
    }
    Ok(())
}
