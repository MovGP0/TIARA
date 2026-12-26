use tiara_parts::Component;

#[test]
fn kicad_bluetooth_gps_and_cellular_modules_keep_package_wiring() -> Result<(), String> {
    super::check_libraries([("RF_Bluetooth", 14), ("RF_GPS", 5), ("RF_GSM", 4)], check)
}

fn floating_pads(name: &str) -> &'static [&'static str] {
    match name {
        "BM78SPPS5MC2" | "BM78SPPS5NC2" => &["8", "10", "28"],
        "Microchip_BM83" => &["25"],
        "RFD77101" => &["3", "5", "10"],
        "RN4871" => &["1"],
        "SPBTLE-RF" | "SPBTLE-RF0" => &["1", "2", "3"],
        "nRF8001" => &["15"],
        "L70-R" => &["7", "15", "16", "17"],
        "L80-R" => &["7", "8", "9", "11"],
        "RXM-GPS-RM" | "RXM-GPS-FM" => &["1", "2", "6", "9", "10", "13", "14", "15", "16"],
        "SIM28ML" => &["5", "7", "15", "18"],
        "SIM7020E" | "SIM7020C" => &["20"],
        "SIM900" => &["2", "6", "23", "24"],
        _ => &[],
    }
}

fn active_low_pads(name: &str) -> &'static [&'static str] {
    match name {
        "BL652" => &["7"],
        "BM78SPPS5MC2" | "BM78SPPS5NC2" => &["9", "21"],
        "BTM112" => &["8", "11", "13"],
        "BTM222" => &["16", "28", "30", "32"],
        "MOD-nRF8001" => &["3", "7", "10"],
        "Microchip_BM83" => &["43"],
        "RN42" | "RN42N" => &["5", "15", "16"],
        "RN4871" | "L80-R" => &["10"],
        "SPBTLE-RF" | "SPBTLE-RF0" => &["10", "11"],
        "nRF8001" => &["12", "16", "19"],
        "SIM7020E" | "SIM7020C" => &["28", "39"],
        "SIM800C" => &["39"],
        "SIM900" => &["1", "16"],
        "RXM-GPS-RM" | "RXM-GPS-FM" => &["8"],
        "L70-R" | "SIM28ML" => &["9"],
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
    for n in active_low_pads(name) {
        assert_eq!(pad(n).shape, "inverted", "{name} pad {n}");
    }
    for n in floating_pads(name) {
        role(n, "no_connect");
        assert!(pad(n).hidden, "{name} pad {n}");
    }
    match name {
        "BL652" => {
            role("7", "input");
            role("6", "input");
        }
        "BM78SPPS5MC2" | "BM78SPPS5NC2" => {
            assert_eq!(component.field("Footprint"), "RF_Module:BM78SPPS5xC2");
            role("6", "power_out");
            role("7", "power_in");
        }
        "BTM112" => {
            assert_eq!(pad("6").shape, "line");
            role("4", "bidirectional");
        }
        "Microchip_BM83" => {
            for n in ["18", "19"] {
                role(n, "input");
            }
            for n in ["32", "34"] {
                role(n, "open_collector");
            }
            role("15", "power_out");
        }
        "RFD77101" => assert!(pad("25").name.contains("AIN1")),
        "RN42" | "RN42N" => {
            role("36", "passive");
            if name == "RN42N" {
                assert_eq!(pad("26").name, "RF_PAD");
            }
        }
        "RN4871" => {
            role("15", "output");
        }
        "nRF8001" => {
            for n in ["2", "3", "20", "32"] {
                role(n, "power_out");
            }

            role("12", "input");
            role("16", "output");
            assert_eq!(pad("33").name, "VSS");
        }
        "L70-R" => {
            role("18", "passive");
            role("13", "output");
        }
        "L80-R" => role("6", "output"),
        "RXM-GPS-RM" | "RXM-GPS-FM" => {
            assert_eq!(pad("7").name, "LCKIND");
            assert_eq!(pad("17").name, "VOUT");
            role("7", "output");
            role("17", "power_out");
            assert!(!pad("7").hidden && !pad("17").hidden);
        }
        "SIM28ML" => {
            role("13", "power_out");
            role("14", "power_out");
        }
        "SIM7020E" | "SIM7020C" | "SIM800C" => {
            assert_eq!(component.field("Footprint"), "RF_GSM:SIMCom_SIM800C");
            if name == "SIM800C" {
                role("28", "passive");
            } else {
                role("9", "power_out");
            }
        }
        "SIM900" => {
            role("26", "passive");
        }
        _ => (),
    }
}
