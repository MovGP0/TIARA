use tiara_parts::Component;

#[test]
fn kicad_rf_mixers_and_contactless_parts_keep_package_wiring() -> Result<(), String> {
    super::check_libraries([("RF_Mixer", 8), ("RF_NFC", 9), ("RF_RFID", 2)], check)
}

fn collector_pads(name: &str) -> &'static [&'static str] {
    match name {
        "AD831AP" => &["2", "20"],
        "ADL5801" => &["20", "21"],
        "ADL5802" => &["3", "4", "15", "16"],
        "LT5560" => &["5", "6"],
        "HTRC11001T" => &["10"],
        _ => &[],
    }
}

fn check(component: &Component, name: &str, style: u16) {
    let pad = |number: &str| {
        component
            .pins
            .iter()
            .find(|p| p.number == number && p.style == style)
            .unwrap_or_else(|| panic!("{name} pad {number}"))
    };
    let role = |number: &str, expected: &str| {
        let p = pad(number);
        assert_eq!(p.electrical, expected, "{name} pad {number}");
        if expected == "no_connect" {
            assert!(p.hidden, "{name} pad {number}");
        }
    };
    for n in collector_pads(name) {
        role(n, "open_collector");
    }
    match name {
        "AD831AP" => {
            role("14", "input");
            role("17", "input");
        }
        "ADE-6" | "ADEX-10" => {
            for n in ["2", "3", "6"] {
                role(n, "passive");
            }
        }
        "ADL5801" => {
            assert!(component.field("Footprint").is_empty());
            assert_eq!(pad("9").shape, "inverted");
            role("22", "no_connect");
        }
        "ADL5802" => assert_eq!(pad("7").shape, "inverted"),
        "HMC213A" => role("4", "no_connect"),
        "HMC213B" => {
            role("4", "passive");
            assert_eq!(pad("4").name, "NIC");
            assert!(!pad("4").hidden);
        }
        "HTRC11001T" => role("11", "no_connect"),
        "PN5120A0HN1" => {
            assert_eq!(pad("6").shape, "inverted");
            role("9", "power_in");
            role("16", "power_out");
        }
        "PN5321A3HN_C1xx" => {
            for n in ["16", "17", "18"] {
                role(n, "input");
            }
            for n in ["20", "21", "22"] {
                role(n, "no_connect");
            }
            for n in ["26", "38"] {
                assert_eq!(pad(n).shape, "inverted");
            }
            for n in ["37", "39"] {
                role(n, "power_out");
            }
        }
        "ST25R3911B-AQF" | "ST25R3911B-AQW" => {
            for n in ["5", "22", "23", "25"] {
                role(n, "input");
            }
            for n in ["13", "14", "15", "16", "17", "18", "19", "20", "24"] {
                role(n, "bidirectional");
            }
            role("29", "tri_state");
            assert_eq!(pad("32").shape, "inverted");
            assert_eq!(pad("33").name, "VSS");
            // Connect the exposed pad to VSS on the board.
            assert_ne!(pad("21").position_nm, pad("33").position_nm);
        }
        "ST25DV04K-IER8C3" | "ST25DV16K-IER8C3" | "ST25DV64K-IER8C3" => {
            role("1", "power_out");
            role("7", "open_collector");
            role("9", "no_connect");
            let legacy = name != "ST25DV04K-IER8C3";
            assert_eq!(
                component
                    .field("Description")
                    .contains("unsupported ordering code"),
                legacy
            );
            assert_eq!(component.field("Footprint").is_empty(), legacy);
        }
        "ST25DV04K-JFR6D3" | "ST25DV16K-JFR6D3" | "ST25DV64K-JFR6D3" => {
            role("3", "power_out");
            role("10", "power_in");
            role("11", "output");
            for n in ["2", "9", "13"] {
                role(n, "no_connect");
            }
        }
        _ => (),
    }
}
