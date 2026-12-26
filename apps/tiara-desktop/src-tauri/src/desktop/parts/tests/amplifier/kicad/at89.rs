use tiara_parts::Component;

const LIB: &str = "MCU_Microchip_8051";

#[test]
fn kicad_at89_keep_port_and_crystal_wiring_across_packages() -> Result<(), String> {
    super::check_libraries([(LIB, 15)], check)
}

#[test]
fn kicad_at89_select_programming_and_external_bus_signals() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            (
                "AT89C2051-12P",
                &[
                    ("12", "AIN0", "input"),
                    ("13", "AIN1", "input"),
                    ("6", "~{INT0}", "input"),
                ],
            ),
            (
                "AT89C4051-24S",
                &[
                    ("2", "RXD", "input"),
                    ("3", "TXD", "output"),
                    ("9", "T1", "input"),
                ],
            ),
            (
                "AT89S4051-24P",
                &[
                    ("17", "MOSI", "input"),
                    ("18", "MISO", "output"),
                    ("19", "SCK", "input"),
                    ("9", "PWM", "output"),
                ],
            ),
            (
                "AT89x51xxA",
                &[
                    ("1", "MOSI", "input"),
                    ("2", "MISO", "output"),
                    ("3", "SCK", "input"),
                ],
            ),
            (
                "AT89x51xxJ",
                &[
                    ("18", "~{WR}", "output"),
                    ("19", "~{RD}", "output"),
                    ("24", "A8", "output"),
                    ("43", "AD0", "bidirectional"),
                ],
            ),
            (
                "AT89x51xxP",
                &[
                    ("30", "~{PROG}", "input"),
                    ("32", "P0.7/OD", "open_collector"),
                    ("31", "VPP", "input"),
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
    let (reset, xtal2, xtal1, mosi, miso, sck, rd) = match name {
        "AT89x51xxA" => ("4", "14", "15", "1", "2", "3", "13"),
        "AT89x51xxJ" => ("10", "20", "21", "7", "8", "9", "19"),
        "AT89x51xxP" => ("9", "18", "19", "6", "7", "8", "17"),
        _ => ("1", "4", "5", "17", "18", "19", ""),
    };
    verify(xtal2, "XTAL2", "output");
    verify(xtal1, "XTAL1", "input");
    let has = |n: &str, label: &str, role: &str| {
        pin(n)
            .functions
            .iter()
            .any(|f| f.name == label && f.electrical == role)
    };
    if rd.is_empty() {
        assert_eq!(pins.len(), 20);
        verify(reset, "RST/VPP", "input");
        assert_eq!(has("9", "PWM", "output"), name.starts_with("AT89S"));
    } else {
        // AT89S51 asserts RST after a watchdog timeout.
        verify(reset, "RST", "bidirectional");
        assert!(has(rd, "~{RD}", "output"));
    }
    if name.starts_with("AT89C") {
        assert!(
            pins.iter()
                .flat_map(|p| &p.functions)
                .all(|f| !matches!(f.name.as_str(), "MOSI" | "MISO" | "SCK"))
        );
    } else {
        assert!(has(mosi, "MOSI", "input"));
        assert!(has(miso, "MISO", "output"));
        assert!(has(sck, "SCK", "input"));
    }
}
