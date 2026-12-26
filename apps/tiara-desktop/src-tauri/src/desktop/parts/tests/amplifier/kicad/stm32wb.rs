use tiara_parts::Component;

const LIB: &str = "MCU_ST_STM32WB";

pub(super) fn bonds(name: &str) -> Option<&'static [&'static [&'static str]]> {
    Some(match name {
        "STM32WB10CCUx" | "STM32WB30CEUxA" | "STM32WB50CGUx" => &[&["32", "49"]],
        "STM32WB15CCYx" => &[&["C3", "D6", "F5"], &["F4", "G1", "G3"]],
        "STM32WBA55UEIx" | "STM32WBA55UGIx" => &[&["A7", "B7"], &["D4", "D6", "E3", "E5"]],
        _ if name.starts_with("STM32WB55V") && name.ends_with("Yx") => {
            &[&["B2", "B9", "J5", "J9"], &["J4", "K1", "K2", "K3"]]
        }
        _ if name.starts_with("STM32WB55V") && name.ends_with("Qx") => &[
            &[
                "B8", "B12", "C11", "E5", "E7", "E9", "F3", "G5", "G9", "J5", "J7", "J9", "J11",
                "K4", "K6", "M7",
            ],
            &["G12", "G13"],
            &[
                "K8", "K10", "L7", "L8", "L9", "L10", "L11", "M8", "M10", "M11", "M12", "N8", "N11",
            ],
        ],
        _ => return None,
    })
}

#[test]
fn kicad_stm32wb_keeps_radio_grounds_and_package_specific_gpio() -> Result<(), String> {
    super::check_libraries([(LIB, 40)], check_part)
}

fn check_part(component: &Component, name: &str, style: u16) {
    let (pads, ports) = match name {
        "STM32WB15CCUxE" => (49, 36),
        "STM32WB15CCYx" => (49, 26),
        _ if name.starts_with("STM32WB0") || name.ends_with("KEUx") || name.ends_with("KGUx") => {
            (33, 20)
        }
        _ if name.starts_with("STM32WB55R") => (69, 49),
        _ if name.ends_with("Yx") => (100, 72),
        _ if name.ends_with("Qx") => (129, 72),
        _ if name.ends_with("Fx") => (41, 20),
        _ if name.ends_with("Ix") => (59, 35),
        _ if name.starts_with("STM32WBA55C") => (49, 31),
        _ if name.starts_with("STM32WBA") => (49, 35),
        _ => (49, 30),
    };
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    assert_eq!(pins.len(), pads, "{name}");
    assert_eq!(
        pins.iter().filter(|p| p.name.starts_with('P')).count(),
        ports
    );
    assert!(
        component
            .field("Description")
            .contains(&format!("{ports} GPIO"))
    );
    let has = |number: &str, label: &str, role: &str| {
        pins.iter()
            .any(|p| p.number == number && p.name == label && p.electrical == role && !p.hidden)
    };
    let functions = |label: &str, role: &str| {
        pins.iter()
            .flat_map(|p| &p.functions)
            .filter(|f| f.name == label && f.electrical == role)
            .count()
    };
    if name.starts_with("STM32WB0") {
        let audio = matches!(name, "STM32WB06KCVx" | "STM32WB07KCVx");
        assert!(has("33", "VSS", "power_in"));
        assert!(has(if audio { "23" } else { "26" }, "VSSSD", "power_in"));
        assert!(has(
            if audio { "26" } else { "29" },
            "~{RSTN}",
            "bidirectional"
        ));
        assert!(has("32", "VDD1", "power_in") && has("13", "VDD2", "power_in"));
        let pb14 = pins
            .iter()
            .find(|p| p.name == "PB14")
            .unwrap_or_else(|| panic!("{name} lacks PB14"));
        assert!(pb14.functions.iter().all(|f| f.name != "I2C1_SDA"));
        assert!(
            pb14.functions
                .iter()
                .any(|f| f.name == if audio { "I2C2_SDA" } else { "I2C1_SMBA" })
        );
    } else {
        assert_eq!(functions("BOOT0", "input"), 1);
        assert!(
            pins.iter()
                .any(|p| p.name == "~{NRST}" && p.electrical == "bidirectional")
        );
        if name.starts_with("STM32WBA") {
            assert_eq!(functions("EVENTOUT", "output"), ports);
            assert_eq!(functions("DEBUG_NJTRST", "input"), 1);
        } else {
            assert_eq!(functions("CM4_EVENTOUT", "output"), ports);
            for terminal in ["AT0", "AT1"] {
                assert!(
                    pins.iter()
                        .any(|p| p.name == terminal && p.hidden && p.electrical == "no_connect")
                );
            }
        }
    }
}

#[test]
fn kicad_stm32wb_switches_serial_radio_and_clock_functions() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            (
                "STM32WB05KZVx",
                &[
                    ("19", "I2C1_SMBA", "bidirectional"),
                    ("2", "TIM16_BK", "bidirectional"),
                    ("11", "RADIO_TX_SEQUENCE", "output"),
                ],
            ),
            (
                "STM32WB06KCVx",
                &[
                    ("6", "BOOT", "input"),
                    ("11", "TIM1_BKIN", "input"),
                    ("18", "TIM1_CH4N", "output"),
                    ("19", "I2C2_SDA", "bidirectional"),
                ],
            ),
            (
                "STM32WB07KCVx",
                &[
                    ("18", "I2C1_SMBA", "bidirectional"),
                    ("30", "ADC1_PGA_VBIAS_MIC", "power_out"),
                ],
            ),
            ("STM32WB09KEVx", &[("19", "I2C1_SMBA", "bidirectional")]),
            (
                "STM32WB15CCUxE",
                &[
                    ("7", "PB11", "bidirectional"),
                    ("39", "SYS_JTMS-SWDIO", "bidirectional"),
                ],
            ),
            (
                "STM32WB55VCQx",
                &[
                    ("B1", "SAI1_CK1", "output"),
                    ("B7", "TSC_SYNC", "input"),
                    ("L1", "VREFBUF_OUT", "power_out"),
                ],
            ),
            (
                "STM32WBA55HEFx",
                &[
                    ("C8", "PTA_GRANT", "input"),
                    ("F5", "DEBUG_NJTRST", "input"),
                    ("F13", "AUDIOCLK", "input"),
                ],
            ),
            (
                "STM32WBA55UEIx",
                &[
                    ("C7", "BOOT0", "input"),
                    ("F3", "PWR_CSLEEP", "output"),
                    ("F6", "PTA_STATUS", "output"),
                ],
            ),
        ],
    )
}
