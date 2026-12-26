use tiara_parts::Component;

const LIB: &str = "MCU_ST_STM32WL";

#[test]
fn kicad_stm32wl_keeps_both_styles_wired_by_package() -> Result<(), String> {
    super::check_libraries([(LIB, 16)], check_part)
}

fn check_part(component: &Component, name: &str, style: u16) {
    let bga = name.ends_with("Ix");
    let dual = name.starts_with("STM32WL5");
    let lora = name.starts_with("STM32WL55") || name.starts_with("STM32WLE5");
    let desc = component.field("Description");
    assert_eq!(desc.contains("Cortex-M0+"), dual, "{name}");
    assert_eq!(desc.contains("LoRa"), lora, "{name}");
    let memory = if name.ends_with("8Ux") || name.ends_with("8Ix") {
        "64 kB flash, 20 kB RAM"
    } else if name.ends_with("BUx") || name.ends_with("BIx") {
        "128 kB flash, 48 kB RAM"
    } else {
        "256 kB flash, 64 kB RAM"
    };
    assert!(desc.contains(memory), "{name}");

    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    assert_eq!(pins.len(), if bga { 73 } else { 49 });
    for (qfn, ball, label, role) in [
        ("18", "F5", "~{NRST}", "bidirectional"),
        ("19", "J5", "PH3", "bidirectional"),
        ("20", "J6", "RFI_P", "input"),
        ("21", "H7", "RFI_N", "input"),
        ("22", "J8", "RFO_LP", "output"),
        ("23", "J9", "RFO_HP", "output"),
        ("24", "H9", "VR_PA", "power_out"),
        ("25", "H8", "VDDPA", "power_in"),
        ("26", "G9", "OSC_IN", "input"),
        ("27", "F8", "OSC_OUT", "output"),
        ("45", "B2", "VFBSMPS", "power_in"),
        ("47", "B1", "VLXSMPS", "power_out"),
        ("49", "B7", "VSS", "power_in"),
    ] {
        let number = if bga { ball } else { qfn };
        assert!(
            pins.iter()
                .any(|p| p.number == number && p.name == label && p.electrical == role),
            "{name} {number}"
        );
    }
    assert_eq!(
        pins.iter()
            .filter(|p| p.functions.iter().any(|f| f.name == "CM4_EVENTOUT"))
            .count(),
        if bga { 43 } else { 29 }
    );
    assert_eq!(
        pins.iter().any(|p| p.number == "B5"
            && p.name == "VREF+"
            && p.electrical == "power_in"
            && p.functions.iter().any(|f| f.name == "VREFBUF_OUT")),
        bga
    );
}

#[test]
fn kicad_stm32wl_routes_analog_radio_boot_and_timers() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            ("STM32WL55CCUx", &[("1", "RF_IRQ0", "output")]),
            (
                "STM32WL55CCUx",
                &[
                    ("1", "ADC_IN2", "input"),
                    ("2", "USART1_NSS", "input"),
                    ("7", "USART2_NSS", "input"),
                    ("12", "SPI1_NSS", "bidirectional"),
                    ("14", "TIM1_BKIN", "bidirectional"),
                    ("15", "TIM1_CH1N", "output"),
                    ("16", "TIM1_CH1", "bidirectional"),
                    ("19", "BOOT0", "input"),
                    ("30", "VDDTCXO", "power_out"),
                    ("33", "DAC_OUT1", "output"),
                    ("35", "RF_BUSY", "output"),
                    ("36", "DEBUG_JTMS-SWDIO", "bidirectional"),
                ],
            ),
            ("STM32WLE4J8Ix", &[("J5", "CM4_EVENTOUT", "output")]),
            (
                "STM32WLE4J8Ix",
                &[
                    ("B5", "VREFBUF_OUT", "power_out"),
                    ("C1", "ADC_IN2", "input"),
                    ("C8", "DAC_OUT1", "output"),
                    ("F6", "VDDTCXO", "power_out"),
                    ("J5", "BOOT0", "input"),
                ],
            ),
        ],
    )
}
