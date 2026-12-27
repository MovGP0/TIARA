use super::super::check_functions;
use super::LIB;

// Display Visions eDIP pin tables, pp. 4–7. Check every ordering code,
// including aliases that share a drawing but override their descriptions.
pub(super) fn check(part: &tiara_parts::Component, name: &str, style: u16) {
    let (size, footprint, last) = match name.get(7..10) {
        Some("128") => ("128x64", "EA-eDIP128B-XXX", 32),
        Some("160") => ("160x104", "EA_eDIP160-XXX", 40),
        Some("240") => ("240x128", "EA_eDIP240-XXX", 40),
        Some("320") => ("320x240", "EA_eDIP320X-XXX", 48),
        _ => panic!("unrecognized display {name}"),
    };
    assert_eq!(part.field("Footprint"), format!("Display:{footprint}"));
    let description = part.field("Description");
    assert!(description.contains(size));
    assert_eq!(description.contains("touch panel"), name.ends_with("TP"));
    assert_eq!(description.contains("amber"), name.contains("LA"));
    assert_eq!(description.contains("blue negative"), name.contains("B-"));
    let pins: Vec<_> = part.pins.iter().filter(|p| p.style == style).collect();
    assert_eq!(pins.len(), usize::from(last));
    let pin = |n: u8| {
        let number = n.to_string();
        pins.iter()
            .copied()
            .find(|p| p.number == number)
            .unwrap_or_else(|| panic!("{name} lost pad {n}"))
    };
    let small = matches!(size, "128x64" | "160x104");
    for n in 1..=last {
        let p = pin(n);
        let hidden = if small {
            matches!(n, 3 | 4 | 19 | 23 | 24 | 33..)
        } else if last == 48 {
            n >= 23
        } else {
            n >= 21
        };
        assert_eq!(p.hidden, hidden, "{name} pad {n}");
        assert_eq!(
            p.electrical == "no_connect",
            hidden || (last == 48 && matches!(n, 21 | 22))
        );
    }
    let expect_pin = |n, label: &str, role: &str| {
        let p = pin(n);
        assert_eq!(p.name, label, "{name} pad {n}");
        assert_eq!(p.electrical, role, "{name} pad {n}");
    };
    expect_pin(1, "GND", "power_in");
    expect_pin(2, "VDD", "power_in");
    expect_pin(10, "RxD", "input");
    expect_pin(11, "TxD", "output");
    expect_pin(12, "EN485", "output");
    expect_pin(20, "~{TEST}/~{SBUF}", "bidirectional");
    if small {
        expect_pin(21, "GND", "power_in");
        expect_pin(22, "VDD", "power_in");
        for n in 25..=32 {
            expect_pin(n, &format!("IN{}/OUT{}", 33 - n, n - 24), "bidirectional");
        }
    } else {
        expect_pin(3, "VADJ", "input");
        expect_pin(4, "VOUT", "output");
        if last == 48 {
            expect_pin(19, "~{WP}", "input");
            expect_pin(21, "PDI", "no_connect");
            expect_pin(22, "PDO", "no_connect");
            expect_pin(48, "NC", "no_connect");
        } else {
            expect_pin(17, "EEP_SDA", "bidirectional");
            expect_pin(18, "EEP_SCL", "output");
            expect_pin(19, "EEP_WP", "input");
        }
        check_outputs(part, style, last == 48);
    }
}

// Rows in the manufacturer's output table (p. 4), indexed by output number.
fn check_outputs(part: &tiara_parts::Component, style: u16, large: bool) {
    let rows = [
        (6, 10, 6),
        (7, 12, 7),
        (8, 13, 8),
        (9, 14, 9),
        (13, 15, 10),
        (14, 17, 11),
        (15, 0, 13),
        (17, 0, 17),
    ];
    for (i, (uart, spi, i2c)) in rows.into_iter().enumerate() {
        for (mode, n) in [("UART", uart), ("SPI", spi), ("I2C", i2c)] {
            let label = format!("OUT{}_{mode}", i + 1);
            let pads: Vec<_> = part
                .pins
                .iter()
                .filter(|p| {
                    p.style == style
                        && p.functions
                            .iter()
                            .any(|f| f.name == label && f.electrical == "open_collector")
                })
                .map(|p| p.number.as_str())
                .collect();
            if n == 0 || (!large && n == 17) {
                assert!(pads.is_empty(), "{label}");
            } else {
                assert_eq!(pads, [n.to_string()], "{label}");
            }
        }
    }
}

#[test]
fn kicad_graphic_display_edip_serial_modes_reload() -> Result<(), String> {
    for name in ["EA_eDIP128W-6LWTP", "EA_eDIP160B-7LW"] {
        check_functions(
            LIB,
            &[
                (
                    name,
                    &[
                        ("6", "~{SS}", "input"),
                        ("7", "MOSI", "input"),
                        ("8", "MISO", "output"),
                        ("9", "CLK", "input"),
                        ("11", "~{SPIMOD}", "input"),
                        ("12", "NC", "no_connect"),
                        ("20", "~{SBUF}", "open_collector"),
                    ],
                ),
                (
                    name,
                    &[
                        ("11", "BA2", "input"),
                        ("12", "~{I2CMOD}", "input"),
                        ("14", "SDA", "bidirectional"),
                        ("15", "SCL", "input"),
                        ("20", "~{TEST}", "input"),
                        ("25", "IN8", "input"),
                        ("32", "OUT8", "output"),
                    ],
                ),
            ],
        )?;
    }
    for name in ["EA_eDIP240J-7LATP", "EA_eDIP320J-8LWTP"] {
        check_functions(
            LIB,
            &[
                (
                    name,
                    &[
                        ("10", "DORD", "input"),
                        ("11", "~{SPIMODE}", "input"),
                        ("12", "OUT2_SPI", "open_collector"),
                        ("14", "CPOL", "input"),
                        ("15", "CPHA", "input"),
                    ],
                ),
                (
                    name,
                    &[
                        ("6", "BA0", "input"),
                        ("7", "BA1", "input"),
                        ("8", "SA0", "input"),
                        ("9", "SA1", "input"),
                        ("10", "SA2", "input"),
                        ("11", "BA2", "input"),
                        ("12", "~{I2CMODE}", "input"),
                        ("14", "SDA", "bidirectional"),
                        ("15", "SCL", "input"),
                    ],
                ),
            ],
        )?;
    }
    Ok(())
}
