use super::cern::{check, find, library};
use super::wiring::{probe_groups, probe_unit, verify_wired_styles};
use super::{Asset, Fixture};

#[test]
fn switches_keep_independent_poles_mounts_and_illumination() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("switch.tsm");
    let items = library("Switches")?;
    for (name, count) in [
        ("SW_CW_GF-126-0159", 6),
        ("SW_E-SWITCH_1004P3T1B1M2RE", 12),
        ("SW_E-SWITCH_1004P3T2B4M7QE", 14),
        ("SW_E-SWITCH_EGL2290R", 8),
        ("SW_EOZ-INTERDIL_09.20000.39", 4),
        ("SW_EOZ-INTERDIL_09.40000.03", 4),
        ("SW_NIKKAI_G12JHD", 7),
        ("SW_NKK_B12JJPC", 5),
        ("SW_NKK_B12JJVC", 7),
        ("SW_NKK_UB225SKG035C", 8),
        ("SW_NKK_UB225SKG035F", 8),
        ("SW_RS_734-7270", 6),
        ("SW_TT_EN16ABVM22B0F20", 6),
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(component) = &item.asset else {
            return Err(name.to_owned());
        };
        assert!(
            component.artwork.graphics.iter().all(|g| g.unit <= 1),
            "{name}"
        );
        let body = verify_wired_styles(item, 1, &path)?;
        assert_eq!(body.pins.len(), count, "{name}");
        assert!(
            body.pins.iter().all(|p| p.electrical == "passive"),
            "{name}"
        );
        if name.starts_with("SW_E-SWITCH_1004") {
            for pole in 0..4 {
                for (offset, label) in [(1, "T1"), (2, "C"), (3, "T2")] {
                    check(&body, &(3 * pole + offset).to_string(), label, "passive")?;
                }
            }
            if count == 14 {
                for pad in ["MECH1", "MECH2"] {
                    check(&body, pad, "MECH", "passive")?;
                }
            }
        }
        if name.starts_with("SW_NKK_UB225") {
            check(&body, "7", "A", "passive")?;
            check(&body, "8", "C", "passive")?;
        }
    }
    Ok(())
}

#[test]
fn detector_stacks_are_distinct_from_the_tilt_legend() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("detect.tsm");
    let items = library("Switches")?;
    let groups: &[&[&str]] = &[&["1", "2"], &["3", "4"]];
    let detector = find(&items, "SW_WURTH_461011220101")?;
    let (pins, body) = probe_groups(detector, 1, 1, &[], &path, groups)?;
    assert_eq!(pins.len(), 4);
    assert!(body.pins.iter().all(|p| p.electrical == "passive"));
    assert_eq!(pins, probe_groups(detector, 1, 2, &[], &path, groups)?.0);
    let legend = find(&items, "Tilt Switch Type1_1")?;
    let Asset::Symbol(symbol) = &legend.asset else {
        return Err(legend.name.clone());
    };
    assert!(!symbol.on_board && !symbol.include_in_bom);
    assert!(symbol.pins.is_empty() && !symbol.artwork.graphics.is_empty());
    let (_, tilt) = probe_unit(find(&items, "Tilt Switch Type2")?, 1, 1, &[], &path)?;
    assert_eq!(tilt.pins.len(), 2);
    let (_, key) = probe_unit(find(&items, "SW_MULTICOMP_MCMT5-F-V")?, 1, 1, &[], &path)?;
    check(&key, "4", "B", "passive")?;
    check(&key, "5", "COM", "passive")?;
    check(&key, "6", "D", "passive")?;
    Ok(())
}

#[test]
fn flow_through_protectors_preserve_the_numbered_package_lands() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("rails.tsm");
    let items = library("Diodes")?;
    let probe = |name: &str| probe_unit(find(&items, name)?, 1, 1, &[], &path);
    for suffix in ["", " [alt]"] {
        let (_, p) = probe(&format!("ESD7016MUTAG{suffix}"))?;
        assert_eq!(p.pins.len(), 8);
        check(&p, "3", "VBUS/GND", "power_in")?;
        check(&p, "6", "GND", "power_in")?;
        for (i, pad) in ["1", "2", "4", "5", "7", "8"].iter().enumerate() {
            check(&p, pad, &format!("I/O{}", i + 1), "bidirectional")?;
        }
        for (model, ground, nc) in [
            ("RCLAMP0524PA", "3", ["6", "7", "9", "10"]),
            ("RCLAMP0544T.TCT", "9", ["5", "6", "7", "8"]),
        ] {
            let (_, p) = probe(&format!("{model}{suffix}"))?;
            assert_eq!(p.pins.len(), 9);
            check(&p, ground, "GND", "power_in")?;
            for pad in nc {
                check(&p, pad, "NC", "no_connect")?;
            }
            if ground == "3" {
                assert!(p.terminal("8").is_none());
            }
        }
    }
    for (name, pad, label, role) in [
        ("POLYZEN", "3", "VOUT", "passive"),
        ("PRTR5V0U2X", "4", "VCC", "power_in"),
        ("PRTR5V0U4D", "5", "VBUS", "power_in"),
        ("PRTR5V0U4Y", "5", "VBUS", "power_in"),
        ("PUSB2X4Y", "5", "NC", "no_connect"),
        ("SL12.TC", "3", "NC", "no_connect"),
        ("SLVU2.8HTG", "3", "COM", "passive"),
        ("SM712", "3", "GND", "passive"),
        ("SP0503BAHTG", "1", "A", "passive"),
        ("SRV05-4", "5", "VBUS", "power_in"),
    ] {
        let (_, p) = probe(name)?;
        check(&p, pad, label, role)?;
    }
    Ok(())
}

#[test]
fn oscillator_inputs_and_differential_outputs_follow_each_option() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("osc.tsm");
    let items = library("Crystals & Oscillators")?;
    for (name, pad, label, role) in [
        ("ABRACON_ASVV", "2", "TS", "input"),
        ("AXTAL_AXIOM45", "2", "VREF", "power_out"),
        ("CONNOR-WINFIELD_OH100-VC", "4", "NC", "no_connect"),
        ("CONNOR-WINFIELD_OH300-50503CF", "5", "DNC", "no_connect"),
        ("CRYSTEK_CVCO55CC", "10", "RFOUT", "output"),
        ("CRYSTEK_CVCO55CL", "10", "RFOUT", "output"),
        ("CRYSTEK_CVCO55CX", "10", "RFOUT", "output"),
        ("ECS_ECOC-2522", "2", "VREF", "power_out"),
        ("ECS_ECX2-LMV", "1", "OE", "input"),
        ("FOX_FXO-HC73", "3", "OUT", "tri_state"),
        ("FOX_FXO-LC53", "6", "VDD", "power_in"),
        ("IDT_8N4Q001", "1", "DNU", "no_connect"),
        ("IDT_XLL7", "2", "NC", "no_connect"),
        ("IQD_CFPV-45", "5", "N/C", "no_connect"),
        ("IQD_IQXO-618", "2", "NC", "no_connect"),
        ("IQD_LFVCXO100246", "5", "N/C", "no_connect"),
        ("KVG_O.30.800813-LF", "3", "VS", "power_in"),
        ("KYOCERA_KT7050A_TCXO", "10", "GND", "power_in"),
    ] {
        let p = verify_wired_styles(find(&items, &format!("Oscillator {name}"))?, 1, &path)?;
        check(&p, pad, label, role)?;
        match name {
            "ECS_ECX2-LMV" | "FOX_FXO-LC53" | "IDT_XLL7" | "IQD_IQXO-618" => {
                check(&p, "2", "NC", "no_connect")?;
                check(&p, "4", "OUT", "tri_state")?;
                check(&p, "5", "~{OUT}", "tri_state")?;
            }
            "IDT_8N4Q001" => {
                check(&p, "9", "SDATA", "input")?;
                check(&p, "6", "Q", "tri_state")?;
                check(&p, "7", "~{Q}", "tri_state")?;
            }
            "KYOCERA_KT7050A_TCXO" => {
                for n in ["1", "2", "3", "6", "7"] {
                    check(&p, n, "NC", "no_connect")?;
                }
                check(&p, "5", "OUT", "tri_state")?;
            }
            _ => {}
        }
    }
    Ok(())
}
