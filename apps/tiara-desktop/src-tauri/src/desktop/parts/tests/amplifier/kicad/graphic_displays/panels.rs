use super::super::check_functions;
use super::LIB;

const AMPIRE: &str = "AG12864E";
const PARALLEL: &str = "ERM19264";
const I2C: &str = "ER_OLEDM0.91_1x-I2C";
const RGB: &str = "NHD-C12832A1Z-FSRGB";
const VISHAY: &str = "OLED-128O064D";

pub(super) fn check(part: &tiara_parts::Component, name: &str, style: u16) {
    let (resolution, last) = match name {
        AMPIRE => ("128x64", 20),
        PARALLEL => ("192x64", 20),
        I2C => ("128x32", 4),
        RGB => ("128x32", 21),
        VISHAY => ("128x64", 30),
        _ => panic!("missing display expectations for {name}"),
    };
    assert_eq!(part.field("Footprint"), format!("Display:{name}"));
    assert!(part.field("Description").contains(resolution));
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
        assert_eq!(pin(n).hidden, name == VISHAY && matches!(n, 7 | 30));
    }
    let check_pin = |n, label: &str, role: &str| {
        let p = pin(n);
        assert_eq!(p.name, label, "{name} pad {n}");
        assert_eq!(p.electrical, role, "{name} pad {n}");
    };
    if matches!(name, AMPIRE | PARALLEL) {
        // The two 20-pin headers reverse supply order and start DB0 at different pads.
        let (supply, ground, data) = if name == AMPIRE { (1, 2, 4) } else { (2, 1, 7) };
        check_pin(supply, "VDD", "power_in");
        check_pin(ground, "VSS", "power_in");
        for i in 0..8 {
            check_pin(data + i, &format!("DB{i}"), "bidirectional");
        }
        if name == AMPIRE {
            check_pin(3, "VO", "passive");
            check_pin(18, "VEE", "power_out");
            check_pin(19, "LEDA/EL1", "passive");
            check_pin(20, "LEDK/EL2", "passive");
        } else {
            check_pin(3, "V0", "passive");
            check_pin(18, "~{CS3}", "input");
            check_pin(19, "VOUT", "power_out");
            check_pin(20, "BLA", "passive");
        }
    } else if name == I2C {
        check_pin(1, "GND", "power_in");
        check_pin(2, "VCC", "power_in");
        check_pin(3, "SCL", "input");
        assert_eq!(pin(3).shape, "clock");
        check_pin(4, "SDA", "bidirectional");
    } else if name == RGB {
        check_pin(13, "SI", "input");
        check_pin(14, "SCL", "input");
        assert_eq!(pin(14).shape, "clock");
        check_pin(17, "~{CS1B}", "input");
        for (n, label) in [(18, "A"), (19, "K(R)"), (20, "K(G)"), (21, "K(B)")] {
            check_pin(n, label, "passive");
        }
    } else {
        check_pin(1, "GND", "power_in");
        check_pin(7, "NC", "no_connect");
        for i in 0..3 {
            check_pin(10 + i, &format!("BS{i}"), "input");
        }
        for i in 0..8 {
            check_pin(18 + i, &format!("D{i}"), "bidirectional");
        }
        check_pin(28, "VCC", "power_in");
        check_pin(30, "GND", "passive");
    }
}

#[test]
fn kicad_graphic_display_backlight_and_spi_choices_reload() -> Result<(), String> {
    check_functions(
        LIB,
        &[
            (
                AMPIRE,
                &[("19", "NC", "no_connect"), ("20", "NC", "no_connect")],
            ),
            (
                AMPIRE,
                &[("19", "LEDA", "passive"), ("20", "LEDK", "passive")],
            ),
            (
                AMPIRE,
                &[("19", "EL1", "passive"), ("20", "EL2", "passive")],
            ),
            (
                RGB,
                &[
                    ("13", "SDA", "input"),
                    ("14", "SCK", "input"),
                    ("18", "LED+", "passive"),
                    ("19", "R-", "passive"),
                    ("20", "G-", "passive"),
                    ("21", "B-", "passive"),
                ],
            ),
        ],
    )
}

// Vishay 37902 pp. 8–9. The host ties SDAin to SDAout in I2C mode.
// Keep them as distinct lands so parallel and SPI selection remains reversible.
#[test]
fn kicad_graphic_display_vishay_host_and_converter_choices_reload() -> Result<(), String> {
    check_functions(
        LIB,
        &[
            (
                VISHAY,
                &[
                    ("15", "SA0", "input"),
                    ("18", "SCL", "input"),
                    ("19", "SDAin", "input"),
                    ("20", "SDAout", "open_collector"),
                ],
            ),
            (VISHAY, &[("18", "SCLK", "input"), ("19", "SDIN", "input")]),
            (
                VISHAY,
                &[("16", "~{WR}", "input"), ("17", "~{RD}", "input")],
            ),
            (VISHAY, &[("17", "E", "input")]),
            (
                VISHAY,
                &[
                    ("2", "NC", "no_connect"),
                    ("3", "NC", "no_connect"),
                    ("4", "NC", "no_connect"),
                    ("5", "NC", "no_connect"),
                ],
            ),
            (VISHAY, &[("28", "VCC_PUMP", "power_out")]),
        ],
    )
}
