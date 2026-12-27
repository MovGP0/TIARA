const LIBRARY: &str = "Interface_Ethernet";

#[test]
fn kicad_ethernet_phy_variants_keep_the_package_pinout() -> Result<(), String> {
    super::check_libraries([(LIBRARY, 11)], |part, name, style| {
        if name.starts_with("ENC") || name.starts_with("KSZ8081") {
            check_microchip(part, name, style);
            return;
        }
        let pins: Vec<_> = part.pins.iter().filter(|pin| pin.style == style).collect();
        let pin = |n: u8| {
            let number = n.to_string();
            pins.iter()
                .copied()
                .find(|p| p.number == number)
                .unwrap_or_else(|| panic!("{name} lost pad {n}"))
        };
        let check = |n, label: &str, role: &str| {
            let p = pin(n);
            assert_eq!(p.name, label, "{name} pad {n}");
            assert_eq!(p.electrical, role, "{name} pad {n}");
        };
        let rmq = name == "DP83825I";
        let count = if rmq { 25 } else { 48 };
        assert_eq!(pins.len(), usize::from(count));
        for n in 1..=count {
            let hidden = match name {
                "DP83825I" => matches!(n, 21 | 25),
                "DP83848C" => matches!(n, 8..=12 | 19 | 47 | 48),
                "DP83848I" => matches!(n, 19 | 47 | 48),
                _ => panic!("missing Ethernet PHY test for {name}"),
            };
            assert_eq!(pin(n).hidden, hidden, "{name} pad {n}");
        }
        let rx = if rmq { 7 } else { 13 };
        for (offset, label) in [(0, "RD-"), (1, "RD+"), (3, "TD-"), (4, "TD+")] {
            check(rx + offset, label, "bidirectional");
        }
        assert_eq!(pin(if rmq { 16 } else { 31 }).shape, "clock");
        if rmq {
            check(20, "CRS_DV/RX_DV/PHYAD1", "output");
            check(14, "RBIAS", "passive");
            check(25, "GND", "passive");
            assert!(part.field("Footprint").contains("RMQ0024A"));
            return;
        }
        assert_eq!(part.field("Footprint"), "Package_QFP:LQFP-48_7x7mm_P0.5mm");
        check(18, "PFBIN1", "power_in");
        check(23, "PFBOUT", "power_out");
        check(37, "PFBIN2", "power_in");
        check(25, "CLK_OUT", "output");
        check(38, "RX_CLK", "output");
        check(48, "IOVDD33", "passive");
        // SNLS266E section 4.7 excludes only the commercial variant.
        if name == "DP83848C" {
            for n in 8..=12 {
                check(n, "NC", "no_connect");
            }
        } else {
            check(8, "TCK", "input");
            assert_eq!(pin(8).shape, "clock");
            check(9, "TDO", "output");
            check(10, "TMS", "input");
            check(11, "~{TRST}", "input");
            check(12, "TDI", "input");
        }
    })
}

fn check_microchip(part: &tiara_parts::Component, name: &str, style: u16) {
    let pins: Vec<_> = part.pins.iter().filter(|pin| pin.style == style).collect();
    let pin = |n: u8| {
        let number = n.to_string();
        pins.iter()
            .copied()
            .find(|p| p.number == number)
            .unwrap_or_else(|| panic!("{name} lost pad {n}"))
    };
    let check = |n, label: &str, role: &str| {
        let p = pin(n);
        assert_eq!(p.name, label, "{name} pad {n}");
        assert_eq!(p.electrical, role, "{name} pad {n}");
    };
    let qfn = name.ends_with("-ML");
    if name.starts_with("ENC28") {
        assert_eq!(pins.len(), 28 + usize::from(qfn));
        // DS39662E table 1-1 numbers the QFN from the reserved pin.
        let pad = |lead: u8| if qfn { (lead + 23) % 28 + 1 } else { lead };
        for lead in 1..=28 {
            assert!(!pin(pad(lead)).hidden);
        }
        check(pad(1), "VCAP", "power_out");
        check(pad(2), "VSS", "power_in");
        check(pad(4), "~{INT}", "output");
        check(pad(5), "NC", "no_connect");
        check(pad(6), "SO", "tri_state");
        assert_eq!(pin(pad(8)).shape, "clock");
        check(pad(11), "VSSRX", "power_in");
        check(pad(18), "VSSTX", "power_in");
        check(pad(24), "OSC2", "output");
        if qfn {
            check(29, "VSS", "passive");
            assert!(pin(29).hidden);
        }
    } else if name.starts_with("ENC424") {
        assert_eq!(pins.len(), 44 + usize::from(qfn));
        // The multiplexed address/data bus crosses three sides of the package.
        for (bit, n) in (38..=41).chain(5..=8).chain(25..=31).enumerate() {
            check(n, &format!("AD{bit}"), "bidirectional");
        }
        check(19, "VSSTX", "power_in");
        check(22, "VSSTX", "passive");
        check(33, "VSS", "power_in");
        check(42, "VSS", "passive");
        check(43, "VCAP", "passive");
        if qfn {
            check(45, "EP/VSS", "passive");
            assert!(!pin(45).hidden);
        }
    } else {
        assert_eq!(pins.len(), 25);
        check(1, "VDD_1.2", "power_out");
        assert_eq!(pin(11).shape, "clock");
        check(18, "INTRP", "open_collector");
        check(22, "GND", "power_in");
        check(24, "~{RST}", "input");
        check(25, "GND", "passive");
        assert!(pin(25).hidden);
        if name == "KSZ8081RNA" {
            check(7, "XO", "output");
            check(16, "REF_CLK/PHYAD[2]", "output");
        } else {
            assert_eq!(name, "KSZ8081RND");
            check(7, "NC", "no_connect");
            check(16, "PHYAD[2]/REF_CLK", "input");
        }
    }
}

#[test]
fn kicad_ethernet_clock_bus_and_test_modes() -> Result<(), String> {
    super::check_functions(
        LIBRARY,
        &[
            (
                "ENC28J60x-ML",
                &[("19", "CLKIN_25MHz", "input"), ("20", "NC", "no_connect")],
            ),
            ("ENC28J60x-SP", &[("23", "CLKIN_25MHz", "input")]),
            (
                "ENC424J600-ML",
                &[
                    ("2", "NC", "no_connect"),
                    ("3", "CLKIN_25MHz", "input"),
                    ("24", "~{INT}", "output"),
                    ("34", "~{CS}", "input"),
                    ("35", "SO", "tri_state"),
                    ("36", "SI", "input"),
                    ("37", "SCK", "input"),
                ],
            ),
            (
                "ENC424J600-PT",
                &[
                    ("24", "SPISEL", "input"),
                    ("34", "CS", "input"),
                    ("35", "WR", "input"),
                    ("36", "RD", "input"),
                    ("37", "AL", "input"),
                ],
            ),
            (
                "ENC424J600-ML",
                &[
                    ("34", "CS", "input"),
                    ("35", "EN", "input"),
                    ("36", "R~{W}", "input"),
                    ("37", "AL", "input"),
                ],
            ),
            (
                "KSZ8081RNA",
                &[
                    ("7", "NC", "no_connect"),
                    ("8", "CLKIN_50MHz", "input"),
                    ("15", "PHYAD[1:0]", "input"),
                    ("16", "PHYAD[2]", "input"),
                ],
            ),
            (
                "KSZ8081RND",
                &[
                    ("7", "XO", "output"),
                    ("8", "CLKIN_25MHz", "input"),
                    ("16", "REF_CLK", "output"),
                ],
            ),
            (
                "KSZ8081RNA",
                &[
                    ("10", "NAND_IN1", "input"),
                    ("11", "NAND_IN2", "input"),
                    ("12", "NAND_IN3", "input"),
                    ("13", "NAND_IN4", "input"),
                    ("15", "NAND_IN5", "input"),
                    ("16", "NAND_IN6", "input"),
                    ("18", "NAND_IN7", "input"),
                    ("19", "NAND_IN8", "input"),
                    ("23", "NAND_IN9", "input"),
                    ("20", "NAND_IN10", "input"),
                    ("21", "NAND_OUT", "output"),
                ],
            ),
        ],
    )
}

#[test]
fn kicad_ethernet_phy_straps_and_crossover() -> Result<(), String> {
    super::check_functions(
        LIBRARY,
        &[
            (
                "DP83825I",
                &[
                    ("2", "RX_DV_EN", "input"),
                    ("3", "~{INTR}", "open_collector"),
                    ("7", "MDIX_TD-", "output"),
                    ("8", "MDIX_TD+", "output"),
                    ("10", "MDIX_RD-", "input"),
                    ("11", "MDIX_RD+", "input"),
                    ("20", "RX_DV", "output"),
                ],
            ),
            (
                "DP83825I",
                &[
                    ("3", "~{PWRDN}", "input"),
                    ("18", "PHYAD0", "input"),
                    ("20", "PHYAD1", "input"),
                ],
            ),
            (
                "DP83848C",
                &[
                    ("7", "~{PWR_DOWN}", "input"),
                    ("26", "AN_EN", "input"),
                    ("34", "REF_CLK_50MHz", "input"),
                    ("40", "CRS_DV", "output"),
                ],
            ),
            (
                "DP83848I",
                &[
                    ("7", "~{INT}", "open_collector"),
                    ("13", "MDI_RD-", "input"),
                    ("16", "MDI_TD-", "output"),
                    ("34", "OSC_25MHz", "input"),
                    ("46", "PHYAD4", "input"),
                ],
            ),
        ],
    )
}
