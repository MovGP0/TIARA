use tiara_parts::Component;

// The isolated SiPM balls share a board plane for heat dissipation.
// Keep the plane independent of the cathode, anode and fast output.
pub(super) fn bonds(name: &str) -> Option<&'static [&'static [&'static str]]> {
    Some(match name {
        "KPS-3227" => &[&["1", "3"], &["2", "4"]],
        "D_SiPM_OnSemi_MicroFJ-300xx" => &[&["A1", "C3"], &["A2", "A3", "C1", "C2"]],
        "D_SiPM_OnSemi_MicroFJ-60035" => &[
            &["A1", "F6"],
            &["C1", "D1"],
            &["C6", "D6"],
            &[
                "A2", "A3", "A4", "A5", "A6", "B1", "B2", "B3", "B4", "B5", "B6", "C2", "C3", "C4",
                "C5", "D2", "D3", "D4", "D5", "E1", "E2", "E3", "E4", "E5", "E6", "F1", "F2", "F3",
                "F4", "F5",
            ],
        ],
        _ => return None,
    })
}

#[test]
fn kicad_optical_sensors_keep_diode_polarity_and_package_connections() -> Result<(), String> {
    super::check_libraries([("Sensor_Optical", 75)], check)
}

fn check(component: &Component, name: &str, style: u16) {
    let pad = |number: &str| {
        component
            .pins
            .iter()
            .find(|p| p.number == number && p.style == style)
            .unwrap_or_else(|| panic!("{name} pad {number}"))
    };
    let check_pin = |n: &str, label: &str, role: &str| {
        let p = pad(n);
        assert_eq!(p.name, label, "{name} pad {n}");
        assert_eq!(p.electrical, role, "{name} pad {n}");
    };
    let fp = component.field("Footprint");

    assert_eq!(
        fp.is_empty(),
        matches!(name, "PMTx08Dyn" | "PMTx08Dyn_Shld" | "Flir_LEPTON"),
        "{name}"
    );
    match name {
        "SFH2400" => {
            check_pin("1", "K", "passive");
            check_pin("2", "NC", "no_connect");
            assert!(pad("2").hidden);
            check_pin("3", "A", "passive");
            assert!(!pad("3").hidden);
        }
        "SFH216" | "BPW21" | "BPX61" | "S13360-3025CS" | "S13360-3050CS" | "S13360-3075CS" => {
            check_pin("1", "A", "passive");
            check_pin("2", "K", "passive");
        }
        "SFH2701" | "BPX65" | "BPW34" => {
            check_pin("1", "K", "passive");
            check_pin("2", "A", "passive");
        }
        "S5971" | "S5972" | "S5973" => {
            check_pin("1", "K", "passive");
            check_pin("2", "CASE", "passive");
            check_pin("3", "A", "passive");
        }
        "KPS-5130" => {
            for (n, role) in [("1", "AR"), ("2", "AG"), ("3", "AB"), ("4", "K")] {
                check_pin(n, role, "passive");
            }
        }
        "SFH3201" => {
            check_pin("3", "E", "passive");
            check_pin("4", "C", "passive");
            for n in ["1", "2", "5", "6"] {
                check_pin(n, "NC", "no_connect");
            }
        }
        "D_SiPM_OnSemi_MicroFJ-300xx" | "D_SiPM_OnSemi_MicroFJ-60035" => {
            let small = name.ends_with("300xx");
            check_pin("A1", "K", "passive");
            check_pin(if small { "B1" } else { "C1" }, "A", "passive");
            check_pin(if small { "B3" } else { "C6" }, "FAST", "passive");
            check_pin("A2", "THERM", "passive");
            assert!(!pad("A2").hidden);
        }
        _ => check_instrument(component, name, style),
    }
}

fn check_instrument(component: &Component, name: &str, style: u16) {
    let pad = |number: &str| {
        component
            .pins
            .iter()
            .find(|p| p.number == number && p.style == style)
            .unwrap_or_else(|| panic!("{name} pad {number}"))
    };
    let check_pin = |n: &str, label: &str, role: &str| {
        let p = pad(n);
        assert_eq!(p.name, label, "{name} pad {n}");
        assert_eq!(p.electrical, role, "{name} pad {n}");
    };
    match name {
        "Flir_LEPTON" => {
            check_pin("21", "SCL", "input");
            check_pin("22", "SDA", "bidirectional");
            check_pin("24", "~{RESET}", "input");
            for n in ["17", "28", "29", "31", "32"] {
                assert!(pad(n).hidden);
                assert_eq!(pad(n).electrical, "no_connect");
            }
        }
        "AS7261" | "AS7262" | "AS7263" | "AS72651" => {
            check_pin("3", "SCK", "output");
            check_pin("13", "~{INT}", "output");
            check_pin("15", "LED_DRV", "open_collector");
            if name == "AS72651" {
                check_pin("9", "SCL_M", "output");
            } else {
                check_pin("6", "~{CS_EE}", "output");
                check_pin("7", "~{CS_SD}", "output");
            }
        }
        "APDS-9306" => {
            check_pin("1", "GND", "power_in");
            check_pin("7", "INT", "open_collector");
        }
        "APDS-9306-065" => {
            check_pin("6", "GND", "power_in");
            check_pin("4", "INT", "open_collector");
        }
        "C12880MA" => {
            check_pin("5", "CASE", "passive");
            check_pin("8", "NC", "no_connect");
        }
        "PMTx08Dyn" | "PMTx08Dyn_Shld" => {
            for n in 1..=8 {
                check_pin(&format!("Dy{n}"), &format!("DY{n}"), "passive");
            }
            if name.ends_with("Shld") {
                check_pin("E", "ES", "passive");
                check_pin("M", "MS", "passive");
            }
        }
        _ => {}
    }
}

#[test]
fn kicad_optical_serial_and_trigger_choices_survive_placement() -> Result<(), String> {
    super::check_functions(
        "Sensor_Optical",
        &[
            ("AS7262", &[("11", "RX", "input"), ("12", "TX", "output")]),
            ("AS72651", &[("11", "RX", "input"), ("12", "TX", "output")]),
            ("AS7343xDLG", &[("6", "SYNC", "input")]),
            ("Flir_LEPTON", &[("2", "VSYNC", "output")]),
            ("LTR-303ALS-01", &[("5", "INT", "open_collector")]),
            ("NOA1305", &[("5", "~{INT}", "open_collector")]),
        ],
    )
}
