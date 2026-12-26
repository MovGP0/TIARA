use tiara_parts::Component;

const LIB: &str = "MCU_Microchip_SAMD";

pub(super) fn bonds(name: &str) -> Option<&'static [&'static [&'static str]]> {
    match name.get(..9)? {
        "ATSAMD21E" if name.contains("L-") => Some(&[&["10", "26"]]),
        "ATSAMD21E" | "ATSAMDA1E" => Some(&[&["10", "28"]]),
        "ATSAMD21G" if name.contains("L-") => Some(&[&["18", "35", "40"]]),
        "ATSAMD21G" | "ATSAMDA1G" => Some(&[&["18", "35", "42"]]),
        "ATSAMD21J" if name.ends_with("-C") => Some(&[&["A5", "C8", "H4", "H8"]]),
        "ATSAMD21J" | "ATSAMDA1J" | "ATSAMD51J" => Some(&[&["22", "33", "47", "54"]]),
        _ => None,
    }
}

#[test]
fn kicad_samd_preserves_package_pads_and_variant_functions() -> Result<(), String> {
    super::check_libraries([(LIB, 87)], check)
}

#[test]
fn kicad_samd_selects_gpio_in_place_of_reset_and_routes_usb() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            (
                "ATSAMD09C13A-SS",
                &[
                    ("2", "XIN32", "input"),
                    ("3", "XOUT", "output"),
                    ("6", "PA28", "bidirectional"),
                    ("14", "VREFB", "input"),
                ],
            ),
            (
                "ATSAMD10C14A-SS",
                &[
                    ("7", "SWCLK", "input"),
                    ("8", "SWDIO", "bidirectional"),
                    ("13", "DAC_VOUT", "output"),
                ],
            ),
            (
                "ATSAMD11D14A-M",
                &[
                    ("18", "PA28", "bidirectional"),
                    ("21", "USB_DM", "bidirectional"),
                    ("22", "USB_DP", "bidirectional"),
                ],
            ),
            (
                "ATSAMD11D14A-U",
                &[
                    ("A1", "DAC_VOUT", "output"),
                    ("C1", "USB_DP", "bidirectional"),
                    ("D1", "USB_DM", "bidirectional"),
                    ("E2", "PA28", "bidirectional"),
                ],
            ),
        ],
    )
}

#[test]
fn kicad_samd_selects_timer_comparator_and_package_specific_functions() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            (
                "ATSAMD21E17D-A",
                &[
                    ("3", "TCC3_WO0", "bidirectional"),
                    ("8", "I2S_SD0", "bidirectional"),
                    ("23", "USB_DM", "bidirectional"),
                ],
            ),
            (
                "ATSAMD21E17L-M",
                &[
                    ("1", "TCC3_WO0", "bidirectional"),
                    ("3", "AC1_AIN0", "input"),
                    ("5", "VREFB", "input"),
                ],
            ),
            (
                "ATSAMD21J17D-C",
                &[
                    ("B4", "SWDIO", "bidirectional"),
                    ("C3", "DAC_VOUT", "output"),
                    ("D8", "USB_DP", "bidirectional"),
                    ("E8", "USB_DM", "bidirectional"),
                ],
            ),
            (
                "ATSAMDA1J16B-A",
                &[
                    ("13", "VREFB", "input"),
                    ("39", "TC6_WO0", "bidirectional"),
                    ("45", "USB_DM", "bidirectional"),
                ],
            ),
            (
                "ATSAMD51J19A-M",
                &[
                    ("32", "XOUT0", "output"),
                    ("57", "SWCLK", "input"),
                    ("64", "VBAT", "power_in"),
                ],
            ),
        ],
    )
}

fn check(component: &Component, name: &str, style: u16) {
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    let verify = |n: &str, label: &str, role: &str| {
        let p = pins
            .iter()
            .find(|p| p.number == n)
            .unwrap_or_else(|| panic!("{name} pad {n}"));
        assert_eq!(p.name, label, "{name} pad {n}");
        assert_eq!(p.electrical, role, "{name} pad {n}");
        assert!(!p.hidden, "{name} pad {n}");
    };
    let has = |prefix: &str| {
        pins.iter()
            .flat_map(|p| &p.functions)
            .any(|f| f.name.starts_with(prefix))
    };
    let qfn = name.ends_with("-M");
    let low_pin_count = name.starts_with("ATSAMD09")
        || name.starts_with("ATSAMD10")
        || name.starts_with("ATSAMD11");
    if low_pin_count {
        let (count, reset) = if qfn {
            verify("25", "EP", "passive");
            (25, "18")
        } else if name.ends_with("-U") {
            (20, "E2")
        } else if name.starts_with("ATSAMD09C")
            || name.starts_with("ATSAMD10C")
            || name.starts_with("ATSAMD11C")
        {
            (14, "6")
        } else {
            (20, "11")
        };
        assert_eq!(pins.len(), count);
        verify(reset, "~{RST}", "input");
        assert!(has("PA28"));
        assert_eq!(has("DAC_VOUT"), !name.starts_with("ATSAMD09"));
        assert_eq!(has("USB_DM"), name.starts_with("ATSAMD11"));
        return;
    }
    let analog = name.contains("L-");
    assert_eq!(has("USB_DM"), !analog, "{name}");
    assert_eq!(has("USB_DP"), !analog, "{name}");
    if name.starts_with("ATSAMD51") {
        verify("53", "VDDCORE", "power_out");
        verify("55", "VSW", "power_out");
    } else {
        assert_eq!(has("AC1_"), analog, "{name}");
        assert_eq!(
            has("TCC3_"),
            name.contains("17D-") || name.contains("17L-"),
            "{name}"
        );
        assert_eq!(has("I2S_"), !analog, "{name}");
    }
    let leads = match name.get(..9) {
        Some("ATSAMD21E" | "ATSAMDA1E") => {
            verify(if analog { "27" } else { "29" }, "VDDCORE", "power_out");
            assert!(!has("SERCOM4_") && !has("SERCOM5_"));
            32
        }
        Some("ATSAMD21G" | "ATSAMDA1G") => {
            verify(if analog { "41" } else { "43" }, "VDDCORE", "power_out");
            assert_eq!(has("TC7_"), analog);
            48
        }
        Some("ATSAMD21J" | "ATSAMDA1J") => {
            verify(
                if name.ends_with("-C") { "A4" } else { "55" },
                "VDDCORE",
                "power_out",
            );
            64
        }
        Some("ATSAMD51J") => 64,
        _ => panic!("unchecked package {name}"),
    };
    assert_eq!(pins.len(), leads + usize::from(qfn));
    if qfn {
        match leads {
            32 => verify("33", "GND_EP", "power_in"),
            48 => verify("49", "EP", "passive"),
            _ => verify("65", "EP", "passive"),
        }
    }
}
