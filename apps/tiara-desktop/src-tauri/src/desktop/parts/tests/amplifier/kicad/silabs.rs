use tiara_parts::Component;

const LIB: &str = "MCU_SiliconLabs";

pub(super) fn package_bonds(name: &str) -> Option<&'static [&'static [&'static str]]> {
    match name {
        "C8051F321-GM" => Some(&[&["3", "29"]]),
        "C8051F381-GM" | "C8051F383-GM" | "C8051F385-GM" | "C8051F387-GM" | "C8051F38C-GM" => {
            Some(&[&["3", "33"]])
        }
        n if n.starts_with("EFM8BB10") && n.ends_with("QFN20") => Some(&[&["3", "12", "21"]]),
        "EFM8UB30F40G-A-QFN20" => Some(&[&["3", "12", "21"]]),
        "EFM8UB31F40G-A-QFN24" => Some(&[&["2", "25"]]),
        "EFM32G230F128G-E-QFN64" => Some(&[&["8", "26", "55"], &["23", "27"]]),
        n if n.starts_with("EFM32HG108") || n.starts_with("EFM32ZG") => {
            Some(&[&["2", "22"], &["9", "12"]])
        }
        _ => None,
    }
}

#[test]
fn kicad_silabs_keeps_both_styles_wired_by_package() -> Result<(), String> {
    super::check_libraries([(LIB, 48)], |component, name, style| {
        if name.starts_with("C8051F3") {
            check_usb(component, name, style);
        } else if name.starts_with("EFM8BB10") {
            check_busy_bee(component, name, style);
        } else if name.starts_with("EFM8LB") || name.starts_with("EFM8UB") {
            check_laser_and_universal(component, name, style);
        } else {
            check_gecko(component, name, style);
        }
    })
}

fn check_usb(component: &Component, name: &str, style: u16) {
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    let wide = matches!(
        name,
        "C8051F380-GQ" | "C8051F382-GQ" | "C8051F384-GQ" | "C8051F386-GQ"
    );
    let small = name == "C8051F321-GM";
    let analog = !["C8051F384", "C8051F385", "C8051F386", "C8051F387"]
        .iter()
        .any(|s| name.starts_with(s));
    let (pads, ports) = match (wide, small, name.ends_with("-GM")) {
        (true, _, _) => (48, 40),
        (_, true, _) => (29, 21),
        (_, _, true) => (33, 25),
        _ => (32, 25),
    };
    assert_eq!(pins.len(), pads, "{name}");
    assert_eq!(
        pins.iter().filter(|p| p.name.starts_with('P')).count(),
        ports
    );
    let has = |label: &str| {
        pins.iter()
            .any(|p| p.functions.iter().any(|f| f.name == label))
    };
    assert_eq!(has("CNVSTR"), analog);
    assert_eq!(has("VREF_IN"), analog);
    assert_eq!(has("AMX0P.0"), analog);
    assert_eq!(has("AMX0N.12"), analog && !small);
    assert_eq!(has("AMX0P.17"), analog && !name.starts_with("C8051F32"));
    assert_eq!(has("ALE"), wide);
    assert_eq!(has("C2D"), !wide);
    assert_eq!(
        pins.iter().any(|p| p.number == "14" && p.name == "C2D"),
        wide
    );
    assert!(
        pins.iter()
            .any(|p| p.number == if wide { "13" } else { "9" }
                && p.name == "~{RST}"
                && p.electrical == "bidirectional")
    );
    assert_eq!(
        component.field("Description").contains("10-bit ADC"),
        analog
    );
}

fn check_busy_bee(component: &Component, name: &str, style: u16) {
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    let (count, ports, adc, nc) = if name.ends_with("QFN20") {
        (21, 16, 15, 0)
    } else if name.ends_with("QSOP24") {
        (24, 18, 16, 3)
    } else {
        (16, 13, 12, 0)
    };
    assert_eq!(pins.len(), count);
    assert_eq!(
        pins.iter().filter(|p| p.name.starts_with('P')).count(),
        ports
    );
    assert_eq!(
        pins.iter()
            .flat_map(|p| &p.functions)
            .filter(|f| f.name.starts_with("ADC0."))
            .count(),
        adc
    );
    assert_eq!(
        pins.iter()
            .filter(|p| p.hidden && p.electrical == "no_connect")
            .count(),
        nc
    );
    let desc = component.field("Description");
    assert_eq!(desc.contains("256 B RAM"), name.contains("F2"));
    assert_eq!(desc.contains("automotive"), name.contains("A-A-"));
    assert_eq!(desc.contains("EOL"), name.ends_with("QSOP24"));
    assert_eq!(
        desc.contains("NRND"),
        name.contains("F4I") || name.contains("F4A")
    );
}

#[test]
fn kicad_silabs_usb_routes_regulator_debug_and_adc_by_pin_count() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            (
                "C8051F321-GM",
                &[
                    ("6", "VDD_REG", "power_out"),
                    ("9", "C2CK", "bidirectional"),
                    ("10", "C2D", "bidirectional"),
                    ("11", "AMX0N.11", "input"),
                    ("23", "VREF_OUT", "output"),
                ],
            ),
            (
                "C8051F381-GM",
                &[
                    ("2", "AMX0P.17", "input"),
                    ("26", "AMX0N.0", "input"),
                    ("28", "CNVSTR", "input"),
                    ("31", "XTAL2", "output"),
                ],
            ),
            (
                "C8051F380-GQ",
                &[
                    ("2", "TX0", "output"),
                    ("15", "AMX0P.34", "input"),
                    ("38", "AMX0P.0", "input"),
                    ("41", "VREF_IN", "input"),
                    ("42", "CNVSTR", "input"),
                    ("48", "XTAL1", "input"),
                ],
            ),
            (
                "C8051F386-GQ",
                &[
                    ("15", "AD7", "bidirectional"),
                    ("23", "A15", "output"),
                    ("38", "A0", "output"),
                    ("39", "~{WR}", "output"),
                    ("40", "~{RD}", "output"),
                    ("43", "ALE", "output"),
                ],
            ),
        ],
    )
}

#[test]
fn kicad_silabs_busy_bee_soic_changes_the_comparator_number() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            (
                "EFM8BB10F2A-A-QFN20",
                &[
                    ("1", "AGND", "passive"),
                    ("2", "VREF", "passive"),
                    ("7", "ADC0.14", "input"),
                    ("16", "CMP0N.6", "input"),
                ],
            ),
            (
                "EFM8BB10F8G-A-QSOP24",
                &[
                    ("8", "C2D", "bidirectional"),
                    ("9", "ADC0.15", "input"),
                    ("20", "CMP0P.6", "input"),
                    ("23", "EXTCLK", "input"),
                ],
            ),
            (
                "EFM8BB10F8I-A-SOIC16",
                &[
                    ("6", "C2CK", "input"),
                    ("8", "CMP1P.5", "input"),
                    ("12", "CMP1N.1", "input"),
                    ("13", "CMP1P.0", "input"),
                    ("15", "TX0", "output"),
                ],
            ),
        ],
    )
}

fn check_laser_and_universal(component: &Component, name: &str, style: u16) {
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    let laser = name.starts_with("EFM8LB");
    let (pads, ports, adc) = if laser {
        (32, 28, 20)
    } else if name.ends_with("QFN20") {
        (21, 13, 12)
    } else if name.ends_with("QFN24") {
        (25, 17, 16)
    } else {
        (24, 17, 16)
    };
    assert_eq!(pins.len(), pads);
    assert_eq!(
        pins.iter().filter(|p| p.name.starts_with('P')).count(),
        ports
    );
    assert_eq!(
        pins.iter()
            .flat_map(|p| &p.functions)
            .filter(|f| f.name.starts_with("ADC0."))
            .count(),
        adc
    );
    assert!(
        pins.iter()
            .any(|p| p.name == "~{RST}" && p.electrical == "bidirectional")
    );
    if laser {
        let ram = if name.contains("F64") {
            "4352 B RAM"
        } else {
            "2304 B RAM"
        };
        assert!(component.field("Description").contains(ram));
        for (i, pad) in ["10", "9", "8", "7"].into_iter().enumerate() {
            assert!(pins.iter().any(
                |p| p.number == pad && p.functions.iter().any(|f| f.name == format!("DAC{i}"))
            ));
        }
    } else {
        assert!(component.field("Datasheet").contains("efm8ub3-datasheet"));
        assert!(
            pins.iter()
                .any(|p| p.name == "P2.1" && p.functions.iter().any(|f| f.name == "VBUS"))
        );
        assert_eq!(pins.iter().any(|p| p.name == "VIO"), pads != 21);
        // Figure 6.1 resolves the repeated pad 12 in the QSOP table.
        if pads == 24 {
            assert!(pins.iter().any(|p| p.number == "12" && p.name == "P2.0"));
            assert!(pins.iter().any(|p| p.number == "14" && p.name == "P1.5"));
        }
    }
}

#[test]
fn kicad_silabs_laser_bee_maps_c2_analog_and_logic_routes() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            (
                "EFM8LB12F32E-C-QFP32",
                &[
                    ("5", "C2CK", "input"),
                    ("6", "C2D", "bidirectional"),
                    ("10", "DAC0", "output"),
                    ("12", "CLU3OUT", "output"),
                    ("16", "I2C0_SCL", "bidirectional"),
                    ("25", "CMP1P.1", "input"),
                ],
            ),
            (
                "EFM8LB12F64E-C-QFP32",
                &[
                    ("7", "DAC3", "output"),
                    ("11", "ADC0.19", "input"),
                    ("17", "I2C0_SDA", "bidirectional"),
                    ("29", "UART0_TX", "output"),
                    ("32", "ADC0.0", "input"),
                ],
            ),
        ],
    )
}

#[test]
fn kicad_silabs_universal_bee_keeps_vbus_sense_separate_from_regulator() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            (
                "EFM8UB31F40G-A-QSOP24",
                &[
                    ("8", "VDD_REG", "power_out"),
                    ("10", "VBUS", "input"),
                    ("12", "C2D", "bidirectional"),
                    ("14", "ADC0.13", "input"),
                    ("23", "UART1_TX", "output"),
                ],
            ),
            (
                "EFM8UB31F40G-A-QFN24",
                &[
                    ("6", "VDD_REG", "power_out"),
                    ("8", "ADC0.24", "input"),
                    ("11", "CMP1P.6", "input"),
                    ("20", "UART1_RX", "input"),
                ],
            ),
            (
                "EFM8UB30F40G-A-QFN20",
                &[
                    ("8", "VBUS", "input"),
                    ("9", "C2CK", "input"),
                    ("10", "C2D", "bidirectional"),
                    ("16", "CNVSTR", "input"),
                    ("18", "CLU1OUT", "output"),
                ],
            ),
        ],
    )
}

fn check_gecko(component: &Component, name: &str, style: u16) {
    let desc = component.field("Description");
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    let has = |label: &str| {
        pins.iter()
            .flat_map(|p| &p.functions)
            .any(|f| f.name == label)
    };
    if name.starts_with("EFR32") {
        assert_eq!(pins.len(), 49);
        assert!(desc.contains("Cortex-M33"));
        for (number, label, kind) in [
            ("16", "SUBG_I1", "input"),
            ("19", "SUBG_O0", "output"),
            ("26", "PA01", "bidirectional"),
            ("33", "PA08", "bidirectional"),
            ("37", "VREGSW", "power_out"),
            ("43", "PD05", "bidirectional"),
        ] {
            assert!(
                pins.iter()
                    .any(|p| p.number == number && p.name == label && p.electrical == kind)
            );
        }
    } else if name.starts_with("EFM32G") {
        assert_eq!(pins.len(), 65);
        assert!(desc.contains("Cortex-M3") && desc.contains("16 kB RAM"));
        assert!(pins.iter().any(|p| p.number == "7" && p.name == "PA6"));
        assert!(has("ACMP0_CH3"));
    } else {
        assert_eq!(pins.len(), 25);
        assert!(desc.contains("Cortex-M0+"));
        let usb = name.starts_with("EFM32HG308");
        let analog = name.starts_with("EFM32ZG110");
        let ram = if usb || name.contains("F64") {
            8
        } else if name.contains("F4-") || name.contains("F8-") {
            2
        } else {
            4
        };
        assert!(desc.contains(&format!("{ram} kB RAM")), "{name}");
        assert_eq!(has("ADC0_CH6"), analog);
        assert_eq!(has("IDAC0_OUT"), analog);
        assert_eq!(has("US0_CLK"), name.starts_with("EFM32HG"));
        assert_eq!(has("USB_DM"), usb);
        assert_eq!(has("USB_DP"), usb);
        assert_eq!(has("USB_DMPU"), usb);
        assert_eq!(
            pins.iter()
                .any(|p| p.number == "16" && p.name == "USB_VREGO" && p.electrical == "power_out"),
            usb
        );
    }
}

#[test]
fn kicad_silabs_gecko_pin_functions_follow_device_tables() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            (
                "EFM32G230F128G-E-QFN64",
                &[
                    ("7", "LEU1_RX", "input"),
                    ("9", "ACMP0_CH0", "input"),
                    ("21", "DAC0_OUT0", "output"),
                    ("50", "DBG_SWDIO", "bidirectional"),
                ],
            ),
            (
                "EFM32HG108F64G-C-QFN24",
                &[
                    ("13", "ACMP0_O", "output"),
                    ("14", "I2C0_SCL", "bidirectional"),
                ],
            ),
            (
                "EFM32HG308F32G-C-QFN24",
                &[
                    ("1", "USB_DMPU", "output"),
                    ("17", "USB_DM", "bidirectional"),
                    ("18", "USB_DP", "bidirectional"),
                ],
            ),
            (
                "EFM32ZG108F8-B-QFN24",
                &[
                    ("13", "US1_RX", "bidirectional"),
                    ("19", "DBG_SWCLK", "input"),
                ],
            ),
            (
                "EFM32ZG110F4-B-QFN24",
                &[
                    ("8", "IDAC0_OUT", "output"),
                    ("13", "ADC0_CH6", "input"),
                    ("14", "ADC0_CH7", "input"),
                ],
            ),
            (
                "EFR32xG23xxxxF512xM48",
                &[
                    ("26", "GPIO.SWCLK", "input"),
                    ("27", "GPIO.SWDIO", "bidirectional"),
                    ("29", "GPIO.TRACECLK", "output"),
                    ("43", "LCD.COM3", "output"),
                    ("48", "LFXO.LFXTAL_O", "output"),
                ],
            ),
        ],
    )
}
