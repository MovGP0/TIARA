use tiara_parts::Component;

pub(super) fn bonds(name: &str) -> Option<&'static [&'static [&'static str]]> {
    Some(match name {
        "AST50147-xx" => &[
            &["1", "2"],
            &[
                "3", "5", "7", "9", "11", "13", "23", "25", "27", "29", "31", "33", "36",
            ],
            &["15", "16", "18", "19"],
        ],
        "ATSAMR21G18-MR210UA_NoRFPads" => &[&["1", "2", "12", "29", "41", "42"], &["3", "4"]],
        "AX-SIP-SFEU" | "AX-SIP-SFEU-API" => {
            &[&["1", "2", "4", "6", "26", "39", "40", "41", "42", "43", "44"]]
        }
        "D52MxxM8" => &[&["A2", "A3", "A4", "A5", "A6"], &["B5", "B6", "C5", "C6"]],
        "DWM1000" | "DWM3000" => &[&["8", "16", "21", "23", "24"]],
        "DWM1001" => &[&["1", "11", "24", "34"]],
        "E73-2G4M04S-52810" | "E73-2G4M04S-52832" => &[&["0", "1", "2", "15", "42", "43"]],
        "Jadak_Thingmagic_M6e-Nano" => &[
            &[
                "1", "2", "3", "4", "5", "6", "7", "8", "9", "18", "19", "29", "30", "31", "32",
                "33", "34", "35", "36", "37", "38", "40", "41",
            ],
            &["16", "17"],
        ],
        "MDBT42Q-512K" => &[&["1", "12", "24", "39"]],
        n if n.starts_with("MDBT50Q-") => &[&["1", "2", "15", "33", "55"]],
        "STM32WB5MMG" => &[&["5", "31", "57", "60", "84", "86"]],
        _ => return None,
    })
}

pub(super) fn check(component: &Component, name: &str, style: u16) {
    let pad = |number: &str| {
        component
            .pins
            .iter()
            .find(|p| p.number == number && p.style == style)
            .unwrap_or_else(|| panic!("{name} pad {number}"))
    };
    let desc = component.field("Description");
    match name {
        "AST50147-xx" => assert_eq!(pad("14").shape, "clock"),
        "ATSAMR21G18-MR210UA_NoRFPads" => {
            assert_eq!(pad("19").name, "PA24/USB_DM");
            assert_eq!(pad("20").name, "PA25/USB_DP");
            assert_eq!(
                component.pins.iter().filter(|p| p.style == style).count(),
                42
            );
        }
        "AX-SIP-SFEU" => assert_eq!(pad("24").electrical, "no_connect"),
        "AX-SIP-SFEU-API" => assert_eq!(pad("24").name, "DBG_EN"),
        "D52MxxM8" => assert_eq!(pad("E6").name, "P021/~{RESET}"),
        "DWM1000" | "DWM3000" => {
            let newer = name == "DWM3000";
            assert_eq!(pad("4").name.contains("SYNC"), newer);
            assert_eq!(pad("5").name, if newer { "VDD1" } else { "VDDAON" });
            assert!(pad("9").name.ends_with("SPIPHA"));
            assert_eq!(pad("17").shape, "inverted");
            assert_eq!(pad("19").electrical, "tri_state");
        }
        "DWM1001" => {
            assert_eq!(pad("26").electrical, "tri_state");
            assert_eq!(pad("27").electrical, "input");
            assert_eq!(pad("32").shape, "inverted");
        }
        "E18-MS1-PCB" => assert_eq!(pad("24").shape, "inverted"),
        "E73-2G4M04S-52810" | "E73-2G4M04S-52832" => {
            for n in ["24", "25"] {
                assert_eq!(pad(n).name.contains("NFC"), name.ends_with("832"));
            }
        }
        "Jadak_Thingmagic_M6e-Nano" => {
            assert_eq!(pad("10").electrical, "power_out");
            assert_eq!(pad("39").electrical, "passive");
        }
        "MDBT42Q-512K" => assert!(!desc.contains("802.15.4")),
        n if n.starts_with("MDBT50Q-") => {
            let small = n.ends_with("512K");
            assert_eq!(pad("42").name, if small { "NC" } else { "P0.19" });
            assert_eq!(pad("42").hidden, small);
            assert_eq!(
                pad("31").electrical,
                if small { "no_connect" } else { "power_out" }
            );
            assert_eq!(desc.contains("U.FL"), n.contains("-U"));
            assert_eq!(desc.contains("PCB antenna"), n.contains("-P"));
            assert_eq!(
                pad("9")
                    .functions
                    .iter()
                    .filter(|f| f.name == "AIN1")
                    .count(),
                1
            );
        }
        "Particle_P1" => assert_eq!(pad("20").electrical, "output"),
        "STM32WB5MMG" => {
            assert_eq!(pad("4").name, "VREF+");
            assert_eq!(pad("4").electrical, "power_in");
            assert_eq!(pad("10").shape, "inverted");
            for n in ["58", "59"] {
                assert!(pad(n).name.ends_with("/GND"));
                assert_eq!(pad(n).electrical, "power_in");
            }
            assert_eq!(pad("85").electrical, "no_connect");
        }
        "TD1205" => assert_eq!(pad("6").electrical, "output"),
        "TD1208" => {
            assert_eq!(pad("3").electrical, "no_connect");
            assert!(!pad("3").hidden);
            assert_eq!(pad("19").electrical, "input");
        }
        "TR-72DA" | "TR-72DAT" => assert!(desc.contains("GFSK")),
        _ => (),
    }
}

#[test]
fn kicad_rf_variant_and_interface_choices_survive_wiring_and_reload() -> Result<(), String> {
    super::check_rf_functions(&[
        (
            "STM32WB5MMG",
            &[
                ("43", "NC/REV_Y", "no_connect"),
                ("44", "NC/REV_Y", "no_connect"),
            ],
        ),
        (
            "ATSAMR21G18-MR210UA_NoRFPads",
            &[
                ("7", "Client_MISO", "output"),
                ("8", "Client_MOSI", "input"),
            ],
        ),
        ("D52MxxM8", &[("F2", "AIN7", "input")]),
        ("E73-2G4M04S-52810", &[("8", "AIN4", "input")]),
        ("AX-SIP-SFEU-API", &[("35", "ADC", "input")]),
        (
            "MDBT50Q-U512K",
            &[("9", "AIN1", "input"), ("23", "TRACECLK", "output")],
        ),
        (
            "Particle_P1",
            &[("33", "MCO1", "output"), ("61", "USB_D+", "bidirectional")],
        ),
        (
            "TD1205",
            &[("6", "ADC", "input"), ("9", "GPIO", "bidirectional")],
        ),
        (
            "TD1208",
            &[("15", "DAC_OUT0", "output"), ("20", "ADC_IN6", "input")],
        ),
        (
            "TR-72DAT",
            &[("C2", "VOUT/S1", "power_out"), ("C8", "RX", "input")],
        ),
    ])
}
