use tiara_parts::Component;

const LIB: &str = "MCU_Microchip_AVR";

pub(super) fn bonds(name: &str) -> Option<&'static [&'static [&'static str]]> {
    let (model, package) = name.strip_prefix("AT90")?.split_once('-')?;
    Some(match (model, package) {
        ("CAN32" | "CAN64" | "CAN128", "16A") => &[&["21", "52"], &["22", "53"]],
        ("CAN32" | "CAN64" | "CAN128", "16M") => &[&["21", "52"], &["22", "53", "65"]],
        ("USB646" | "USB647" | "USB1286" | "USB1287", "A") => &[&["21", "52"], &["22", "53", "63"]],
        ("USB646" | "USB647" | "USB1286" | "USB1287", "M") => {
            &[&["21", "52"], &["22", "53", "63", "65"]]
        }
        ("PWM1", "16M") => &[&["5", "33"]],
        ("USB82" | "USB162", "16M") => &[&["3", "33"]],
        _ => return None,
    })
}

#[test]
fn kicad_at90_keep_usb_modes_and_bus_wiring_across_packages() -> Result<(), String> {
    super::check_libraries([(LIB, 19)], check)
}

#[test]
fn kicad_at90_select_peripheral_and_programming_signals() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            (
                "AT90CAN128-16M",
                &[
                    ("2", "PDI", "input"),
                    ("3", "PDO", "output"),
                    ("30", "TXCAN", "output"),
                    ("31", "RXCAN", "input"),
                ],
            ),
            (
                "AT90PWM1-16M",
                &[
                    ("1", "PDO", "output"),
                    ("2", "PDI", "input"),
                    ("12", "SCK_A", "bidirectional"),
                    ("27", "PSCOUT11", "output"),
                ],
            ),
            (
                "AT90PWM1-16S",
                &[
                    ("4", "MISO_A", "bidirectional"),
                    ("5", "MOSI_A", "bidirectional"),
                    ("22", "ADC6", "input"),
                ],
            ),
            (
                "AT90USB162-16A",
                &[
                    ("12", "~{RTS}", "output"),
                    ("13", "~{CTS}", "input"),
                    ("29", "SCK", "bidirectional"),
                    ("30", "SDATA", "bidirectional"),
                ],
            ),
            (
                "AT90USB1287-M",
                &[
                    ("2", "UVCON", "output"),
                    ("9", "UID", "input"),
                    ("12", "PDI", "input"),
                    ("13", "PDO", "output"),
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
    let has = |n: &str, label: &str, role: &str| {
        pin(n)
            .functions
            .iter()
            .any(|f| f.name == label && f.electrical == role)
    };
    if name.starts_with("AT90PWM") {
        let (pdo, pdi) = if name.ends_with('M') {
            ("1", "2")
        } else {
            ("4", "5")
        };
        assert!(has(pdo, "PDO", "output"));
        assert!(has(pdi, "PDI", "input"));
        assert!(
            pins.iter()
                .flat_map(|p| &p.functions)
                .all(|f| !matches!(f.name.as_str(), "TXD" | "RXD" | "XCK"))
        );
    } else if name.starts_with("AT90CAN") {
        verify("63", "GND", "power_in");
        assert!(has("30", "TXCAN", "output"));
        assert!(has("31", "RXCAN", "input"));
    } else if pins.len() < 64 {
        verify("29", "D+", "bidirectional");
        verify("30", "D-", "bidirectional");
        assert!(has("29", "SCK", "bidirectional"));
        assert!(has("30", "SDATA", "bidirectional"));
    } else {
        let host = name.starts_with("AT90USB647-") || name.starts_with("AT90USB1287-");
        verify("4", "D-", "bidirectional");
        verify("5", "D+", "bidirectional");
        verify("8", "VBUS", "input");
        assert_eq!(has("9", "UID", "input"), host);
        assert_eq!(has("2", "UVCON", "output"), host);
    }
}
