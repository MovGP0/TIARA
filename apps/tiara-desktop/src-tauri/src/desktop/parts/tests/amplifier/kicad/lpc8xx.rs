use tiara_parts::Component;

pub(super) fn check(component: &Component, name: &str, style: u16) {
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    let large = name.ends_with("33");
    let small = name.ends_with("16");
    assert_eq!(
        pins.len(),
        if large {
            33
        } else if small {
            16
        } else {
            20
        }
    );
    let has = |gpio: &str, label: &str| {
        pins.iter()
            .any(|p| p.name == gpio && p.functions.iter().any(|f| f.name == label))
    };
    let first = name.starts_with("LPC81");
    let last = name.starts_with("LPC83");
    let reduced = matches!(name, "LPC811M001JDH16" | "LPC812M101JD20");
    assert!(component.field("Description").contains("Cortex-M0+"));
    if name == "LPC812M001JDH16" {
        assert_eq!(component.field("Value"), "LPC812M101JDH16");
    }
    assert_eq!(has("PIO0_0", "ACMP_I1"), !last);
    assert_eq!(has("PIO0_4", "ADC_11"), !first);
    assert_eq!(has("PIO0_7", "ADC_0"), large);
    assert_eq!(has("PIO0_28", "WKTCLKIN"), large);
    assert!(has("PIO0_10", "I2C0_SCL"));
    assert_eq!(has("PIO0_12", "I2C0_SCL"), first);
    for p in &pins {
        if p.name.starts_with("PIO0_") {
            assert!(has(&p.name, "U0_RXD"));
            assert_eq!(has(&p.name, "U2_RXD"), !reduced && !last);
            assert_eq!(has(&p.name, "SPI1_MISO"), !reduced);
            assert_eq!(has(&p.name, "I2C3_SDA"), !first && !last);
        } else {
            assert_eq!(p.electrical, "power_in");
            assert!(p.functions.is_empty());
        }
    }
    if large {
        assert!(pins.iter().any(|p| p.number == "33" && p.name == "VSS"));
    }
}
#[test]
fn kicad_lpc8xx_routes_switch_matrix_and_dedicated_pins() -> Result<(), String> {
    super::check_functions(
        "MCU_NXP_LPC",
        &[
            (
                "LPC811M001JDH16",
                &[
                    ("3", "~{RESET}", "input"),
                    ("6", "SWDIO", "bidirectional"),
                    ("8", "U0_TXD", "open_collector"),
                    ("15", "VDDCMP", "input"),
                ],
            ),
            (
                "LPC812M001JDH16",
                &[
                    ("1", "U2_TXD", "output"),
                    ("2", "SPI1_SCK", "bidirectional"),
                ],
            ),
            (
                "LPC824M201JHI33",
                &[
                    ("1", "ADC_10", "input"),
                    ("5", "WKTCLKIN", "input"),
                    ("8", "I2C0_SDA", "bidirectional"),
                    ("26", "ACMP_I4", "input"),
                    ("32", "I2C3_SDA", "bidirectional"),
                ],
            ),
            (
                "LPC832M101FDH20",
                &[
                    ("1", "ADC_3", "input"),
                    ("4", "~{ISP}", "input"),
                    ("6", "~{WAKEUP}", "input"),
                    ("8", "SPI1_MOSI", "bidirectional"),
                ],
            ),
        ],
    )
}
