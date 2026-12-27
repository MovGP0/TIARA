use super::super::check_functions;
use super::LIB;

// Display Visions eDIPTFT pin tables on pages 4, 6 and 7. The ATC glass
// changes the footprint envelope even though the pad numbering is identical.
pub(super) fn check(part: &tiara_parts::Component, name: &str, style: u16) {
    let (model, variant) = name
        .split_once('-')
        .unwrap_or_else(|| panic!("missing display variant {name}"));
    let (resolution, last) = match model {
        "EA_eDIPTFT32" => ("320x240", 40),
        "EA_eDIPTFT43" => ("480x272", 40),
        "EA_eDIPTFT57" => ("640x480", 48),
        "EA_eDIPTFT70" => ("800x480", 48),
        _ => panic!("unrecognized display {name}"),
    };
    let suffix = if variant == "ATC" { "ATC" } else { "XXX" };
    let fp = format!("{model}-{suffix}");
    assert_eq!(part.field("Footprint"), format!("Display:{fp}"));
    let description = part.field("Description");
    assert!(description.contains(resolution));
    assert_eq!(description.contains("touch"), variant != "A");
    assert_eq!(
        description.contains("capacitive"),
        matches!(variant, "ATC" | "ATS")
    );
    assert_eq!(description.contains("mounting panel"), variant == "ATC");
    let i2c = model == "EA_eDIPTFT32";
    assert_eq!(description.contains("3.3-5 V"), i2c);
    assert!(
        part.field("Datasheet")
            .ends_with(&format!("{}-ae.pdf", model[3..].to_ascii_lowercase()))
    );
    let pins: Vec<_> = part.pins.iter().filter(|p| p.style == style).collect();
    assert_eq!(pins.len(), usize::from(last));
    let pin = |n: u8| {
        let number = n.to_string();
        pins.iter()
            .copied()
            .find(|p| p.number == number)
            .unwrap_or_else(|| panic!("{name} lost pad {n}"))
    };
    for n in 1..=last {
        let p = pin(n);
        let hidden = if last == 40 {
            matches!(n, 3 | 4)
        } else {
            (21..=28).contains(&n)
        };
        assert_eq!(p.hidden, hidden, "{name} pad {n}");
        assert_eq!(p.electrical == "no_connect", hidden || n == 18);
    }
    let expect_pin = |n, label: &str, role: &str| {
        let p = pin(n);
        assert_eq!(p.name, label, "{name} pad {n}");
        assert_eq!(p.electrical, role, "{name} pad {n}");
    };
    for n in [1, last - 19] {
        expect_pin(n, "GND", "power_in");
        expect_pin(n + 1, "VDD", "power_in");
    }
    if last == 48 {
        expect_pin(3, "SND+", "output");
        expect_pin(4, "SND-", "passive");
    }
    if i2c {
        expect_pin(11, "BA2", "input");
        expect_pin(12, "~{I2CMO}", "input");
        expect_pin(14, "SDA", "bidirectional");
        expect_pin(15, "SCL", "input");
        assert_eq!(pin(15).shape, "clock");
    } else {
        expect_pin(10, "RxD", "input");
        expect_pin(11, "TxD", "output");
        expect_pin(12, "EN485", "output");
    }
    expect_pin(13, "~{DPOM}", "input");
    expect_pin(17, "~{DPROT}", "input");
    expect_pin(18, "DNC", "no_connect");
    expect_pin(19, "~{WP}", "input");
    expect_pin(20, "~{TEST}/~{SBUF}", "bidirectional");
    expect_pin(last - 17, "AIN1", "input");
    expect_pin(last - 16, "AIN2", "input");

    // Pages 8–9 number the matrix lines in reverse GPIO order.
    for (first, port, matrix, role) in [
        (last - 15, "OUT", "MO", "output"),
        (last - 7, "IN", "MI", "input"),
    ] {
        for offset in 0..8 {
            let gpio = format!("{port}{}", offset + 1);
            let key = format!("{matrix}{}", 8 - offset);
            let n = first + offset;
            expect_pin(n, &format!("{gpio}/{key}"), role);
            for label in [gpio, key] {
                assert!(
                    pin(n)
                        .functions
                        .iter()
                        .any(|f| f.name == label && f.electrical == role),
                    "{name} pad {n} missing {label}"
                );
            }
        }
    }
}

#[test]
fn kicad_graphic_display_tft_40_pin_bus_and_keyboard_reload() -> Result<(), String> {
    const SMALL: &str = "EA_eDIPTFT32-ATP";
    const PANEL: &str = "EA_eDIPTFT43-ATC";
    check_functions(
        LIB,
        &[
            (
                SMALL,
                &[
                    ("6", "BAUD0", "input"),
                    ("7", "BAUD1", "input"),
                    ("8", "BAUD2", "input"),
                    ("9", "ADR0", "input"),
                    ("10", "RxD", "input"),
                    ("11", "TxD", "output"),
                    ("12", "EN485", "output"),
                    ("14", "ADR1", "input"),
                    ("15", "ADR2", "input"),
                ],
            ),
            (
                PANEL,
                &[
                    ("11", "BA2", "input"),
                    ("12", "~{I2CMO}", "input"),
                    ("14", "SDA", "bidirectional"),
                    ("15", "SCL", "input"),
                ],
            ),
        ],
    )?;
    for name in [SMALL, PANEL] {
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
                        ("10", "DORD", "input"),
                        ("11", "~{SPIMO}", "input"),
                        ("12", "NC", "no_connect"),
                        ("14", "CPOL", "input"),
                        ("15", "CPHA", "input"),
                    ],
                ),
                (
                    name,
                    &[
                        ("20", "~{TEST}", "input"),
                        ("25", "MO8", "output"),
                        ("32", "MO1", "output"),
                        ("33", "MI8", "input"),
                        ("40", "MI1", "input"),
                    ],
                ),
            ],
        )?;
    }
    Ok(())
}

#[test]
fn kicad_graphic_display_tft_48_pin_bus_and_keyboard_reload() -> Result<(), String> {
    for name in ["EA_eDIPTFT57-ATP", "EA_eDIPTFT70-ATC"] {
        check_functions(
            LIB,
            &[
                (
                    name,
                    &[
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
                        ("6", "BA0", "input"),
                        ("7", "BA1", "input"),
                        ("8", "SA0", "input"),
                        ("9", "SA1", "input"),
                        ("10", "SA2", "input"),
                        ("11", "BA2", "input"),
                        ("12", "~{I2CMOD}", "input"),
                        ("14", "SDA", "bidirectional"),
                        ("15", "SCL", "input"),
                    ],
                ),
                (
                    name,
                    &[
                        ("33", "OUT1", "output"),
                        ("40", "MO1", "output"),
                        ("41", "IN1", "input"),
                        ("48", "MI1", "input"),
                    ],
                ),
            ],
        )?;
    }
    Ok(())
}
