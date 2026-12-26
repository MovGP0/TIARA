use tiara_parts::Component;

#[test]
fn kicad_bluetooth_gps_and_cellular_modules_keep_package_wiring() -> Result<(), String> {
    super::check_libraries(
        [("RF_Bluetooth", 14), ("RF_GPS", 26), ("RF_GSM", 22)],
        check,
    )
}

fn floating_pads(name: &str) -> &'static [&'static str] {
    match name {
        "BM78SPPS5MC2" | "BM78SPPS5NC2" => &["8", "10", "28"],
        "Microchip_BM83" => &["25"],
        "RFD77101" => &["3", "5", "10"],
        "RN4871" => &["1"],
        "SPBTLE-RF" | "SPBTLE-RF0" => &["1", "2", "3"],
        "nRF8001" => &["15"],
        "NEO-M8M" => &["14", "15", "16", "17"],
        "NEO-M8P" => &["17"],
        "NEO-M8T" => &["16", "17"],
        n if n.starts_with("NEO-") => &["15", "16", "17"],
        "MAX-8C" | "MAX-8Q" | "MAX-M8C" | "MAX-M8Q" => &["15"],
        "MAX-M8W" => &["13"],
        "LEA-M8T" => &["9", "21", "22", "23"],
        "LEA-M8S" => &["5", "9", "21", "22", "23"],
        "MIA-M10Q" => &["C1", "C5", "D9", "E7", "G9", "J1", "J2", "J3", "J7"],
        "ZOE-M8G" | "ZOE-M8Q" => &["A6", "E9", "F1", "F4", "F9", "G5"],
        "ZED-F9P" => &[
            "8", "9", "10", "11", "13", "15", "16", "17", "18", "21", "22", "23", "24", "25", "28",
            "29", "30", "31", "35", "52", "54",
        ],
        "L70-R" => &["7", "15", "16", "17"],
        "L80-R" => &["7", "8", "9", "11"],
        "RXM-GPS-RM" | "RXM-GPS-FM" => &["1", "2", "6", "9", "10", "13", "14", "15", "16"],
        "SIM28ML" => &["5", "7", "15", "18"],
        "LEA-M8F" | "SIM7020E" | "SIM7020C" => &["20"],
        "SIM900" => &["2", "6", "23", "24"],
        _ => &[],
    }
}

fn active_low_pads(name: &str) -> &'static [&'static str] {
    match name {
        "NEO-M8T" => &["8"],
        n if n.starts_with("NEO-") => &["1", "8"],
        n if n.starts_with("MAX-") => &["9", "18"],
        "LEA-M8F" | "LEA-M8S" => &["10", "12"],
        "SAM-M8Q" => &["8", "18"],
        "ZED-F9P" => &["6", "49", "50"],
        "ZOE-M8G" | "ZOE-M8Q" => &["C4", "D3", "J6"],
        "MIA-M10Q" => &["C4", "C7"],
        "BL652" => &["7"],
        "BM78SPPS5MC2" | "BM78SPPS5NC2" => &["9", "21"],
        "BTM112" => &["8", "11", "13"],
        "BTM222" => &["16", "28", "30", "32"],
        "MOD-nRF8001" => &["3", "7", "10"],
        "Microchip_BM83" => &["43"],
        "RN42" | "RN42N" => &["5", "15", "16"],
        "LEA-M8T" | "RN4871" | "L80-R" => &["10"],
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
        _ => {
            check_gnss(component, name, style);
            super::cellular::check(component, name, style);
        }
    }
}

// These are coincident pads in the source package maps. Other supplies
// and externally strapped pads must remain individually routable.
pub(super) fn gnss_bonds(name: &str) -> Option<&'static [&'static [&'static str]]> {
    Some(match name {
        n if n.starts_with("NEO-") => &[&["10", "12", "13", "24"]],
        n if n.starts_with("MAX-") => &[&["1", "10", "12"]],
        n if n.starts_with("LEA-") => &[&["7", "13", "14", "15", "17"]],
        "SAM-M8Q" => &[&["1", "4", "5", "6", "10", "11", "15", "16", "20"]],
        "ZED-F9P" => &[
            &["1", "3", "12", "14", "32", "37", "41", "48", "55"],
            &["33", "34"],
        ],
        "ZOE-M8G" | "ZOE-M8Q" => &[
            &[
                "A1", "A3", "A5", "A7", "A8", "A9", "B9", "C7", "C9", "D6", "D9", "E7", "F7", "G3",
                "G6", "G7", "J3", "J9",
            ],
            &["J1", "J2"],
        ],
        "MIA-M10Q" => &[&[
            "A1", "A2", "A3", "A8", "A9", "B2", "B8", "C3", "C9", "E3", "E4", "E9", "F1", "F3",
            "F4", "G3", "G4", "G5", "G6", "H8", "J8", "J9",
        ]],
        _ => return None,
    })
}

fn check_gnss(component: &Component, name: &str, style: u16) {
    let pin = |number: &str, label: &str, role: &str| {
        let p = component
            .pins
            .iter()
            .find(|p| p.number == number && p.style == style)
            .unwrap_or_else(|| panic!("{name} pad {number}"));
        assert!(!p.hidden, "{name} pad {number}");
        assert_eq!(p.name, label, "{name} pad {number}");
        assert_eq!(p.electrical, role, "{name} pad {number}");
    };
    let description = component.field("Description");
    match name {
        "SAM-M8Q" => {
            pin("12", "SCL", "input");
            pin("19", "EXTINT0", "input");
            assert!(description.contains("patch antenna"));
        }
        "ZED-F9P" => {
            pin("42", "TXD/SPI_SDO", "output");
            pin("43", "RXD/SPI_SDI", "input");
            pin("46", "TX_READY", "output");
        }
        "MIA-M10Q" => {
            pin("A6", "EXTINT", "input");
            pin("D2", "RES/TO_E2", "passive");
            pin("E2", "RES/TO_D2", "passive");
            for n in ["F9", "G7"] {
                pin(n, "RES/0R_GND", "passive");
            }
        }
        "ZOE-M8Q" | "ZOE-M8G" => {
            pin("G9", "RES/H9_ONLY", "passive");
            pin("H9", "V_BCKP", "power_in");
            if name == "ZOE-M8Q" {
                pin("G1", "V_CORE", "power_in");
                pin("H1", "V_DCDC_OUT", "power_out");
            } else {
                pin("G1", "VCC", "power_in");
                pin("H1", "VCC", "power_in");
            }
        }
        n if n.starts_with("MAX-") => {
            if n == "MAX-M10S" {
                pin("7", "V_IO", "power_in");
                pin("15", "VIO_SEL", "input");
                pin("17", "SCL", "input");
                assert!(description.contains("VCC 1.76 to 3.6 V"));
            } else {
                pin("17", "SCL", "bidirectional");
            }
            if n == "MAX-M8W" {
                pin("15", "V_ANT", "power_in");
            } else {
                pin("13", "LNA_EN", "output");
            }
        }
        n if n.starts_with("NEO-") => {
            pin("19", "SCL/SPI_CLK", "bidirectional");
            if n == "NEO-M8M" {
                assert!(description.contains("VCC 1.65 to 3.6 V"));
            } else {
                pin("14", "LNA_EN", "output");
            }
            if n == "NEO-M9N" {
                pin("7", "V_USB", "power_in");
                pin("20", "TXD/SPI_SDO", "output");
                pin("21", "RXD/SPI_SDI", "input");
                assert!(description.contains("NEO-M9N"));
            }
        }
        n if n.starts_with("LEA-") => {
            pin("19", "V_ANT", "power_in");
            if n == "LEA-M8F" {
                pin("9", "REF_FREQ_OUT", "output");
                pin("23", "SCL_DAC", "bidirectional");
            }
        }
        _ => (),
    }
}
