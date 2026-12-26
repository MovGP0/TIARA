use tiara_parts::{Component, Terminal};

fn check_function(pin: &Terminal, label: &str, role: &str, present: bool) {
    let choice = pin.functions.iter().find(|f| f.name == label);
    assert_eq!(
        choice.map(|f| f.electrical.as_str()),
        present.then_some(role),
        "{} {label}",
        pin.name
    );
}

// ST DS13878 pin and alternate function tables distinguish TIM2 channel 1 from its external trigger.
// On MP15 both are available together, including on PA0 and PG8.
fn timer(pin: &Terminal, mp13: bool) {
    let channel = match pin.name.as_str() {
        "PA0" | "PA15" | "PG8" | "PA5" => true,
        "PD3" => mp13,
        _ => false,
    };
    let trigger = match pin.name.as_str() {
        "PA0" | "PA15" | "PG8" => !mp13,
        "PA5" => true,
        "PE2" | "PE15" | "PF13" => mp13,
        _ => false,
    };
    check_function(pin, "TIM2_CH1", "bidirectional", channel);
    check_function(pin, "TIM2_ETR", "input", trigger);
}

fn check_part(component: &Component, name: &str, style: u16) {
    let mp13 = name.starts_with("STM32MP13");
    let desc = component.field("Description");
    assert!(desc.contains("MPU"));
    assert_eq!(desc.contains("Cortex-M4"), !mp13);
    let mut gpio = 0;
    let mut dnu = 0;
    let mut straps = 0;
    for pin in component.pins.iter().filter(|p| p.style == style) {
        let signal = pin.name.as_str();
        let port = matches!(signal.as_bytes(), [b'P', b'A'..=b'Z', b'0'..=b'9', ..]);
        gpio += usize::from(port);
        timer(pin, mp13);
        check_function(pin, "EVENTOUT", "output", port && !mp13);
        check_function(
            pin,
            "MDIOS_MDC",
            "input",
            !mp13 && matches!(signal, "PA6" | "PB1" | "PC1" | "PH7"),
        );
        check_function(
            pin,
            "MDIOS_MDIO",
            "bidirectional",
            !mp13 && matches!(signal, "PA2" | "PA10" | "PB0" | "PH6"),
        );
        match signal {
            "DNU" => {
                dnu += 1;
                assert!(pin.hidden && pin.electrical == "no_connect");
            }
            "PI4/BOOT0" | "PI5/BOOT1" | "PI6/BOOT2" => {
                straps += 1;
                assert!(mp13);
                check_function(pin, &signal[4..], "input", true);
            }
            "BOOT0" | "BOOT1" | "BOOT2" => {
                straps += 1;
                assert!(!mp13 && pin.electrical == "input");
            }
            "PWR_CPU_ON" | "DDR_DQM0" | "DDR_A0" | "DDR_RESETN" | "JTDO/TRACESWO" => {
                assert_eq!(pin.electrical, "output");
            }
            "DDR_DQ0" | "DDR_DQS0P" | "NRST" => assert_eq!(pin.electrical, "bidirectional"),
            "PDR_ON" | "JTCK/SWCLK" | "NRST_CORE" => assert_eq!(pin.electrical, "input"),
            "VDD1V2_DSI_REG" | "VDDA1V1_REG" => assert_eq!(pin.electrical, "power_out"),
            "VDDA1V8_REG" => assert_eq!(pin.electrical, "passive"),
            _ => {}
        }
    }
    assert_eq!(straps, 3);
    assert_eq!(
        dnu,
        if mp13 || name.starts_with("STM32MP157") {
            0
        } else {
            6
        }
    );
    assert!(desc.contains(&format!("{gpio} GPIO")), "{name}");
    if mp13 {
        assert_eq!(gpio, 135);
    }
}

#[test]
fn kicad_stm32mp1_preserves_separate_ground_domains() -> Result<(), String> {
    super::check_libraries([("MCU_ST_STM32MP1", 84)], check_part)
}

#[test]
fn kicad_stm32mp1_selects_boot_timer_and_management_signals() -> Result<(), String> {
    super::check_functions(
        "MCU_ST_STM32MP1",
        &[
            (
                "STM32MP131AAEx",
                &[
                    ("U14", "BOOT0", "input"),
                    ("P12", "BOOT1", "input"),
                    ("R12", "BOOT2", "input"),
                    ("U3", "TIM2_CH1", "bidirectional"),
                    ("L1", "TIM2_ETR", "input"),
                ],
            ),
            (
                "STM32MP157CAAx",
                &[
                    ("AB2", "MDIOS_MDIO", "bidirectional"),
                    ("AB3", "MDIOS_MDC", "input"),
                    ("AA3", "TIM2_ETR", "input"),
                    ("W2", "EVENTOUT", "output"),
                ],
            ),
        ],
    )
}

// ST pin data for the seven package codes. MP157 breaks out separate DSI
// returns on the larger packages. Compare against these independent lists
// after wiring every pad, including the stacked invisible ground contacts.
pub(super) fn ground_bonds(name: &str) -> &'static [&'static [&'static str]] {
    let code = name.as_bytes()[12];
    if name.starts_with("STM32MP157") && code != b'D' {
        return display_bonds(code);
    }
    match code {
        b'G' => &[
            // VSS
            &[
                "A1", "A17", "B14", "B8", "C5", "D13", "E10", "E12", "E14", "E16", "E3", "E6",
                "E8", "F13", "F5", "H13", "H5", "J16", "K13", "K5", "L2", "M13", "M5", "N10",
                "N12", "N14", "N16", "N2", "N6", "N9", "P13", "P5", "R12", "T10", "U1", "U17",
            ],
        ],
        b'F' => &[
            // VSS
            &[
                "A1", "A21", "AA1", "AA21", "B12", "D16", "E11", "E16", "E5", "E6", "F17", "F18",
                "F21", "F5", "G12", "G14", "G8", "H15", "H7", "J10", "J12", "K10", "K11", "K12",
                "K13", "K21", "K9", "L10", "L12", "L15", "L17", "L5", "M1", "M10", "M11", "M12",
                "M13", "M7", "M9", "N11", "P15", "P7", "R11", "R14", "R8", "T1", "T17", "T21",
                "T5", "U11", "U13", "U16", "U5", "U6", "V16", "W16",
            ],
        ],
        b'E' => &[
            // VSS
            &[
                "A1", "A17", "C8", "D12", "D3", "E5", "F13", "F15", "G10", "G11", "G7", "G8", "G9",
                "H11", "H14", "H7", "J11", "J7", "J9", "K11", "K3", "K7", "L10", "L11", "L7", "L8",
                "L9", "M15", "N4", "P11", "R5", "R8", "U1", "U17",
            ],
        ],
        b'D' => &[
            // VSS
            &[
                "1A6", "1B8", "1C3", "1C5", "1C7", "1D2", "1D4", "1D6", "1E3", "1E5", "1E7", "1F4",
                "1F6", "1G2", "1G5", "1G7", "1H2", "1H3", "1H4", "1H6", "1H8", "1J5", "1J9", "A1",
                "A19", "A6", "C14", "D17", "F18", "F3", "G1", "G17", "K17", "K19", "N1", "N17",
                "R19", "U9", "W1", "W13", "W19", "W5",
            ],
        ],
        b'C' => &[
            // VSS
            &[
                "1A3", "1A5", "1A7", "1B2", "1B4", "1B6", "1B8", "1C1", "1C3", "1C5", "1C7", "1C9",
                "1D2", "1D4", "1D6", "1D8", "1E1", "1E3", "1E5", "1E7", "1E9", "1F2", "1F4", "1F6",
                "1F8", "1G3", "1G5", "1G7", "1G9", "1H4", "1H6", "1H8", "1J3", "1J5", "1J7", "A1",
                "A23", "AA12", "AA21", "AA5", "AA8", "AC1", "AC23", "C12", "C16", "C21", "C7",
                "D4", "F21", "H3", "K21", "P21", "P3", "V21", "W3",
            ],
        ],
        b'B' => &[
            // VSS
            &[
                "A1", "A19", "B2", "B6", "C12", "C13", "C14", "C15", "C16", "C17", "C3", "D1",
                "D4", "D5", "D8", "E10", "E12", "E14", "E16", "E2", "E4", "E5", "E6", "E8", "F11",
                "F15", "F5", "F7", "F9", "G10", "G12", "G14", "G2", "G4", "G6", "G8", "H11", "H13",
                "H15", "H5", "H7", "H9", "J10", "J12", "J14", "J3", "J6", "J8", "K11", "K13",
                "K15", "K2", "K5", "K7", "K9", "L10", "L12", "L14", "L6", "L8", "M11", "M13",
                "M15", "M5", "M7", "M9", "N10", "N12", "N14", "N6", "N8", "P11", "P13", "P15",
                "P7", "P9", "R10", "R12", "R14", "R16", "R2", "R6", "R8", "T4", "U17", "U3", "U6",
                "U8", "W1", "W19",
            ],
            // VSSA
            &["N4", "P5", "R5"],
            // VSS_USBHS
            &["U13", "U14", "V12", "V15"],
        ],
        b'A' => &[
            // VSS
            &[
                "A1", "A19", "A22", "AA18", "AA4", "AB1", "AB18", "AB22", "B19", "B2", "C11",
                "C14", "C15", "C16", "C17", "C18", "C19", "C20", "C3", "C8", "D4", "E19", "E5",
                "F16", "F20", "F6", "F7", "F8", "G10", "G12", "G14", "G17", "G4", "G6", "G8", "H7",
                "J11", "J13", "J17", "J20", "J9", "K10", "K12", "K14", "K3", "K7", "L11", "L13",
                "L17", "L19", "L20", "L9", "M10", "M12", "M14", "M7", "N11", "N13", "N17", "N9",
                "P10", "P12", "P14", "P20", "P3", "P7", "R17", "R8", "T11", "T19", "T7", "T9",
                "U13", "U15", "U17", "U20", "U7", "V16", "V18", "V19", "V5", "W17", "W19", "Y10",
                "Y18", "Y20", "Y3", "Y7",
            ],
            // VSSA
            &["R6", "T6", "U6"],
            // VSS_USBHS
            &["AA13", "AA16", "Y13", "Y14", "Y15"],
        ],
        _ => panic!("unknown MP1 package {name}"),
    }
}

fn display_bonds(code: u8) -> &'static [&'static [&'static str]] {
    match code {
        b'C' => &[
            // VSS
            &[
                "1A3", "1A5", "1A7", "1B2", "1B4", "1B6", "1B8", "1C1", "1C3", "1C5", "1C7", "1C9",
                "1D2", "1D4", "1D6", "1D8", "1E1", "1E3", "1E5", "1E7", "1E9", "1F2", "1F4", "1F6",
                "1F8", "1G3", "1G5", "1G7", "1G9", "1H4", "1H6", "1H8", "1J3", "1J5", "1J7", "A1",
                "A23", "AA12", "AA21", "AA5", "AA8", "AC1", "AC23", "C12", "C21", "C7", "D4",
                "F21", "H3", "K21", "P21", "P3", "V21", "W3",
            ],
        ],
        b'B' => &[
            // VSS
            &[
                "A1", "A19", "B2", "B6", "C17", "C3", "D1", "D4", "D5", "D8", "E10", "E12", "E14",
                "E16", "E2", "E4", "E5", "E6", "E8", "F11", "F15", "F5", "F7", "F9", "G10", "G12",
                "G14", "G2", "G4", "G6", "G8", "H11", "H13", "H15", "H5", "H7", "H9", "J10", "J12",
                "J14", "J3", "J6", "J8", "K11", "K13", "K15", "K2", "K5", "K7", "K9", "L10", "L12",
                "L14", "L6", "L8", "M11", "M13", "M15", "M5", "M7", "M9", "N10", "N12", "N14",
                "N6", "N8", "P11", "P13", "P15", "P7", "P9", "R10", "R12", "R14", "R16", "R2",
                "R6", "R8", "T4", "U17", "U3", "U6", "U8", "W1", "W19",
            ],
            // VSSA
            &["N4", "P5", "R5"],
            // VSS_DSI
            &["C12", "C13", "C14", "C15", "C16"],
            // VSS_USBHS
            &["U13", "U14", "V12", "V15"],
        ],
        b'A' => &[
            // VSS
            &[
                "A1", "A19", "A22", "AA18", "AA4", "AB1", "AB18", "AB22", "B19", "B2", "C11",
                "C19", "C20", "C3", "C8", "D4", "E19", "E5", "F16", "F20", "F6", "F7", "F8", "G10",
                "G12", "G14", "G17", "G4", "G6", "G8", "H7", "J11", "J13", "J17", "J20", "J9",
                "K10", "K12", "K14", "K3", "K7", "L11", "L13", "L17", "L19", "L20", "L9", "M10",
                "M12", "M14", "M7", "N11", "N13", "N17", "N9", "P10", "P12", "P14", "P20", "P3",
                "P7", "R17", "R8", "T11", "T19", "T7", "T9", "U13", "U15", "U17", "U20", "U7",
                "V16", "V18", "V19", "V5", "W17", "W19", "Y10", "Y18", "Y20", "Y3", "Y7",
            ],
            // VSSA
            &["R6", "T6", "U6"],
            // VSS_DSI
            &["C14", "C15", "C16", "C17", "C18"],
            // VSS_USBHS
            &["AA13", "AA16", "Y13", "Y14", "Y15"],
        ],
        _ => panic!("unexpected MP157 display package {code}"),
    }
}
