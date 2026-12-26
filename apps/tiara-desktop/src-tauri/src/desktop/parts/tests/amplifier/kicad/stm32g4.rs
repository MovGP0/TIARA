use tiara_parts::Component;
const LIB: &str = "MCU_ST_STM32G4";

pub(super) fn bonds(name: &str) -> Option<&'static [&'static [&'static str]]> {
    if !name.starts_with("STM32G4") {
        return None;
    }
    let package = name.trim_end_matches('Z');
    Some(
        match (
            name.as_bytes().get(9)?,
            package.get(package.len().checked_sub(2)?..)?,
        ) {
            (b'C', "Tx") => &[&["23", "35", "47"]],
            (b'C', "Ux") => &[],
            (b'C', "Yx") => &[&["A6", "G2"]],
            (b'K', "Tx" | "Ux") => &[&["16", "32"]],
            (b'M', "Tx" | "Sx") => &[&["15", "40", "50", "61", "79"]],
            (b'M', "Yx") => &[&["A8", "B1", "F1", "H9", "J2"]],
            (b'P', "Ix") => &[&["B3", "B8", "C10", "E2", "J2", "K10", "K6"]],
            (b'Q', "Tx") => &[&["12", "30", "46", "63", "78", "94", "110", "127"]],
            (b'R', "Ix" | "Yx") => &[&["B2", "B7", "G2", "G7"]],
            (b'R', "Tx") => &[&["15", "31", "47", "63"]],
            (b'V', "Hx") => &[&["D2", "D6", "E5", "E6", "E7", "F6"]],
            (b'V', "Tx") => &[&["23", "48", "63", "74", "99"]],
            _ => return None,
        },
    )
}

#[test]
fn kicad_stm32g4_checks_ground_pads_references_and_reset() -> Result<(), String> {
    super::check_libraries([(LIB, 165)], check_part)
}

fn check_part(component: &Component, name: &str, style: u16) {
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    let description = component.field("Description");
    let ports = pins.iter().filter(|p| p.name.starts_with('P')).count();
    assert!(
        description.contains(&format!("{ports} GPIO")),
        "{name} {ports}"
    );
    let ram = match name.get(5..9) {
        Some("G431" | "G441") => 32,
        Some("G491" | "G4A1") => 112,
        Some("G473" | "G474" | "G483" | "G484") => 128,
        _ => panic!("Unexpected G4 model {name}"),
    };
    assert!(description.contains(&format!("{ram} kB SRAM")));
    let references = pins
        .iter()
        .filter(|p| p.name == "VREF+" && p.electrical == "power_in")
        .count();
    assert_eq!(
        references,
        match name.as_bytes().get(9) {
            Some(b'Q') => 2,
            Some(b'K') => 0,
            _ => 1,
        }
    );
    if name.ends_with("Ux") {
        let (n, label, role) = if name.as_bytes().get(9) == Some(&b'C') {
            ("49", "VSS/EP", "power_in")
        } else {
            ("33", "EP", "passive")
        };
        assert!(
            pins.iter()
                .any(|p| p.number == n && p.name == label && p.electrical == role && !p.hidden)
        );
    }
    // DS12589 Rev 6 p. 59 gives PB7 for G431. Other G4 pin tables specify PA10.
    let detector = if name.starts_with("STM32G431") {
        "PB7"
    } else {
        "PA10"
    };
    assert!(pins.iter().any(|p| p.name == detector));
    for p in pins {
        let has = |label: &str, role: &str| {
            p.functions
                .iter()
                .any(|f| f.name == label && f.electrical == role)
        };
        assert_eq!(has("EVENTOUT", "output"), p.name.starts_with('P'));
        assert_eq!(has("SYS_PVD_IN", "input"), p.name == detector);
        assert_eq!(has("~{NRST}", "bidirectional"), p.name == "PG10");
        assert_eq!(has("BOOT0", "input"), p.name == "PB8");
        if p.name == "VREF+" {
            assert!(
                p.functions
                    .iter()
                    .any(|f| f.name.starts_with("VREFBUF_OUT") && f.electrical == "power_out")
            );
        }
        if description.contains("LQFP48") || description.contains("WLCSP49") {
            assert!(
                !p.functions
                    .iter()
                    .any(|f| matches!(f.name.as_str(), "UART4_TX" | "UART4_RX"))
            );
        }
    }
}

#[test]
fn kicad_stm32g4_selects_uart_and_buffer_routes_by_package() -> Result<(), String> {
    let uart = &[
        ("38", "UART4_RTS", "output"),
        ("39", "UART4_TX", "bidirectional"),
        ("40", "UART4_RX", "input"),
        ("45", "UART4_CTS", "input"),
    ];
    super::check_functions(
        LIB,
        &[
            ("STM32G491CEUx", uart),
            ("STM32G4A1CEUx", uart),
            (
                "STM32G431CBTxZ",
                &[
                    ("7", "~{NRST}", "bidirectional"),
                    ("44", "SYS_PVD_IN", "input"),
                    ("45", "BOOT0", "input"),
                ],
            ),
            ("STM32G441CBYx", &[("C2", "SYS_PVD_IN", "input")]),
            (
                "STM32G473QETxZ",
                &[
                    ("43", "VREFBUF_OUT1", "power_out"),
                    ("44", "VREFBUF_OUT2", "power_out"),
                ],
            ),
        ],
    )
}
