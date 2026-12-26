use tiara_parts::Component;

const LIB: &str = "MCU_ST_STM32C0";

pub(super) fn ground_bonds(name: &str) -> &'static [&'static [&'static str]] {
    match name.as_bytes().get(9) {
        Some(b'K') if name.contains("Ux") => &[&["5", "33"]],
        Some(b'C') if name.ends_with("UxN") => &[&["7", "30", "49"]],
        Some(b'C') if name.ends_with("Ux") => &[&["7", "49"]],
        Some(b'C') if name.ends_with("TxN") => &[&["7", "30"]],
        Some(b'R') if name.ends_with("IxN") => &[&["E1", "E8"]],
        Some(b'R') if name.ends_with("TxN") => &[&["9", "40"]],
        _ => &[],
    }
}

#[test]
fn kicad_stm32c0_verifies_shared_pads_and_supply_domains_in_both_styles() -> Result<(), String> {
    super::check_libraries([(LIB, 57)], check_part)
}

fn check_part(component: &Component, name: &str, style: u16) {
    let separate = name.ends_with('N');
    let usb = name.starts_with("STM32C071");
    let exposed = usize::from(name.contains("Ux"));
    let (pads, ports, routes) = match name.as_bytes().get(9) {
        Some(b'J') => (8, 6, 8),
        Some(b'D') => (12, 10, 11),
        Some(b'F') => (20, 18 - usize::from(separate), if usb { 15 } else { 11 }),
        Some(b'G') => (28, 26 - usize::from(separate), 16),
        Some(b'K') => (32 + exposed, 30 - usize::from(separate), 20),
        Some(b'C') => (48 + exposed, 45 - 2 * usize::from(separate), 26),
        Some(b'R') => (64, 61 - 2 * usize::from(separate), 26),
        _ => (0, 0, 0),
    };
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    assert_eq!(pins.len(), pads, "{name}");
    let count = |label: &str, role: &str| {
        pins.iter()
            .filter(|p| p.name == label && p.electrical == role)
            .count()
    };
    let functions = |label: &str, role: &str| {
        pins.iter()
            .flat_map(|p| &p.functions)
            .filter(|f| f.name == label && f.electrical == role)
            .count()
    };
    assert_eq!(count("VDD/VDDA", "power_in"), 1);
    assert_eq!(count("VSS/VSSA", "power_in"), 1);
    assert_eq!(count("VDDIO2", "power_in"), usize::from(separate));
    assert_eq!(count("VREF+", "power_in"), usize::from(pads >= 48));
    assert_eq!(functions("~{NRST}", "bidirectional"), 1);
    assert_eq!(functions("BOOT0", "input"), 1);
    for line in ["USB_DM", "USB_DP"] {
        assert_eq!(functions(line, "bidirectional"), usize::from(usb));
    }
    let events = pins
        .iter()
        .flat_map(|p| &p.functions)
        .filter(|f| f.name.starts_with("EVENTOUT") && f.electrical == "output")
        .count();
    assert_eq!(events, routes, "{name}");
    assert_eq!(
        pins.iter().filter(|p| p.name.starts_with('P')).count(),
        ports
    );
    assert!(
        component
            .field("Description")
            .contains(&format!("{ports} GPIO"))
    );
}

#[test]
fn kicad_stm32c0_routes_boot_reset_remapped_serial_and_audio_pins() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            (
                "STM32C011J4Mx",
                &[
                    ("1", "EVENTOUT (PC14)", "output"),
                    ("4", "~{NRST}", "bidirectional"),
                    ("5", "USART1_TX (PA9)", "bidirectional"),
                    ("6", "USART1_RX (PA10)", "input"),
                    ("8", "BOOT0", "input"),
                ],
            ),
            (
                "STM32C011D6Yx",
                &[
                    ("F3", "ADC1_IN0 (PA0)", "input"),
                    ("C2", "DEBUG_SWCLK", "input"),
                ],
            ),
            (
                "STM32C031C4Tx",
                &[
                    ("10", "~{NRST}", "bidirectional"),
                    ("33", "USART1_TX (PA9)", "bidirectional"),
                    ("34", "EVENTOUT (PA10)", "output"),
                    ("36", "BOOT0", "input"),
                ],
            ),
            (
                "STM32C071G8Ux",
                &[
                    ("18", "USB_DM", "bidirectional"),
                    ("19", "USB_DP", "bidirectional"),
                    ("21", "BOOT0", "input"),
                ],
            ),
            (
                "STM32C071RBIxN",
                &[
                    ("A4", "USART1_NSS", "input"),
                    ("B5", "TIM1_BKIN", "bidirectional"),
                    ("B7", "I2S_CKIN", "input"),
                    ("C4", "I2S1_MCK", "output"),
                    ("C6", "RCC_MCO2", "output"),
                    ("D4", "TIM16_BKIN", "bidirectional"),
                ],
            ),
        ],
    )
}
