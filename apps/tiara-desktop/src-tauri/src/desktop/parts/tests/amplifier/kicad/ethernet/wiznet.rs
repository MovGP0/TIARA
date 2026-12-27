use super::LIBRARY;

pub(in super::super) fn connected_pads(name: &str) -> &'static [&'static [&'static str]] {
    match name {
        "W5100" => &[
            &["4", "10", "77"],
            &["13", "14", "17", "32", "43", "68"],
            &["7", "74"],
            &["15", "16", "33", "69"],
            &["12", "18", "44"],
        ],
        "W5500" => &[
            &["3", "9", "14", "16", "19", "48"],
            &["4", "8", "11", "15", "17", "21"],
        ],
        "W5100S-L" | "W5100S-Q" | "W6100-L" | "W6100-Q" => &[
            &["1", "7", "16"],
            &["8", "15"],
            &["10", "23", "46"],
            &["13", "22", "31", "45"],
            &["24", "36"],
        ],
        _ => panic!("missing WIZnet supply groups for {name}"),
    }
}

pub(super) fn check_controller(part: &tiara_parts::Component, name: &str, style: u16) {
    let count = match name {
        "W5100" => 80,
        "W5100S-L" | "W5500" | "W6100-L" => 48,
        "W5100S-Q" | "W6100-Q" => 49,
        _ => panic!("missing WIZnet package checks for {name}"),
    };
    let pins: Vec<_> = part.pins.iter().filter(|pin| pin.style == style).collect();
    assert_eq!(pins.len(), usize::from(count));
    let pin = |n: u8| {
        let number = n.to_string();
        pins.iter()
            .copied()
            .find(|p| p.number == number)
            .unwrap_or_else(|| panic!("{name} lost pad {n}"))
    };
    let check = |n, label: &str, role: &str| {
        assert_eq!(pin(n).name, label, "{name} pad {n}");
        assert_eq!(pin(n).electrical, role, "{name} pad {n}");
    };
    for n in 1..=count {
        let hidden = match name {
            "W5100" => matches!(n,3|10|14|16..=18|32|33|43|44|60..=62|68|69|74|77..=80),
            "W5500" => matches!(n,7..=9|11..=17|19|21|46..=48),
            _ => matches!(n, 7 | 15 | 16 | 22 | 23 | 31 | 36 | 45 | 46),
        };
        assert_eq!(pin(n).hidden, hidden, "{name} pad {n}");
    }
    let package = match count {
        80 => "LQFP-80_10x10mm_P0.4mm",
        49 => "QFN-48-1EP_7x7mm_P0.5mm_EP5.3x5.3mm",
        _ => "LQFP-48_7x7mm_P0.5mm",
    };
    assert!(part.field("Footprint").ends_with(package));
    assert_eq!(pin(if name == "W5500" { 33 } else { 30 }).shape, "clock");
    match name {
        "W5100" => {
            check(11, "V18", "power_out");
            check(27, "MISO", "output");
            check(56, "~{INT}", "output");
            check(66, "~{LINKLED}", "output");
            for bit in 0..8 {
                check(26 - bit, &format!("DATA{bit}"), "bidirectional");
            }
        }
        "W5500" => {
            check(18, "VBG", "no_connect");
            check(22, "1V2O", "power_out");
            check(23, "RSVD", "input");
            check(25, "~{LINKLED}", "output");
            check(34, "MISO", "tri_state");
            check(36, "~{INT}", "output");
            for n in 38..=42 {
                check(n, "RSVD", "no_connect");
            }
        }
        _ => {
            assert_eq!(
                part.field("Description").contains("IPv6"),
                name.starts_with("W6100")
            );
            check(14, "1V2O", "power_out");
            check(33, "MISO", "tri_state");
            check(47, "~{INT}", "output");
            check(48, "~{RST}", "input");
            for bit in 0..8 {
                check(37 + bit, &format!("DAT{bit}"), "bidirectional");
            }
            if count == 49 {
                check(49, "EP", "passive");
            }
        }
    }
}

#[test]
fn kicad_ethernet_wiznet_external_clock_levels_and_reserved_pins() -> Result<(), String> {
    super::super::check_unit_functions(
        LIBRARY,
        &[
            (
                "W5100",
                1,
                &[("75", "CLKIN_1V8", "input"), ("76", "NC", "no_connect")],
            ),
            (
                "W5500",
                1,
                &[
                    ("23", "TIE_LO", "input"),
                    ("30", "CLKIN_3V3", "input"),
                    ("31", "NC", "no_connect"),
                ],
            ),
            (
                "W6100-Q",
                1,
                &[("11", "NC", "no_connect"), ("12", "CLKIN_1V2", "input")],
            ),
        ],
    )
}

#[test]
fn kicad_ethernet_wiznet_spi_and_parallel_bus_modes() -> Result<(), String> {
    let parallel = &[
        ("30", "NC_BUS", "no_connect"),
        ("32", "ADDR0", "input"),
        ("33", "ADDR1", "input"),
    ];
    let spi = &[
        ("34", "NC_SPI", "no_connect"),
        ("35", "NC_SPI", "no_connect"),
        ("37", "NC_SPI", "no_connect"),
        ("38", "NC_SPI", "no_connect"),
        ("39", "NC_SPI", "no_connect"),
        ("40", "NC_SPI", "no_connect"),
        ("41", "NC_SPI", "no_connect"),
        ("42", "NC_SPI", "no_connect"),
        ("43", "NC_SPI", "no_connect"),
        ("44", "NC_SPI", "no_connect"),
    ];
    for name in ["W5100S-L", "W5100S-Q", "W6100-L", "W6100-Q"] {
        super::super::check_unit_functions(LIBRARY, &[(name, 1, parallel), (name, 1, spi)])?;
    }
    super::super::check_unit_functions(
        LIBRARY,
        &[(
            "W6100-L",
            1,
            &[("34", "VDD_SPI", "input"), ("35", "VDD_SPI", "input")],
        )],
    )
}
