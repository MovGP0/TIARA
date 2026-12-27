const LIBRARY: &str = "Interface_Ethernet";

#[test]
fn kicad_ethernet_phy_variants_keep_the_package_pinout() -> Result<(), String> {
    super::check_libraries([(LIBRARY, 3)], |part, name, style| {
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
