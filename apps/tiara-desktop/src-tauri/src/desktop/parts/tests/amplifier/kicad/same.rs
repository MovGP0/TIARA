use tiara_parts::Component;

const LIB: &str = "MCU_Microchip_SAME";

pub(super) fn bonds(name: &str) -> Option<&'static [&'static [&'static str]]> {
    match name.get(..9)? {
        "ATSAME51J" | "ATSAME53J" => Some(&[&["22", "33", "47", "54"]]),
        "ATSAME54N" => Some(&[&["24", "31", "38", "50", "62", "76", "90"]]),
        "ATSAME70J" => Some(&[&["6", "14", "31"], &["10", "42", "58"], &["13", "24", "61"]]),
        "ATSAME70N" => Some(&[
            &["3", "7", "8", "10", "29", "67"],
            &["18", "22", "39", "76"],
            &["19", "28", "68", "81"],
        ]),
        "ATSAME70Q" => Some(&[
            &["29", "33", "50", "81", "107"],
            &["30", "43", "72", "80", "96"],
            &["44", "61", "95", "115", "135", "138"],
        ]),
        _ => None,
    }
}

#[test]
fn kicad_same_preserves_package_supplies_and_reset() -> Result<(), String> {
    super::check_libraries([(LIB, 16)], check)
}

#[test]
fn kicad_same_selects_package_specific_functions() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            (
                "ATSAME51J19A-A",
                &[
                    ("1", "XIN32", "input"),
                    ("25", "CAN1_TX", "output"),
                    ("45", "USB_DM", "bidirectional"),
                    ("64", "VBAT", "power_in"),
                ],
            ),
            (
                "ATSAME53J20A-M",
                &[
                    ("28", "GMDIO", "bidirectional"),
                    ("31", "GTXCK", "input"),
                    ("57", "SWCLK", "input"),
                    ("58", "SWDIO", "bidirectional"),
                ],
            ),
            (
                "ATSAME54N19A-A",
                &[
                    ("71", "SDHC1_SDCK", "output"),
                    ("72", "CAN0_TX", "output"),
                    ("82", "TRACEDATA3", "output"),
                    ("85", "SWO", "output"),
                ],
            ),
            (
                "ATSAME70J19A-AN",
                &[
                    ("1", "GREFCK", "input"),
                    ("2", "UTXD3", "output"),
                    ("55", "UTXD4", "output"),
                    ("54", "CRSDV", "input"),
                ],
            ),
            (
                "ATSAME70N20A-AN",
                &[
                    ("51", "CANRX1", "input"),
                    ("57", "SWDIO", "bidirectional"),
                    ("61", "ERASE", "input"),
                    ("63", "SWCLK", "input"),
                ],
            ),
            (
                "ATSAME70Q21A-AN",
                &[
                    ("17", "CANRX1", "input"),
                    ("65", "SPI0_MISO", "bidirectional"),
                    ("126", "CRSDV", "input"),
                    ("144", "DAC0", "output"),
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
    match name.get(..9) {
        Some("ATSAME51J" | "ATSAME53J") => {
            if name.starts_with("ATSAME53") {
                assert_eq!(pins.len(), 65);
                verify("65", "EP", "passive");
            } else {
                assert_eq!(pins.len(), 64);
            }
            verify("21", "VDDIOB", "power_in");
            verify("52", "~{RESET}", "input");
            verify("53", "VDDCORE", "power_out");
            verify("55", "VSW", "power_out");
        }
        Some("ATSAME54N") => {
            assert_eq!(pins.len(), 100);
            verify("25", "VDDIOB", "power_in");
            verify("30", "VDDIOB", "power_in");
            verify("88", "~{RESET}", "input");
            verify("89", "VDDCORE", "power_out");
            verify("91", "VSW", "power_out");
        }
        Some("ATSAME70J") => {
            assert_eq!(pins.len(), 64);
            verify("3", "VDDOUT", "power_out");
            verify("36", "~{NRST}", "bidirectional");
            verify("59", "DM", "bidirectional");
            verify("60", "DP", "bidirectional");
            verify("64", "VDDPLLUSB", "power_in");
        }
        Some("ATSAME70N") => {
            assert_eq!(pins.len(), 100);
            verify("4", "VDDOUT", "power_out");
            verify("6", "VREFN", "input");
            verify("58", "~{NRST}", "bidirectional");
            verify("97", "VBG", "input");
        }
        Some("ATSAME70Q") => {
            assert_eq!(pins.len(), 144);
            verify("3", "VDDOUT", "power_out");
            verify("8", "VREFN", "input");
            verify("83", "~{NRST}", "bidirectional");
            verify("140", "VBG", "input");
            assert!(
                pins.iter()
                    .find(|p| p.name == "PD28")
                    .is_some_and(|p| p.functions.iter().all(|f| f.name != "CANRX1"))
            );
        }
        _ => panic!("unchecked package {name}"),
    }
    if name.starts_with("ATSAME70") {
        // Revision A lacks I2SC. The current family data sheet deprecates SDRAM.
        assert!(
            pins.iter()
                .flat_map(|p| &p.functions)
                .all(|f| !f.name.starts_with("I2SC")
                    && !matches!(
                        f.name.as_str(),
                        "SDCK"
                            | "SDCKE"
                            | "SDA10"
                            | "SDCS"
                            | "SDWE"
                            | "BA0"
                            | "BA1"
                            | "RAS"
                            | "CAS"
                    ))
        );
    }
}
