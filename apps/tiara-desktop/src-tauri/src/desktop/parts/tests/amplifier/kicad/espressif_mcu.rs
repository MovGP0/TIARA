use tiara_parts::Component;

const LIB: &str = "MCU_Espressif";

pub(super) fn bonds(name: &str) -> Option<&'static [&'static [&'static str]]> {
    match name {
        "ESP32-C3" => Some(&[&["2", "3"], &["31", "32"]]),
        "ESP32-S2" => Some(&[&["1", "51", "54"], &["3", "4"]]),
        "ESP32-S3" => Some(&[&["2", "3"], &["55", "56"]]),
        "ESP32-PICO-D4" | "ESP32-PICO-V3" | "ESP32-PICO-V3-02" => {
            Some(&[&["1", "43", "46"], &["3", "4"]])
        }
        _ => None,
    }
}

#[test]
fn kicad_espressif_mcu_preserves_supplies_memory_and_reserved_pads() -> Result<(), String> {
    super::check_libraries([(LIB, 7)], check)
}

#[test]
fn kicad_espressif_mcu_routes_peripherals_to_package_specific_pads() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            (
                "ESP32-C3",
                &[
                    ("4", "ADC1_CH0", "input"),
                    ("18", "GPIO11", "bidirectional"),
                    ("25", "USB_D-", "bidirectional"),
                    ("28", "GPIO21", "bidirectional"),
                ],
            ),
            (
                "ESP32-S2",
                &[
                    ("9", "TOUCH4", "bidirectional"),
                    ("23", "GPIO17", "bidirectional"),
                    ("25", "USB_D-", "bidirectional"),
                    ("44", "CLK_OUT2", "output"),
                ],
            ),
            (
                "ESP32-S3",
                &[
                    ("6", "RTC_GPIO1", "bidirectional"),
                    ("26", "USB_D+", "bidirectional"),
                    ("36", "GPIO48", "bidirectional"),
                    ("37", "GPIO47", "bidirectional"),
                    ("42", "SPIDQS", "bidirectional"),
                ],
            ),
            (
                "ESP32-PICO-D4",
                &[
                    ("5", "GPIO36", "input"),
                    ("17", "MTMS", "input"),
                    ("29", "U1TXD", "output"),
                    ("35", "GPIO18", "bidirectional"),
                ],
            ),
            (
                "ESP32-PICO-V3",
                &[
                    ("14", "DAC_1", "output"),
                    ("27", "GPIO20", "bidirectional"),
                    ("28", "GPIO9", "bidirectional"),
                    ("29", "GPIO10", "bidirectional"),
                ],
            ),
            (
                "ESP32-PICO-V3-02",
                &[
                    ("18", "MTDI", "input"),
                    ("32", "GPIO7", "bidirectional"),
                    ("33", "GPIO8", "bidirectional"),
                ],
            ),
            (
                "ESP8266EX",
                &[
                    ("8", "GPIO16", "bidirectional"),
                    ("12", "UART0_CTS", "input"),
                    ("21", "GPIO6", "bidirectional"),
                ],
            ),
        ],
    )
}

fn check(component: &Component, name: &str, style: u16) {
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    let pin = |n: &str| {
        pins.iter()
            .find(|p| p.number == n)
            .unwrap_or_else(|| panic!("{name} pad {n}"))
    };
    let verify = |n: &str, label: &str, role: &str| {
        let p = pin(n);
        assert_eq!(p.name, label, "{name} pad {n}");
        assert_eq!(p.electrical, role, "{name} pad {n}");
        assert!(!p.hidden, "{name} pad {n}");
    };
    let ground = match name {
        "ESP32-C3" => {
            verify("7", "CHIP_EN", "input");
            verify("18", "VDD_SPI", "power_out");
            33
        }
        "ESP32-S2" => {
            verify("23", "DAC_1", "output");
            verify("30", "VDD_SPI", "power_out");
            verify("44", "MTDO", "output");
            verify("46", "MTDI", "input");
            verify("55", "GPIO46", "input");
            assert!(!component.field("Description").contains("Bluetooth"));
            57
        }
        "ESP32-S3" => {
            verify("29", "VDD_SPI", "power_out");
            verify("52", "GPIO46", "bidirectional");
            assert!(component.field("Description").contains("Bluetooth LE"));
            57
        }
        "ESP8266EX" => {
            verify("5", "VDD_RTC/NC", "no_connect");
            verify("7", "CHIP_EN", "input");
            verify("31", "RES12K", "input");
            verify("32", "EXT_RSTB", "input");
            assert!(component.field("Footprint").ends_with("EP3.7x3.7mm"));
            33
        }
        "ESP32-PICO-D4" | "ESP32-PICO-V3" | "ESP32-PICO-V3-02" => {
            assert!(component.field("Footprint").is_empty());
            verify("26", "VDD_SDIO", "power_out");
            verify("31", "FLASH_CLK", "output");
            if name == "ESP32-PICO-D4" {
                verify("25", "~{FLASH_CS}", "output");
                verify("27", "FLASH_SIO1", "bidirectional");
                verify("30", "FLASH_SIO3", "bidirectional");
                verify("32", "FLASH_SIO2", "bidirectional");
                verify("33", "FLASH_SIO0", "bidirectional");
            } else {
                for n in ["25", "35", "36"] {
                    assert!(pin(n).hidden);
                    assert_eq!(pin(n).electrical, "no_connect");
                }
                verify("30", "~{FLASH_CS}", "output");
            }
            if name.ends_with("-02") {
                verify("28", "~{PSRAM_CS}", "output");
                verify("29", "PSRAM_CLK", "output");
            }
            for p in &pins {
                if p.name.contains("FLASH_") || p.name.contains("PSRAM_") {
                    assert!(p.functions.iter().all(|f| !f.name.starts_with("GPIO")));
                }
            }
            49
        }
        _ => panic!("unchecked package {name}"),
    };
    assert_eq!(pins.len(), ground);
    verify(&ground.to_string(), "GND", "power_in");
}
