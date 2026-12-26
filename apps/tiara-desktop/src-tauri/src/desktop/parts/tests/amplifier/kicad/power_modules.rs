use tiara_parts::Component;

const LIB: &str = "Transistor_Power_Module";

// Only stacked external power terminals share a wire endpoint. Gate returns
// stay independently routable even when bonded to a rail inside the module.
pub(super) fn bonds(name: &str) -> Option<&'static [&'static [&'static str]]> {
    Some(match name {
        "FS75R07N2E4" | "MG1225H-XN2MM" | "MG1250H-XN2MM" => &[
            &["13", "14", "27", "28"],
            &["15", "16", "25", "26"],
            &["19", "20"],
            &["21", "22"],
            &["23", "24"],
        ],
        "MG1275W-XN2MM" | "MG12100W-XN2MM" => &[
            &["13", "14", "15", "33", "34", "35"],
            &["16", "17", "18", "30", "31", "32"],
            &["21", "22", "23"],
            &["24", "25", "26"],
            &["27", "28", "29"],
        ],
        _ if name.starts_with("STGIPS") => &[&["19", "22", "25"]],
        _ => return None,
    })
}

#[test]
fn kicad_power_modules_keep_gate_returns_and_power_contacts() -> Result<(), String> {
    super::check_libraries([(LIB, 35)], check)
}

#[test]
fn kicad_power_modules_select_shutdown_and_open_drain_fault() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            ("STGIPS10C60-H", &[("15", "~{SD}", "input")]),
            ("STGIPS10C60-H", &[("15", "OD", "open_collector")]),
            ("STGIPS14K60", &[("15", "~{SD}", "input")]),
            ("STGIPS14K60", &[("15", "OD", "open_collector")]),
            ("STGIPS20K60", &[("15", "~{SD}", "input")]),
            ("STGIPS20K60", &[("15", "OD", "open_collector")]),
        ],
    )
}

fn check(component: &Component, name: &str, style: u16) {
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    let pin = |n: &str| {
        pins.iter()
            .find(|p| p.number == n)
            .unwrap_or_else(|| panic!("{name} pad {n}"))
    };
    let verify = |n: &str, label: &str, role: &str| {
        let p = pin(n);
        assert_eq!(p.name, label, "{name} pad {n}");
        assert_eq!(p.electrical, role, "{name} pad {n}");
        assert!(!p.hidden, "{name} pad {n}");
    };
    if name.starts_with("STGIPS") {
        assert_eq!(pins.len(), 25);
        let positive = matches!(name, "STGIPS10C60-H" | "STGIPS10K60A" | "STGIPS10K60A2");
        for (phase, out, boot, lo, hi) in [
            ("U", "1", "2", "3", "4"),
            ("V", "6", "7", "9", "10"),
            ("W", "11", "12", "13", "14"),
        ] {
            verify(out, &format!("OUT{phase}"), "passive");
            verify(boot, &format!("VBOOT{phase}"), "power_in");
            let low = if positive {
                format!("LIN{phase}")
            } else {
                format!("~{{LIN{phase}}}")
            };
            verify(lo, &low, "input");
            verify(hi, &format!("HIN{phase}"), "input");
        }
        match name {
            "STGIPS10K60A" | "STGIPS10K60A2" => {
                verify("15", "T1", "passive");
                verify("16", "T2", "passive");
            }
            "STGIPS10K60T" | "STGIPS14K60T" => {
                verify("15", "~{SD}", "input");
                verify("16", "T1", "passive");
            }
            _ => {
                verify("15", "~{SD}/OD", "bidirectional");
                verify("16", "CIN", "input");
            }
        }
        if name == "STGIPS20K60" {
            assert!(component.field("Description").contains("18 A"));
        }
    } else if name.ends_with("-XBN2MM") {
        assert_eq!(pins.len(), 24);
        for (a, b) in [
            ("21", "P"),
            ("22", "P1"),
            ("23", "N"),
            ("24", "N1"),
            ("19", "U_AUX"),
            ("17", "V_AUX"),
            ("15", "W_AUX"),
            ("10", "N1_AUX"),
        ] {
            verify(a, b, "passive");
        }
        verify("14", "GB", "input");
    } else if bonds(name).is_some() {
        for (index, (gate, emitter)) in [
            ("1", "2"),
            ("3", "4"),
            ("5", "6"),
            ("7", "8"),
            ("9", "10"),
            ("11", "12"),
        ]
        .into_iter()
        .enumerate()
        {
            verify(gate, &format!("G{}", index + 1), "input");
            verify(emitter, &format!("E{}", index + 1), "passive");
        }
        let wide = name.contains("W-XN2MM");
        assert_eq!(pins.len(), if wide { 35 } else { 28 });
        verify(if wide { "27" } else { "23" }, "U", "passive");
        verify(if wide { "21" } else { "19" }, "W", "passive");
    } else {
        let bridge = name.starts_with("A2C") || name.starts_with("FP");
        assert_eq!(pins.len(), if bridge { 23 } else { 15 });
        for n in ["EU", "EV", "EW", "U", "V", "W", "T1", "T2", "P"] {
            verify(n, n, "passive");
        }
        for n in ["G1", "G2", "G3", "G4", "G5", "G6"] {
            verify(n, n, "input");
        }
        if bridge {
            verify("GB", "GB", "input");
            for n in ["L1", "L2", "L3", "P1", "N", "NB", "B"] {
                verify(n, n, "passive");
            }
        }
    }
}
