const LIBRARY: &str = "MCU_ST_STM8";

#[test]
fn kicad_stm8_checks_package_and_function_restrictions() -> Result<(), String> {
    super::check_libraries([(LIBRARY, 36)], check_device)
}

fn check_device(component: &tiara_parts::Component, name: &str, style: u16) {
    let desc = component.field("Description");
    assert!(
        component
            .field("Datasheet")
            .starts_with("https://www.st.com/resource/en/datasheet/")
    );
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    let has = |pad: &str, signal: &str| pins.iter().any(|p| p.number == pad && p.name == signal);
    let route = |pad: &str, signal: &str| {
        pins.iter()
            .any(|p| p.number == pad && p.functions.iter().any(|f| f.name == signal))
    };
    let any = |prefix: &str| {
        pins.iter()
            .any(|p| p.functions.iter().any(|f| f.name.starts_with(prefix)))
    };
    assert!(any("SWIM"), "{name}");
    assert_eq!(
        any("LCD_"),
        name.starts_with("STM8AL3L") || name.starts_with("STM8L152")
    );
    assert_eq!(any("CAN_"), name.starts_with("STM8S208"));
    if name.starts_with("STM8S20") {
        // DocID14733 table 6. The PD7 timer remap is specific to LQFP44.
        let (tx, rx) = match pins.len() {
            48 => ("35", "36"),
            64 => ("43", "44"),
            80 => ("52", "53"),
            _ => panic!("unexpected pin count on {name}"),
        };
        let can = name.starts_with("STM8S208");
        assert_eq!(route(tx, "CAN_TX"), can);
        assert_eq!(route(rx, "CAN_RX"), can);
        assert!(!route(&pins.len().to_string(), "TIM1_CH4"));
        let size = match (can, name.as_bytes().last()) {
            (false, Some(b'6')) => "1 kB",
            (false, Some(b'8')) => "1536 B",
            _ => "2 kB",
        };
        assert!(desc.contains(&format!(", {size} data EEPROM,")));
    }
    if name.starts_with("STM8AL") {
        let pad = match pins.len() {
            48 => "13",
            64 => "18",
            80 => "22",
            _ => panic!("unexpected automotive package on {name}"),
        };
        assert!(has(
            pad,
            if name.starts_with("STM8AL318") {
                "RES_VDD"
            } else {
                "VLCD"
            }
        ));
    }
    if name.starts_with("STM8L151") {
        assert!(
            pins.iter()
                .any(|p| p.number == "13" && p.hidden && p.electrical == "no_connect")
        );
        assert!(!route("27", "RTC_ALARM") && !route("44", "TIM2_CH1") && !route("23", "RTC_CALIB"));
    }
    if name.starts_with("STM8L152") {
        assert_eq!(desc.contains("1 kB data EEPROM"), name.ends_with("R6T"));
        assert!(has("10", "VSS") && has("30", "VSS") && has("56", "VSS"));
    }
    if name.starts_with("STM8L101") {
        assert!(!desc.contains("ADC") && !any("ADC"));
        assert_eq!(desc.contains("EEPROM"), name.contains("F3"));
        assert!(has(if name.ends_with('U') { "3" } else { "6" }, "PA3"));
    }
    if name.starts_with("STM8L") || name.starts_with("STM8AL") {
        let pa0 = if name.ends_with('P') {
            "3"
        } else if name.ends_with('U') {
            "20"
        } else if pins.len() == 80 {
            "5"
        } else {
            "1"
        };
        assert!(
            pins.iter()
                .any(|p| p.number == pa0 && p.name == "PA0" && p.electrical == "bidirectional")
        );
        assert!(route(pa0, "SWIM"));
        assert!(pins.iter().any(|p| {
            p.name == "NRST"
                && p.functions
                    .iter()
                    .any(|f| f.name == "PA1" && f.electrical == "output")
        }));
    }
}

#[test]
fn kicad_stm8_shared_pads_and_remaps_survive_reload() -> Result<(), String> {
    super::check_functions(
        LIBRARY,
        &[
            (
                "STM8S001J3M",
                &[
                    ("1", "PA1", "bidirectional"),
                    ("5", "PA3", "bidirectional"),
                    ("7", "PC4", "bidirectional"),
                    ("8", "SWIM", "bidirectional"),
                ],
            ),
            (
                "STM8S001J3M",
                &[
                    ("1", "AIN6", "input"),
                    ("5", "I2C_SDA", "bidirectional"),
                    ("7", "TIM1_CH2N", "output"),
                    ("8", "PC6", "bidirectional"),
                ],
            ),
            (
                "STM8AF6223",
                &[
                    ("10", "SPI_NSS", "bidirectional"),
                    ("13", "TIM1_CH1N", "output"),
                ],
            ),
            (
                "STM8AF6223A",
                &[
                    ("1", "SPI_NSS", "bidirectional"),
                    ("12", "AIN1", "input"),
                    ("14", "TIM1_CH2N", "output"),
                ],
            ),
            (
                "STM8AL3L89T",
                &[
                    ("41", "LCD_COM4", "output"),
                    ("49", "SPI2_NSS", "bidirectional"),
                ],
            ),
            (
                "STM8L051F3P",
                &[("3", "SWIM", "bidirectional"), ("4", "PA1", "output")],
            ),
            ("STM8L101F3P", &[("9", "COMP1_CH3", "input")]),
            ("STM8L151C3T", &[("36", "RTC_ALARM", "output")]),
            (
                "STM8L152R6T",
                &[("41", "LCD_SEG36", "output"), ("39", "DAC_OUT1", "output")],
            ),
            ("STM8S003K3T", &[("32", "TIM1_CH4", "bidirectional")]),
            ("STM8S003F3U", &[("9", "ADC_ETR", "input")]),
            ("STM8S207R8", &[("27", "TIM1_ETR", "input")]),
            (
                "STM8S208MB",
                &[("52", "CAN_TX", "output"), ("53", "CAN_RX", "input")],
            ),
        ],
    )
}
