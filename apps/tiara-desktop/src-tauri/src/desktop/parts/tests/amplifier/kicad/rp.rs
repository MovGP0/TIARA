use tiara_parts::Component;

const LIB: &str = "MCU_RaspberryPi";

pub(super) fn bonds(name: &str) -> Option<&'static [&'static [&'static str]]> {
    match name {
        "RP2040" => Some(&[&["1", "10", "22", "33", "42", "49"], &["23", "50"]]),
        "RP2350A" | "RP2354A" => Some(&[&["1", "11", "20", "30", "38", "45"], &["6", "23", "39"]]),
        "RP2350B" | "RP2354B" => Some(&[
            &["5", "15", "24", "29", "41", "50", "60", "76"],
            &["10", "32", "51"],
        ]),
        _ => None,
    }
}

#[test]
fn kicad_rp_preserves_ground_and_feedback_and_reserves_in_package_flash() -> Result<(), String> {
    super::check_libraries([(LIB, 5)], check)
}

#[test]
fn kicad_rp_selects_bank_functions_on_the_right_pad() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            (
                "RP2040",
                &[
                    ("2", "SPI0_RX", "input"),
                    ("3", "PWM0_B", "bidirectional"),
                    ("31", "GPIN0", "input"),
                    ("38", "ADC0", "input"),
                    ("56", "~{BOOTSEL}", "input"),
                ],
            ),
            (
                "RP2350A",
                &[
                    ("3", "TRACECLK", "output"),
                    ("16", "HSTX", "output"),
                    ("40", "ADC0", "input"),
                    ("51", "UART1_RX", "input"),
                    ("56", "UART1_CTS", "input"),
                ],
            ),
            (
                "RP2350B",
                &[
                    ("77", "UART0_TX", "output"),
                    ("49", "ADC0", "input"),
                    ("58", "ADC7", "input"),
                    ("74", "I2C0_SCL", "bidirectional"),
                ],
            ),
            (
                "RP2354A",
                &[
                    ("2", "~{QMI_CS1}", "output"),
                    ("26", "~{RESET}", "input"),
                    ("43", "ADC3", "input"),
                    ("60", "~{BOOTSEL}", "input"),
                ],
            ),
            (
                "RP2354B",
                &[
                    ("58", "~{QMI_CS1}", "output"),
                    ("66", "I2C0_SCL", "bidirectional"),
                    ("75", "~{QMI_CS0}", "output"),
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
    let (contacts, cs, ground) = match name {
        "RP2040" => {
            verify("19", "TESTEN", "input");
            verify("45", "VREG_VOUT", "power_out");
            (57, "56", "57")
        }
        "RP2350A" | "RP2354A" => {
            verify("47", "VREG_PGND", "power_in");
            verify("48", "VREG_LX", "power_out");
            verify("50", "VREG_FB", "input");
            (61, "60", "61")
        }
        "RP2350B" | "RP2354B" => {
            verify("62", "VREG_PGND", "power_in");
            verify("63", "VREG_LX", "power_out");
            verify("65", "VREG_FB", "input");
            verify("77", "GPIO0", "bidirectional");
            assert!(
                pin("27")
                    .functions
                    .iter()
                    .all(|f| !f.name.starts_with("ADC"))
            );
            (81, "75", "81")
        }
        _ => panic!("unchecked package {name}"),
    };
    assert_eq!(pins.len(), contacts);
    verify(ground, "GND", "power_in");
    verify(cs, "~{QSPI_SS}", "bidirectional");
    for p in pins
        .iter()
        .filter(|p| p.name.contains("QSPI_") && p.name != "QSPI_IOVDD")
    {
        assert_eq!(
            p.functions.iter().any(|f| f.name.starts_with("SIO_")),
            !name.starts_with("RP2354"),
            "{name} {}",
            p.number
        );
    }
}
