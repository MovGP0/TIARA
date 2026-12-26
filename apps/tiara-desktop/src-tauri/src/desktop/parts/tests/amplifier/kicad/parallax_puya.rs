use tiara_parts::Component;

const PROPELLER: &str = "MCU_Parallax";
const PUYA: &str = "MCU_Puya";

#[test]
fn kicad_parallax_puya_preserves_pin_numbers_and_power() -> Result<(), String> {
    super::check_libraries([(PROPELLER, 3), (PUYA, 2)], check)
}

#[test]
fn kicad_parallax_puya_selects_boot_serial_and_debug_routes() -> Result<(), String> {
    super::check_functions(
        PROPELLER,
        &[
            (
                "P8X32A-D40",
                &[
                    ("37", "EEPROM_SCL", "output"),
                    ("38", "EEPROM_SDA", "bidirectional"),
                    ("39", "SERIAL_TX", "output"),
                    ("40", "SERIAL_RX", "input"),
                ],
            ),
            (
                "P8X32A-M44",
                &[("35", "EEPROM_SCL", "output"), ("38", "SERIAL_RX", "input")],
            ),
            (
                "P8X32A-Q44",
                &[
                    ("36", "EEPROM_SDA", "bidirectional"),
                    ("37", "SERIAL_TX", "output"),
                ],
            ),
        ],
    )?;
    super::check_functions(
        PUYA,
        &[
            (
                "PY32F002AF15P",
                &[
                    ("2", "SWDIO", "bidirectional"),
                    ("3", "SWCLK", "input"),
                    ("5", "BOOT0", "input"),
                    ("8", "OSC_IN", "input"),
                    ("9", "OSC_OUT", "output"),
                    ("10", "~{NRST}", "input"),
                    ("11", "ADC_IN0", "input"),
                    ("19", "ADC_IN9", "input"),
                ],
            ),
            (
                "PY32F002AW15U",
                &[
                    ("1", "ADC_IN9", "input"),
                    ("2", "TIM1_ETR", "input"),
                    ("3", "SWDIO", "bidirectional"),
                    ("4", "SWCLK", "input"),
                    ("5", "~{NRST}", "input"),
                    ("6", "ADC_IN0", "input"),
                    ("16", "I2C_SCL", "bidirectional"),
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
    };
    if name.starts_with("PY32") {
        // PA5 and PA6 sit across the package from PA0–PA4 on TSSOP20.
        let analog_pads = if name.ends_with('P') {
            ["11", "12", "13", "14", "15", "7", "6", "16"]
        } else {
            ["6", "7", "8", "9", "10", "11", "12", "13"]
        };
        for (i, pad) in analog_pads.into_iter().enumerate() {
            let p = pin(pad);
            assert_eq!(p.name, format!("PA{i}"));
            let input = format!("ADC_IN{i}");
            assert!(
                p.functions
                    .iter()
                    .any(|f| f.name == input && f.electrical == "input")
            );
        }
        assert_eq!(
            pins.iter()
                .flat_map(|p| &p.functions)
                .filter(|f| f.name.starts_with("ADC_IN"))
                .count(),
            9
        );
    }
    match name {
        "P8X32A-D40" | "P8X32A-M44" | "P8X32A-Q44" => {
            let (total, boe, reset, xi, xo) = match name {
                "P8X32A-D40" => (40, "10", "11", "30", "31"),
                "P8X32A-M44" => {
                    verify("45", "VSS", "power_in");
                    (45, "6", "7", "28", "29")
                }
                _ => (44, "6", "7", "28", "29"),
            };
            assert_eq!(pins.len(), total);
            verify(boe, "~{BOE}", "input");
            verify(reset, "~{RES}", "bidirectional");
            verify(xi, "XI", "input");
            verify(xo, "XO", "output");
            let banks = if total == 40 {
                [(1, 0, 8), (13, 8, 16), (33, 24, 8), (0, 0, 0), (0, 0, 0)]
            } else {
                [(1, 4, 4), (9, 8, 8), (19, 16, 8), (31, 24, 8), (41, 0, 4)]
            };
            for (pad, gpio, count) in banks {
                for offset in 0..count {
                    verify(
                        &(pad + offset).to_string(),
                        &format!("P{}", gpio + offset),
                        "bidirectional",
                    );
                }
            }
        }
        "PY32F002AF15P" => {
            assert_eq!(pins.len(), 20);
            verify("1", "VSS", "power_in");
            verify("20", "VCC", "power_in");
            verify("5", "PB6", "bidirectional");
            assert!(
                pin("5")
                    .functions
                    .iter()
                    .any(|f| f.name == "PF4" && f.electrical == "bidirectional")
            );
        }
        "PY32F002AW15U" => {
            assert_eq!(pins.len(), 17);
            verify("15", "VCC", "power_in");
            verify("17", "VSS", "power_in");
            assert!(
                pins.iter()
                    .flat_map(|p| &p.functions)
                    .all(|f| f.name != "BOOT0")
            );
        }
        _ => panic!("unchecked package {name}"),
    }
}
