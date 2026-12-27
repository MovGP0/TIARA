const TI: &str = "MCU_Texas";
const TRIDENT: &str = "MCU_Trident";
const RENESAS: &str = "MCU_Renesas_Synergy_S1";

#[test]
fn kicad_ti_mcu_package_pins_and_reserved_contacts() -> Result<(), String> {
    super::check_libraries(
        [(TI, 28), (TRIDENT, 1), (RENESAS, 1)],
        |part, name, style| {
            let pins: Vec<_> = part.pins.iter().filter(|p| p.style == style).collect();
            let pad = |n: &str, label: &str, role: &str| {
                pins.iter()
                    .any(|p| p.number == n && p.name == label && p.electrical == role)
            };
            let option = |n: &str, label: &str| {
                pins.iter()
                    .any(|p| p.number == n && p.functions.iter().any(|f| f.name == label))
            };
            assert!(part.field("Datasheet").starts_with("https://"));
            assert!(!part.field("Footprint").is_empty());
            match name {
                "TMS320LF2406" => {
                    let pads = pins
                        .iter()
                        .map(|p| p.number.parse::<usize>())
                        .collect::<Result<std::collections::BTreeSet<_>, _>>();
                    assert_eq!(pins.len(), 100);
                    assert_eq!(pads, Ok((1..=100).collect()));
                    assert!(pad("70", "ADCIN04", "input") && pad("72", "ADCIN03", "input"));
                    assert!(pad("47", "VDDO", "power_in"));
                    assert!(pad("86", "~{BOOT_EN}", "input"));
                    assert!(pad("42", "TP1", "no_connect") && pad("44", "TP2", "no_connect"));
                    assert!(!option("52", "QEP3") && option("60", "QEP3"));
                }
                "TMS470R1B768" => {
                    assert!(pad("75", "TDO", "output") && pad("55", "VCC", "power_in"));
                    assert!(pad("133", "FLTP2", "no_connect") && pad("134", "FLTP1", "no_connect"));
                }
                "MSP432E401Y" => assert_eq!(
                    part.field("Footprint"),
                    "Package_QFP:TQFP-128_14x14mm_P0.4mm"
                ),
                "MSPS003FxSPW20" => assert!(pad("4", "NRST", "input") && !option("12", "NRST")),
                "R7FS12878xA01CFL" => {
                    assert!(
                        pad("21", "P200", "input")
                            && pad("4", "P215", "input")
                            && pad("5", "P214", "input")
                    );
                    assert!(part.field("Description").contains("1.6-5.5 V"));
                }
                "T32CZ20B20GQ40" => {
                    assert!(pad("3", "NC", "no_connect") && pad("41", "GND", "power_in"));
                    assert!(pad("10", "VDD_ANA", "power_out") && pad("38", "VDD_DIG", "power_out"));
                    assert!(pad("6", "RFO", "output") && pad("7", "RFIP", "input"));
                }
                _ if name.starts_with("LM3") => {
                    assert!(pad("55", "VBAT", "power_in") && pad("58", "MDIO", "bidirectional"));
                }
                _ if name.starts_with("TM4C1231") || name.starts_with("LM4F110") => {
                    assert!(pad("37", "VBAT", "power_in") && pad("39", "GND", "power_in"));
                    assert!(pad("33", "~{HIB}", "output"));
                    assert!(option("28", "NMI") && !option("1", "I2C5SCL"));
                }
                _ if name.starts_with("TM4C1230") || name.starts_with("LM4F111") => {
                    assert!(option("1", "I2C5SCL"));
                }
                _ => {}
            }
        },
    )
}

#[test]
fn kicad_ti_mcu_routes_mux_choices_after_reload() -> Result<(), String> {
    super::check_functions(
        TI,
        &[
            (
                "LM3S6911-IQC50",
                &[("26", "U0RX", "input"), ("60", "LED1", "output")],
            ),
            ("LM4F111H5QR", &[("1", "I2C5SCL", "bidirectional")]),
            ("TM4C1231D5PM", &[("28", "NMI", "input")]),
            (
                "MSP432E401Y",
                &[("1", "AIN15", "input"), ("97", "SWO", "output")],
            ),
            ("MSPM0C110xS8YCJ", &[("B2", "NRST", "input")]),
            ("MSPM0C110xSRUK", &[("3", "NRST", "input")]),
            (
                "TMS320LF2406",
                &[
                    ("86", "XF", "output"),
                    ("15", "ADCSOC", "input"),
                    ("89", "TCLKINB", "input"),
                ],
            ),
            (
                "TMS470R1B768",
                &[("40", "ECLK", "output"), ("39", "INT0", "input")],
            ),
        ],
    )?;
    super::check_functions(
        TRIDENT,
        &[(
            "T32CZ20B20GQ40",
            &[
                ("22", "UART0_TX", "output"),
                ("26", "SWDIO", "bidirectional"),
            ],
        )],
    )?;
    super::check_functions(
        RENESAS,
        &[(
            "R7FS12878xA01CFL",
            &[
                ("21", "NMI", "input"),
                ("39", "DA0", "output"),
                ("48", "AN000", "input"),
            ],
        )],
    )
}
