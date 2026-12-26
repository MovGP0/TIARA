use tiara_parts::Component;
const LIB: &str = "MCU_ST_STM32F0";

// The F030 high-density parts use the same ground layout as the F07x line.
pub(super) fn bonds(name: &str) -> Option<&'static [&'static [&'static str]]> {
    if !name.starts_with("STM32F0") {
        return None;
    }
    let small = matches!(
        name.get(..9)?,
        "STM32F031" | "STM32F038" | "STM32F051" | "STM32F058"
    ) || (name.starts_with("STM32F030") && name.as_bytes().get(10) != Some(&b'C'));
    Some(
        match (
            name.as_bytes().get(9)?,
            name.get(name.len().checked_sub(2)?..)?,
        ) {
            (b'C', "Ux" | "Tx") if small => &[&["23", "47"]],
            (b'C', "Ux" | "Tx") => &[&["23", "35", "47"]],
            (b'C', "Yx") => &[&["A6", "B1", "D3"]],
            (b'K', "Tx") if small => &[&["16", "32"]],
            (b'R', "Hx") if small => &[&["D4", "D5"]],
            (b'R', "Hx" | "Ix") => &[&["C2", "D4", "D5", "D6"]],
            (b'R', "Tx") if small => &[&["31", "63"]],
            (b'R', "Tx") => &[&["18", "31", "47", "63"]],
            (b'R', "Yx") => &[&["A7", "B2", "G7", "H2"]],
            (b'V', "Tx") => &[&["27", "49", "74", "99"]],
            (b'V', "Hx") => &[&["D3", "F11", "F12"]],
            _ => return None,
        },
    )
}

#[test]
fn kicad_stm32f0_checks_boot_reset_and_ground_by_package() -> Result<(), String> {
    super::check_libraries([(LIB, 133)], check_part)
}

fn check_part(component: &Component, name: &str, style: u16) {
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    let count = |label: &str, role: &str| {
        pins.iter()
            .filter(|p| p.name == label && p.electrical == role)
            .count()
    };
    let ports = pins.iter().filter(|p| p.name.starts_with('P')).count();
    assert!(
        component
            .field("Description")
            .contains(&format!("{ports} GPIO"))
    );
    assert_eq!(count("~{NRST}", "bidirectional"), 1);
    assert_eq!(
        count("~{NPOR}", "input"),
        usize::from(name.as_bytes().get(8) == Some(&b'8'))
    );
    let shared = name.starts_with("STM32F09")
        || name.starts_with("STM32F042")
        || name.starts_with("STM32F048");
    assert_eq!(count("BOOT0", "input"), usize::from(!shared));
    let mux = if count("PF11", "bidirectional") == 1 {
        "PF11"
    } else {
        "PB8"
    };
    assert_eq!(
        count("EP", "passive"),
        usize::from(name.ends_with("Ux") && name.as_bytes().get(9) == Some(&b'C'))
    );
    for p in pins {
        let boot = p
            .functions
            .iter()
            .any(|f| f.name == "BOOT0" && f.electrical == "input");
        assert_eq!(boot, shared && p.name == mux, "{name} {}", p.number);
        if name == "STM32F070F6Px" {
            assert!(!p.functions.iter().any(|f| f.name == "I2C1_SCL (PA11)"));
        }
        match (name, p.number.as_str()) {
            ("STM32F038E6Yx", "E2") => {
                assert_eq!(p.name, "~{NPOR}");
                assert!(p.functions.is_empty());
                assert_eq!(ports, 19);
            }
            ("STM32F031E6Yx", "E2") => assert_eq!(p.name, "PB1"),
            ("STM32F048T6Yx", "D6" | "F1") => {
                assert_eq!(p.name, if p.number == "D6" { "VSSA" } else { "VSS" });
                assert!(!p.hidden && p.electrical == "power_in");
            }
            _ if p.name == "EP" => assert!(p.number == "49" && !p.hidden),
            _ if p.number == "33"
                && name.ends_with("Ux")
                && name.as_bytes().get(9) == Some(&b'K') =>
            {
                assert!(p.name == "VSS/VSSA" && p.electrical == "power_in" && !p.hidden);
            }
            _ => {}
        }
    }
}

#[test]
fn kicad_stm32f0_selects_package_specific_boot_and_remapped_ports() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            ("STM32F031E6Yx", &[("E2", "ADC_IN9", "input")]),
            ("STM32F031E6Yx", &[("E2", "TIM1_CH3N", "output")]),
            (
                "STM32F042F6Px",
                &[
                    ("17", "USB_DM (PA11)", "bidirectional"),
                    ("18", "CAN_TX (PA12)", "output"),
                ],
            ),
            ("STM32F042F6Px", &[("17", "EVENTOUT (PA11)", "output")]),
            ("STM32F042F6Px", &[("18", "USART1_RX (PA10)", "input")]),
            (
                "STM32F042F6Px",
                &[
                    ("17", "USART1_CTS (PA11)", "input"),
                    ("18", "USART1_RTS (PA12)", "output"),
                ],
            ),
            (
                "STM32F042F6Px",
                &[
                    ("17", "I2C1_SCL (PA11)", "bidirectional"),
                    ("18", "I2C1_SDA (PA12)", "bidirectional"),
                ],
            ),
            ("STM32F042F6Px", &[("17", "RCC_MCO (PA9)", "output")]),
            (
                "STM32F048G6Ux",
                &[("20", "I2C1_SDA (PA12)", "bidirectional")],
            ),
            (
                "STM32F070F6Px",
                &[("17", "I2C1_SCL (PA9)", "bidirectional")],
            ),
            ("STM32F042K6Tx", &[("31", "BOOT0", "input")]),
            ("STM32F042K6Ux", &[("31", "BOOT0", "input")]),
            (
                "STM32F091VCHx",
                &[("A4", "BOOT0", "input"), ("A10", "SYS_SWCLK", "input")],
            ),
        ],
    )
}
