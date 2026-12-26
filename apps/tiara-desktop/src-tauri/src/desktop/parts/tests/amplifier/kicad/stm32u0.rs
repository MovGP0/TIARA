use tiara_parts::Component;

const LIB: &str = "MCU_ST_STM32U0";

pub(super) fn ground_bonds(name: &str) -> &'static [&'static [&'static str]] {
    match name.as_bytes().get(9) {
        Some(b'K') => &[&["16", "32", "33"]],
        Some(b'H') => &[&["A2", "A12", "F1"]],
        Some(b'C') if name.ends_with("Ux") => &[&["23", "35", "47", "49"]],
        Some(b'C') => &[&["23", "35", "47"]],
        Some(b'R') if name.ends_with("Ix") => &[&["C2", "D4", "D5", "D6"]],
        Some(b'R') => &[&["18", "31", "47", "63"]],
        Some(b'M') if name.ends_with("Ix") => &[&["D4", "D6", "F4", "F6"]],
        Some(b'M') => &[&["1", "21", "37", "59"]],
        _ => &[],
    }
}

#[test]
fn kicad_stm32u0_preserves_supplies_and_swd_in_both_styles() -> Result<(), String> {
    super::check_libraries([(LIB, 48)], check_part)
}

fn check_part(component: &Component, name: &str, style: u16) {
    let (pads, ports) = match name.as_bytes().get(9) {
        Some(b'F') => (20, 17),
        Some(b'G') => (27, 24),
        Some(b'K') => (33, 27),
        Some(b'H') => (42, 33),
        Some(b'C') => (48 + usize::from(name.ends_with("Ux")), 39),
        Some(b'R') => (64, 53),
        Some(b'M') if name.ends_with("Ix") => (81, 69),
        Some(b'M') => (80, 68),
        _ => (0, 0),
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
    assert_eq!(count("VDDA/VREF+", "power_in"), usize::from(pads < 80));
    assert_eq!(count("VREF+", "power_in"), usize::from(pads >= 80));
    assert_eq!(
        functions("VREFBUF_OUT", "power_out"),
        usize::from(pads >= 80)
    );
    assert_eq!(count("VSSA/VREF-", "power_in"), usize::from(pads >= 42));
    assert_eq!(functions("DEBUG_SWDIO", "bidirectional"), 1);
    assert!(
        pins.iter()
            .flat_map(|p| &p.functions)
            .all(|f| !f.name.contains("DEBUG_JT"))
    );
    assert_eq!(functions("RCC_CK_IN", "input"), usize::from(pads <= 33));
    assert_eq!(functions("EVENTOUT", "output"), ports - 1);
    for (pad, label, role) in [
        ("PF2", "~{NRST}", "bidirectional"),
        ("PF3", "BOOT0", "input"),
        ("PA11", "PA9", "bidirectional"),
        ("PA12", "PA10", "bidirectional"),
    ] {
        assert!(
            pins.iter().any(|p| p.name == pad
                && p.functions
                    .iter()
                    .any(|f| f.name == label && f.electrical == role)),
            "{name} {pad}"
        );
    }
    assert!(
        pins.iter()
            .filter(|p| p.name == "PF2")
            .flat_map(|p| &p.functions)
            .all(|f| f.name != "EVENTOUT")
    );
    assert_eq!(
        functions("USB_DM", "bidirectional"),
        usize::from(!name.starts_with("STM32U031"))
    );
    let desc = component.field("Description");
    assert!(desc.contains(&format!("{ports} GPIO")) && desc.contains("56 MHz"));
    assert_eq!(desc.contains("AES"), name.starts_with("STM32U083"));
}

#[test]
fn kicad_stm32u0_switches_remapped_serial_lcd_and_analog_functions() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            (
                "STM32U031F4Px",
                &[
                    ("6", "~{NRST}", "bidirectional"),
                    ("8", "RCC_CK_IN", "input"),
                    ("10", "ADC1_IN8 (PA4)", "input"),
                    ("14", "PA8", "bidirectional"),
                    ("15", "USART1_TX (PA9)", "bidirectional"),
                    ("16", "USART1_RX (PA10)", "input"),
                    ("17", "DEBUG_SWDIO", "bidirectional"),
                    ("18", "DEBUG_SWCLK (PA14)", "input"),
                    ("20", "BOOT0", "input"),
                ],
            ),
            (
                "STM32U031R8Tx",
                &[
                    ("20", "ADC1_IN8", "input"),
                    ("22", "TIM1_BKIN", "bidirectional"),
                    ("23", "TIM1_CH1N", "output"),
                    ("41", "TIM1_CH1", "bidirectional"),
                ],
            ),
            (
                "STM32U073M8Ix",
                &[
                    ("A4", "COMP2_OUT", "output"),
                    ("E4", "LCD_SEG0", "output"),
                    ("G1", "LCD_VLCD", "passive"),
                    ("H1", "VREFBUF_OUT", "power_out"),
                    ("J3", "DAC1_OUT1", "output"),
                ],
            ),
            (
                "STM32U083KCUx",
                &[
                    ("6", "OPAMP1_VINP", "input"),
                    ("20", "CRS_SYNC", "input"),
                    ("21", "USB_DM", "bidirectional"),
                    ("22", "USB_DP", "bidirectional"),
                    ("24", "DEBUG_SWCLK", "input"),
                ],
            ),
        ],
    )
}
