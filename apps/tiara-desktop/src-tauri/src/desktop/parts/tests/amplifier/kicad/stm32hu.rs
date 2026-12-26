use tiara_parts::{Component, Terminal};

fn check_pad(pins: &[&Terminal], id: &str, signal: &str, kind: &str) {
    let Some(p) = pins.iter().find(|p| p.number == id) else {
        panic!("missing pad {id}")
    };
    assert_eq!(p.name, signal, "pad {id}");
    assert_eq!(p.electrical, kind, "pad {id}");
    assert!(!p.hidden);
}

fn check_part(component: &Component, name: &str, style: u16) {
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    let desc = component.field("Description");
    let gpios = pins.iter().filter(|p| p.name.starts_with('P')).count();
    assert!(desc.contains(&format!("{gpios} GPIO")), "{name} {gpios}");
    let has = |target: &str| {
        pins.iter()
            .any(|p| p.functions.iter().any(|f| f.name.starts_with(target)))
    };
    for p in &pins {
        let alt = |signal: &str, kind: &str| {
            p.functions
                .iter()
                .any(|f| f.name == signal && f.electrical == kind)
        };
        assert_eq!(
            alt("EVENTOUT", "output"),
            p.name.starts_with('P'),
            "{name} {}",
            p.number
        );
        if !name.starts_with("STM32H5") {
            assert_eq!(alt("BOOT0", "input"), p.name == "PH3", "{name}");
        }
        if matches!(name, "STM32U599BJYxQ" | "STM32U5A9BJYxQ") {
            match p.number.as_str() {
                "P19" => assert!(!p.functions.iter().any(|f| f.name == "DAC1_EXTI9")),
                "D9" => assert!(alt("DAC1_EXTI9", "input")),
                _ => {}
            }
        }
        if p.name == "VDD12" {
            assert!(p.functions.is_empty());
            assert_eq!(p.electrical, "power_in");
        }
    }
    if name.starts_with("STM32L4") {
        let number = pins.iter().filter(|p| p.name == "VDD12").count();
        // The unresolved 48-pin P variant still has only its original style.
        assert_ne!(name, "STM32L452CETxP");
        assert_eq!(number, if name.ends_with('P') { 2 } else { 0 }, "{name}");
    }
    match name {
        "STM32L4R5ZGYx" | "STM32L4R5ZIYx" | "STM32L4R5Z_G-I_Yx" | "STM32L4S5ZIYx" => {
            // These balls belong to the footprint but have no schematic endpoint.
            for id in ["J1", "J2", "K1", "K2", "L1", "L2", "L3"] {
                assert!(pins.iter().any(|p| p.number == id
                    && p.hidden
                    && p.electrical == "no_connect"
                    && p.name == "NC"));
            }
        }
        "STM32H503EBYx" => {
            check_pad(&pins, "C3", "VSS/VSSA/VREF-", "power_in");
            check_pad(&pins, "D4", "VDD/VDDA/VREF+", "power_in");
        }
        "STM32H503KBUx" => {
            check_pad(&pins, "5", "VDDA/VREF+", "power_in");
            check_pad(&pins, "33", "VSS/VSSA/VREF-", "power_in");
        }
        "STM32H563VITxQ" | "STM32H563ZITxQ" | "STM32H573VITxQ" | "STM32H573ZITxQ" => {
            assert!(!has("ETH_"));
        }
        "STM32H563VITx" | "STM32H563ZITx" | "STM32H573VITx" | "STM32H573ZITx" => {
            assert!(has("ETH_"));
        }
        "STM32U5F9ZIJxQ" | "STM32U5F9ZJJxQ" | "STM32U5G9ZJJxQ" => {
            assert_eq!(pins.len(), 144);
            for n in ["D4", "J9"] {
                check_pad(&pins, n, "VDD11", "passive");
            }
        }
        "STM32U5F9VITxQ" | "STM32U5F9VJTxQ" | "STM32U5G9VJTxQ" => assert!(!has("SDMMC1_")),
        "STM32L452REYxP" => wlcsp64(&pins),
        "STM32L476QGIxP" | "STM32L4R5QIIxP" | "STM32L4P5QGIxP" => {
            for n in ["C6", "L11"] {
                check_pad(&pins, n, "VDD12", "power_in");
            }
        }
        "STM32L4R5AIIxP" => {
            for n in ["C6", "M10"] {
                check_pad(&pins, n, "VDD12", "power_in");
            }
        }
        "STM32L4P5QGIxS" | "STM32L496QGIxS" | "STM32L4R5QGIxS" => {
            check_pad(&pins, "C6", "PG14", "bidirectional");
            check_pad(&pins, "L11", "PB11", "bidirectional");
        }
        _ => {}
    }
    if name.starts_with("STM32U5F") {
        assert!(!has("FDCAN1_"));
    }
}

// DS11912 Rev 7, Figure 12. The external supply changes the WLCSP64 ball map.
fn wlcsp64(pins: &[&Terminal]) {
    let rows = [
        "VDDUSB PA14 PC12 PB4 PB7 PB8 VSS VDD",
        "VSS VDD PC11 PB3 PB6 PH3 VDD12 PC13",
        "PA10 PA13 PA15 PB5 PB9 VBAT PC15 PC14",
        "PA9 PA11 PA12 PC10 PC3 PC1 PC0 PH0",
        "PC6 PC7 PA8 PC4 PA7 PA1 PC2 PH1",
        "PB15 PB13 PC8 PB2 PA5 PA3 VDDA/VREF+ ~{NRST}",
        "PB14 PB12 PC9 PB11 PB0 PA4 PA2 VSSA/VREF-",
        "VDD VSS VDD12 PB10 PB1 PA6 VDD PA0",
    ];
    assert_eq!(pins.len(), 64);
    for (row, labels) in ('A'..='H').zip(rows) {
        for (col, label) in (1..=8).zip(labels.split_ascii_whitespace()) {
            let id = format!("{row}{col}");
            assert!(
                pins.iter().any(|p| p.number == id && p.name == label),
                "{id} {label}"
            );
        }
    }
    for p in pins {
        assert!(
            !p.functions.iter().any(|f| f.name.starts_with("SDMMC")
                || matches!(f.name.as_str(), "ADC1_IN14" | "SYS_WKUP5"))
        );
    }
}

#[test]
fn kicad_stm32_checks_supply_variants_and_alternate_routes() -> Result<(), String> {
    super::check_libraries(
        [
            ("MCU_ST_STM32H5", 73),
            ("MCU_ST_STM32L4", 319),
            ("MCU_ST_STM32U5", 162),
        ],
        check_part,
    )
}

#[test]
fn kicad_stm32h5_keeps_debug_and_ethernet_pads() -> Result<(), String> {
    super::check_functions(
        "MCU_ST_STM32H5",
        &[
            (
                "STM32H503KBUx",
                &[
                    ("23", "DEBUG_JTMS-SWDIO", "bidirectional"),
                    ("24", "DEBUG_JTCK-SWCLK", "input"),
                    ("26", "DEBUG_JTDO-SWO", "output"),
                ],
            ),
            (
                "STM32H563VITx",
                &[("33", "ETH_RXD0", "input"), ("51", "ETH_TXD0", "output")],
            ),
            (
                "STM32H563VITxQ",
                &[("70", "FDCAN1_RX", "input"), ("71", "FDCAN1_TX", "output")],
            ),
        ],
    )
}

#[test]
fn kicad_stm32u5_routes_sdmmc_can_and_line_nine() -> Result<(), String> {
    super::check_functions(
        "MCU_ST_STM32U5",
        &[
            (
                "STM32U5F9VITxQ",
                &[
                    ("21", "SDMMC2_CK", "output"),
                    ("50", "SDMMC2_D0", "bidirectional"),
                ],
            ),
            (
                "STM32U5G9ZJJxQ",
                &[
                    ("C11", "FDCAN1_TX", "output"),
                    ("C12", "FDCAN1_RX", "input"),
                    ("D12", "SDMMC1_D0", "bidirectional"),
                    ("L10", "SDMMC2_D0", "bidirectional"),
                ],
            ),
            (
                "STM32U599BJYxQ",
                &[("P19", "ADC1_IN14", "input"), ("D9", "DAC1_EXTI9", "input")],
            ),
            (
                "STM32U5A9BJYxQ",
                &[
                    ("P19", "TIM1_CH4N", "output"),
                    ("D9", "DAC1_EXTI9", "input"),
                ],
            ),
        ],
    )
}

#[test]
fn kicad_stm32l4_routes_uart5_and_debug_signals_by_package() -> Result<(), String> {
    super::check_functions(
        "MCU_ST_STM32L4",
        &[
            (
                "STM32L4Q5RGTx",
                &[
                    ("53", "UART5_TX", "bidirectional"),
                    ("54", "UART5_RX", "input"),
                    ("56", "UART5_RTS", "output"),
                    ("57", "UART5_CTS", "input"),
                ],
            ),
            ("STM32L4Q5RGTx", &[("56", "UART5_DE", "output")]),
            (
                "STM32L452REYxP",
                &[
                    ("A2", "SYS_JTCK-SWCLK", "input"),
                    ("C3", "SYS_JTDI", "input"),
                ],
            ),
        ],
    )
}

type Pads = &'static [&'static [&'static str]];

// The ST package tables group digital grounds separately from DSI grounds.
pub(super) fn bonds(name: &str) -> Option<Pads> {
    let package = name.as_bytes().get(9)?;
    let (_, suffix) = name.rsplit_once('x')?;
    let pinout = name.get(name.len().checked_sub(suffix.len() + 2)?..)?;
    let model = name.get(7..9)?;
    match name.get(5..7)? {
        "H5" => h5(*package, pinout),
        "L4" => l4(*package, pinout, model),
        "U5" => u5(*package, pinout, model),
        _ => None,
    }
}

fn h5(package: u8, pinout: &str) -> Option<Pads> {
    Some(match (package, pinout) {
        (b'E', "Yx") | (b'K', "Ux") => &[],
        (b'V', "TxQ") => &[&["10", "26", "50", "74", "99"]],
        (b'V', "Tx") => &[&["10", "27", "49", "74", "99"]],
        (b'I', "TxQ") => &[&[
            "102", "113", "126", "135", "14", "148", "158", "22", "45", "58", "68", "82", "90",
        ]],
        (b'I', "Tx") => &[&[
            "102", "113", "126", "135", "14", "148", "158", "22", "48", "61", "71", "82",
        ]],
        (b'Z', "TxQ") => &[&[
            "107", "120", "129", "143", "16", "37", "48", "58", "72", "83", "94",
        ]],
        (b'Z', "Tx") => &[&[
            "107", "120", "130", "143", "16", "38", "51", "61", "71", "83", "94",
        ]],
        (b'R', "Tx") => &[&["18", "31", "47", "63"]],
        (b'R', "Vx") => &[&["18", "32", "50", "67"]],
        (b'C', "Tx" | "Ux") => &[&["23", "35", "47"]],
        (b'Z', "Jx") => &[&[
            "A1", "A12", "C6", "D10", "D4", "F5", "F7", "G6", "H5", "H7", "J9", "M1", "M12",
        ]],
        (b'A', "Ix") => &[&[
            "B10", "B3", "B7", "C12", "D2", "G2", "H12", "M12", "M2", "M4", "M7",
        ]],
        (b'A', "IxQ") => &[&[
            "B11", "B2", "B4", "B8", "E12", "F2", "H2", "J12", "M11", "M3", "M7",
        ]],
        (b'M', "YxQ") => &[&["B8", "D2", "G9", "H2", "P2", "P8"]],
        (b'I', "KxQ") => &[&[
            "C1", "D11", "D14", "D6", "D9", "F10", "F6", "F7", "F8", "F9", "G10", "G12", "G4",
            "G6", "G7", "G8", "G9", "H10", "H12", "H6", "H7", "H8", "H9", "J10", "J6", "J7", "J8",
            "J9", "K1", "K10", "K6", "K7", "K8", "K9", "M4", "M7", "M9",
        ]],
        (b'V', "Ix") => &[&["C3", "C9", "K10", "K3", "L7"]],
        (b'I', "Kx") => &[&[
            "D5", "D7", "D8", "D9", "F10", "F12", "F2", "F6", "F7", "F8", "F9", "G10", "G12", "G2",
            "G6", "G7", "G8", "G9", "H10", "H12", "H6", "H7", "H8", "H9", "J10", "J6", "J7", "J8",
            "J9", "K10", "K6", "K7", "K8", "K9", "L4", "M8", "M9",
        ]],
        _ => return None,
    })
}

fn l4(package: u8, pinout: &str, model: &str) -> Option<Pads> {
    Some(match (package, pinout, model) {
        (b'V', "Tx", "R9" | "S9") => &[&["10", "25", "46", "76", "99"]],
        (
            b'V',
            "Tx",
            "31" | "33" | "43" | "51" | "52" | "62" | "71" | "75" | "76" | "86" | "96" | "A6"
            | "P5" | "Q5" | "R5" | "R7" | "S5" | "S7",
        )
        | (b'V', "TxP", _) => &[&["10", "27", "49", "74", "99"]],
        (
            b'Z',
            "Tx",
            "71" | "76" | "86" | "96" | "A6" | "P5" | "Q5" | "R5" | "R7" | "S5" | "S7",
        )
        | (b'Z', "TxP", _) => &[&[
            "107", "120", "130", "143", "16", "38", "51", "61", "71", "83", "94",
        ]],
        (b'Z', "Tx", "R9" | "S9") => &[&[
            "109", "122", "130", "143", "16", "35", "47", "57", "67", "87",
        ]],
        (b'K', "Tx" | "Ux", _) => &[&["16", "32"]],
        (b'R', "Tx" | "TxP", _) => &[&["18", "31", "47", "63"]],
        (b'C', "Tx" | "TxP" | "Ux" | "UxP", _) => &[&["23", "35", "47"]],
        (b'V', "YxP", "76") => &[&[
            "A1", "A10", "A6", "A9", "B4", "D10", "E1", "E6", "E7", "F5", "F6", "G5", "H6", "H9",
            "J2",
        ]],
        (b'Z', "Jx", "R9" | "S9") => &[&["A1", "A12", "A7", "C1", "F11", "G2", "L6", "M1", "M12"]],
        (b'Z', "Yx", "R5" | "S5") => &[&[
            "A1", "A12", "B6", "D12", "G1", "G11", "K3", "M12", "M3", "M8",
        ]],
        (b'Z', "YxP", _) => &[&[
            "A1", "A12", "B6", "D12", "G1", "G11", "K3", "M12", "M4", "M8",
        ]],
        (b'Z', "Yx", "R9" | "S9") => &[&["A1", "A12", "B6", "D12", "G1", "G11", "M12", "M3", "M8"]],
        (b'Z', "Jx", "71" | "76") => &[&[
            "A1", "A12", "E5", "E8", "F6", "F7", "G6", "G7", "H5", "H8", "M1", "M12",
        ]],
        (b'W', "YxP", _) => &[&["A18", "B3", "B9", "E18", "F3", "K13", "K19", "K3"]],
        (b'T', "Yx" | "YxP", _) => &[&["A5", "F1"]],
        (b'C', "Fx" | "Yx", _) => &[&["A6", "B1", "G2"]],
        (b'R', "Yx", "51" | "52" | "62") | (b'R', "YxP", _) => &[&["A7", "B1", "H2"]],
        (b'R', "Yx", "31" | "33" | "43") => &[&["A7", "B1", "H2", "H8"]],
        (b'A', "Ix", "96" | "A6" | "P5" | "Q5" | "R5" | "R7" | "S5" | "S7") | (b'A', "IxP", _) => {
            &[&[
                "A7", "B3", "C12", "C2", "F13", "F2", "H12", "H2", "L13", "M11", "M3", "M7",
            ]]
        }
        (b'A', "Ix", "R9" | "S9") => &[
            &[
                "A7", "B3", "C12", "C2", "F13", "F2", "H12", "H2", "M11", "M3", "M7",
            ],
            &["J13", "K13"],
        ],
        (b'J' | b'M', "Yx", _) | (b'J', "YxP", _) => &[&["A8", "B1", "J2", "J9"]],
        (b'V', "Yx", _) => &[&["A9", "B1", "D9", "K10", "K2"]],
        (b'V', "YxP", "96" | "A6" | "P5" | "Q5") => &[&["B1", "B9", "E10", "K10", "K2"]],
        (b'R', "Ix" | "IxP", _) => &[&["C2", "D4", "D5", "D6"]],
        (b'V', "Ix", _) => &[&["D3", "E3", "F11", "F12", "F2"]],
        (b'Q', "Ix" | "IxP" | "IxS", _) => &[&["D3", "E3", "F11", "F12", "F2", "F6", "F7"]],
        _ => return None,
    })
}

fn u5(package: u8, pinout: &str, model: &str) -> Option<Pads> {
    Some(match (package, pinout, model) {
        (b'V', "TxQ", "35" | "45" | "75" | "85" | "95" | "99" | "A5" | "A9" | "F7" | "G7") => {
            &[&["10", "26", "50", "74", "99"]]
        }
        (b'V', "Tx", _) => &[&["10", "27", "49", "74", "99"]],
        (b'Z', "TxQ", "75" | "85" | "95" | "99" | "A5" | "A9") => &[&[
            "107", "120", "129", "143", "16", "37", "48", "58", "72", "83", "94",
        ]],
        (b'Z', "Tx", _) => &[&[
            "107", "120", "130", "143", "16", "38", "51", "61", "71", "83", "94",
        ]],
        (b'Z', "TxQ", "F9" | "G9") => &[
            &[
                "110", "130", "143", "24", "40", "54", "68", "82", "88", "94",
            ],
            &["17", "23"],
        ],
        (b'R', "Tx", _) => &[&["18", "31", "47", "63"]],
        (b'R', "TxQ", _) => &[&["18", "32", "47", "63"]],
        (b'C', "Tx" | "Ux", _) => &[&["23", "35", "47"]],
        (b'C', "TxQ" | "UxQ", _) => &[&["24", "35", "47"]],
        (b'V', "TxQ", "F9" | "G9") => &[&["30", "47", "53", "59", "65", "77", "99"], &["15", "9"]],
        (b'Z', "JxQ", _) => &[
            &[
                "A1", "A12", "D5", "D9", "F10", "F6", "F7", "G6", "G7", "H10", "M1", "M12",
            ],
            &["D1", "F3", "H1"],
        ],
        (b'N', "HxQ", _) => &[
            &[
                "A1", "A15", "E10", "F10", "F6", "F7", "F9", "G10", "H10", "H15", "J10", "J15",
                "J6", "K10", "K7", "K8", "K9", "L10", "R1", "R15",
            ],
            &["G6", "H2", "H6", "J2"],
        ],
        (b'Z', "YxQ", "95" | "A5") => &[&[
            "AA1", "AA7", "AA9", "AC13", "C11", "C3", "D6", "D8", "F12", "K2", "M12", "T2",
        ]],
        (b'Z', "YxQ", "99" | "A9") => &[
            &[
                "AA1", "AB10", "AB8", "C11", "C3", "C7", "D2", "H2", "T12", "V2",
            ],
            &["K12", "P12"],
        ],
        (b'O', "YxQ", _) => &[&["B10", "B16", "B2", "J3", "K18"]],
        (b'N', "YxQ", _) => &[&["B10", "B2", "G3", "H14"]],
        (b'B', "YxQ", _) => &[
            &[
                "B11", "B15", "B23", "B5", "E4", "F3", "G4", "H3", "J4", "K3", "L24", "L4", "M3",
                "N4", "P3", "R16", "R20", "R24", "R4",
            ],
            &["E24", "F23", "H23"],
        ],
        (b'A', "Hx" | "HxQ" | "Ix" | "IxQ", _) => &[&[
            "B11", "B2", "B4", "B8", "E12", "F2", "H2", "J12", "M11", "M3", "M7",
        ]],
        (b'J', "YxQ", _) => &[&["B13", "B3", "B7", "D3", "H3", "J16"]],
        (b'R', "IxQ", _) => &[&["B2", "B7", "G7"]],
        (b'R', "Ix", _) => &[&["C2", "D4", "D5", "D6"]],
        (b'V', "IxQ", _) => &[&["C4", "C8", "D10", "K3", "L10"]],
        (b'V', "Ix", _) => &[&["D3", "E3", "F11", "F12", "F2"]],
        (b'Q', "Ix" | "IxQ", _) => &[&["E4", "E9", "F6", "G7", "H4", "H9"]],
        _ => return None,
    })
}
