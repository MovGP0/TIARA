use tiara_parts::Component;

#[test]
fn kicad_wireless_receivers_and_transceivers_keep_package_wiring() -> Result<(), String> {
    super::check_libraries([("RF_AM_FM", 13), ("RF_WiFi", 2), ("RF_ZigBee", 8)], check)
}

fn floating_pads(name: &str) -> &'static [&'static str] {
    match name {
        "Si4362" => &["4", "5", "7"],
        "HF-A11-SMT" => &["12", "13"],
        "USR-C322" => &["6", "7", "8", "9", "10", "16", "39", "40", "42", "43"],
        "CC2520" => &["15", "18", "21"],
        "TWE-L-WX" | "MW-R-WX" => &["29"],
        "XBee_SMT" => &["9", "18", "19", "20", "21", "23", "34", "37"],
        _ if name.starts_with("Si47") => &["6", "7"],
        _ if name.starts_with("ZETA-") => &["6"],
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
    let role = |n: &str, expected: &str| assert_eq!(pad(n).electrical, expected, "{name} pad {n}");
    let inverted = |n: &str| assert_eq!(pad(n).shape, "inverted", "{name} pad {n}");
    for n in floating_pads(name) {
        role(n, "no_connect");
        assert!(pad(n).hidden, "{name} pad {n}");
    }
    if matches!(name, "Si4362" | "CC2520") {
        assert!(component.field("Footprint").is_empty());
    }
    match name {
        "MCS3142" => {
            role("7", "passive");
            role("11", "power_in");
            assert!(pad("7").hidden && !pad("11").hidden);
            inverted("16");
        }
        "SA605D" | "SA605DK" | "SA636DK" => {
            for n in ["2", "12", "13", "17", "19"] {
                role(n, "passive");
            }
            role(if name == "SA636DK" { "5" } else { "6" }, "power_in");
        }
        "Si4362" => {
            inverted("11");
            inverted("15");
            role("21", "power_in");
        }
        _ if name.starts_with("Si47") => {
            for n in ["10", "11"] {
                role(n, "passive");
                assert_eq!(pad(n).name, "GND");
                assert!(pad(n).hidden);
            }
            inverted("15");
            inverted("16");
        }
        _ if name.starts_with("ZETA-") => {
            inverted("5");
            inverted("12");
        }
        "HF-A11-SMT" => {
            for n in ["4", "5", "6", "7", "25"] {
                role(n, "bidirectional");
            }
            for n in ["8", "9"] {
                role(n, "output");
            }
            for n in ["10", "11"] {
                role(n, "input");
            }
            role("23", "power_out");
        }
        "USR-C322" => {
            role("5", "input");
            inverted("22");
            inverted("23");
        }
        "AT86RF233-Z" => {
            for n in ["13", "29"] {
                role(n, "power_out");
            }
            role("20", "tri_state");
            assert_eq!(pad("33").name, "AVSS");
        }
        "CC2520" => {
            role("1", "bidirectional");
            for n in ["17", "19"] {
                role(n, "bidirectional");
            }
            role("27", "power_out");
            assert_eq!(pad("29").name, "AGND");
        }
        "MC13192" => {
            for n in ["3", "4", "31"] {
                role(n, "power_in");
            }
            assert_eq!(["3", "4"].map(|n| pad(n).name.as_str()), ["GND"; 2]);
            for n in ["12", "14", "19", "20"] {
                inverted(n);
            }
            role("20", "open_collector");
            assert_eq!(pad("22").name, "VDDINT");
        }
        "TWE-L-DP-W" | "MW-R-DP-W" => assert_eq!(pad("22").name, "ADC1/AI1"),
        "TWE-L-WX" | "MW-R-WX" => assert_eq!(pad("22").name, "ADC2/AI3"),
        "XBee_SMT" => {
            inverted("6");
            role("6", "bidirectional");
            role("17", "tri_state");
        }
        _ => (),
    }
}
