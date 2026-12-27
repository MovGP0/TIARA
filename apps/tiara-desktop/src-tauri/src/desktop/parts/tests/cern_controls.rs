use super::cern::{check, find, library};
use super::wiring::{probe_groups, probe_unit, verify_wired_styles};
use super::{Asset, Fixture};

#[test]
fn navigation_buttons_and_rotary_contacts_follow_the_land_pattern() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("selectors.tsm");
    let items = library("Switches")?;
    for (name, labels) in [
        ("SW_ALPS_SKQUCAA010", ["A", "B", "C", "COM", "D", "CENTER"]),
        (
            "SW_APEM_MU-AS90R",
            ["A", "B", "C", "D (COM)", "E", "F (CENTER)"],
        ),
    ] {
        let body = verify_wired_styles(find(&items, name)?, 1, &path)?;
        assert_eq!(body.pins.len(), 6);
        for (index, label) in labels.iter().enumerate() {
            check(&body, &(index + 1).to_string(), label, "passive")?;
        }
    }
    for (name, weights, shared) in [
        ("SW Rotary 1 2 3 4 C1 C2", ["4", "1", "2", "3"], true),
        ("SW Rotary 1 2 4 8 C1 C2", ["1", "2", "4", "8"], false),
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.to_owned());
        };
        assert!(symbol.artwork.graphics.iter().all(|g| g.unit <= 1));
        let groups: &[&[&str]] = if shared { &[&["C1", "C2"]] } else { &[] };
        let (pads, body) = probe_groups(item, 1, 1, &[], &path, groups)?;
        assert_eq!(pads.len(), 6);
        assert_eq!(pads, probe_groups(item, 1, 2, &[], &path, groups)?.0);
        for pad in weights {
            let dial = if shared && pad == "4" { "0" } else { pad };
            check(&body, pad, dial, "passive")?;
        }
    }
    Ok(())
}

#[test]
fn slide_and_rotary_poles_keep_their_own_contacts() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("contacts.tsm");
    let items = library("Switches")?;
    for (name, count) in [
        ("SW Rotary 1 Pole 10 Ways Type1", 11),
        ("SW Rotary 1 Pole 12 Ways Type1", 13),
        ("SW_TYCO_1-1825010-4", 12),
        ("SW_TYCO_1825163-1", 6),
        ("SW_TYCO_1825163-3", 10),
        ("SW_TYCO_2-1825010-2", 12),
        ("SW_UNIMEC_15502-16250-1K0816-1692488-2K08", 10),
        ("SW_UNIMEC_15552-16250-1K0816-1692488-2K08", 10),
    ] {
        let body = verify_wired_styles(find(&items, name)?, 1, &path)?;
        assert_eq!(body.pins.len(), count, "{name}");
        assert!(body.pins.iter().all(|p| p.electrical == "passive"));
        if name.starts_with("SW_UNIMEC") {
            check(&body, "9", "A", "passive")?;
            check(&body, "10", "K", "passive")?;
        }
    }
    for (name, count) in [
        ("SMD Solder Jumper 3 Pads", 3),
        ("SW SP8T DIP Switch", 16),
        ("SW_TYCO_2-1825139-8", 8),
    ] {
        let (_, body) = probe_unit(find(&items, name)?, 1, 1, &[], &path)?;
        assert_eq!(body.pins.len(), count);
        assert!(body.pins.iter().all(|p| p.electrical == "passive"));
    }
    Ok(())
}

#[test]
fn thyristor_tabs_and_auxiliary_returns_join_only_their_own_electrodes() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("thyristors.tsm");
    let items = library("Diodes")?;
    let probe = |name: &str, groups: &[&[&str]]| {
        probe_groups(find(&items, name)?, 1, 1, &[], &path, groups)
    };
    let (_, module) = probe(
        "SEMIX302KT16S",
        &[&["1", "9"], &["2", "5"], &["3", "4", "7"]],
    )?;
    assert_eq!(module.pins.len(), 9);
    probe("SK 120 KQ 16", &[&["10", "11"], &["14", "15"]])?;
    probe("SK 70 KQ 12", &[])?;
    probe("Thyristor 1C2A3G", &[])?;
    let (_, tabbed) = probe("Thyristor 1C2A3G4A", &[&["2", "4"]])?;
    check(&tabbed, "4", "A", "passive")?;
    let (_, gate) = probe("Thyristor 1C2G3A", &[])?;
    check(&gate, "2", "G", "passive")?;
    let (_, triac) = probe("Triac 1AC2G3AC", &[])?;
    check(&triac, "1", "T1", "passive")?;
    check(&triac, "2", "G", "passive")?;
    check(&triac, "3", "T2", "passive")
}

#[test]
fn external_flow_through_pads_stay_independent_until_routed() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("protection.tsm");
    let items = library("Diodes")?;
    let probe = |name: &str| probe_unit(find(&items, name)?, 1, 1, &[], &path);
    for name in ["TPD1E05U06DPY", "UCLAMP3301H"] {
        let (_, p) = probe(name)?;
        check(&p, "1", "IO", "bidirectional")?;
        check(&p, "2", "GND", "power_in")?;
    }
    let (_, sensor) = probe("SPT02-236DDB")?;
    check(&sensor, "1", "A1", "passive")?;
    check(&sensor, "2", "K", "passive")?;
    check(&sensor, "3", "A2", "passive")?;
    let (_, small) = probe("SP3012-03")?;
    check(&small, "5", "I/O", "bidirectional")?;
    let (_, array) = probe("SP3012-06")?;
    assert_eq!(array.pins.len(), 14);
    check(&array, "10", "GND", "power_in")?;
    for n in 1..=7 {
        check(&array, &n.to_string(), &format!("PCB{n}"), "passive")?;
    }
    for name in ["SFH250", "SFH756"] {
        let (_, diode) = probe(name)?;
        check(&diode, "1", "A", "passive")?;
        check(&diode, "2", "C", "passive")?;
    }
    for (name, count) in [
        ("SP3051-04H", 6),
        ("STH1W44-LP", 8),
        ("Thyristor Surge Suppressor", 2),
        ("Trisil", 2),
        ("SKNa 20", 1),
    ] {
        assert_eq!(probe(name)?.1.pins.len(), count, "{name}");
    }
    Ok(())
}

#[test]
fn clock_options_preserve_control_reference_and_bus_roles() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("clock.tsm");
    let items = library("Crystals & Oscillators")?;
    for (name, pin, label, role) in [
        ("KYOCERA_KV7050B-C3", "5", "NC", "no_connect"),
        ("MAXIM_DS1077", "8", "SCL", "input"),
        ("MICROCHIP_DSC1122", "2", "NC", "no_connect"),
        ("MICROCHIP_DSC1123", "2", "NC", "no_connect"),
        ("MICROCHIP_VC-830", "5", "CFO", "tri_state"),
        ("MICROCHIP_VCC6XA", "1", "NC", "no_connect"),
        ("MORION_MV209", "2", "Uref", "power_out"),
        ("ONSEMI_NBVSP", "2", "OE", "input"),
        ("PERICOM_FRETHE025", "5", "NC", "no_connect"),
        ("PERICOM_SH", "2", "NC", "no_connect"),
        ("PLETRONICS OLA5007", "5", "VS", "power_in"),
        ("RAKON_ROX2522S4", "1", "DNC", "no_connect"),
        ("RENESAS_XLH", "5", "NC", "no_connect"),
        ("RENESAS_XLL", "5", "~{OUT}", "output"),
        ("RENESAS_XUL", "5", "~{OUT}", "output"),
        ("RFX_OS560", "4", "TRIM", "input"),
        ("RICHARDSON_RVCS1050A", "2", "Vt", "input"),
        ("RTC-8564JE", "6", "SCL", "input"),
        ("SI-TIME_SIT3821", "2", "OE", "input"),
    ] {
        let p = verify_wired_styles(find(&items, &format!("Oscillator {name}"))?, 1, &path)?;
        check(&p, pin, label, role)?;
        match name {
            "PLETRONICS OLA5007" => {
                check(&p, "3", "VC", "input")?;
                check(&p, "4", "VREF", "power_out")?;
            }
            "RTC-8564JE" => {
                check(&p, "5", "CLKOUT", "output")?;
                check(&p, "7", "SDA", "bidirectional")?;
                check(&p, "10", "~{INT}", "open_collector")?;
                assert_eq!(
                    p.pins
                        .iter()
                        .filter(|pin| pin.electrical == "no_connect")
                        .count(),
                    12
                );
            }
            "ONSEMI_NBVSP" => check(&p, "5", "~{CLK}", "output")?,
            "SI-TIME_SIT3821" => check(&p, "5", "OUT-", "tri_state")?,
            _ => {}
        }
    }
    Ok(())
}
