mod gigabit;
pub(super) mod wiznet;

const LIBRARY: &str = "Interface_Ethernet";

#[test]
fn kicad_ethernet_phy_variants_keep_the_package_pinout() -> Result<(), String> {
    super::check_libraries([(LIBRARY, 36)], |part, name, style| {
        if matches!(name, "RTL8211EG-VB-CG" | "VSC8541XMV-0x" | "WGI210AT") {
            gigabit::check_pins(part, name, style);
            return;
        }
        if name.starts_with("W5") || name.starts_with("W6") {
            wiznet::check_controller(part, name, style);
            return;
        }
        if matches!(name, "LAN7500-ABJZ" | "LAN9303" | "LAN9303i") {
            check_abzj(part, name, style);
            return;
        }
        if name.starts_with("ENC") || matches!(name, "KSZ8081RNA" | "KSZ8081RND") {
            check_microchip(part, name, style);
            return;
        }
        check_phy_pins(part, name, style);
    })
}

fn check_phy_pins(part: &tiara_parts::Component, name: &str, style: u16) {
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
    if name.starts_with("KSZ") {
        let count = match name {
            "KSZ8081MLX" => 48,
            "KSZ9031RNXCA" => 49,
            _ => 65,
        };
        assert_eq!(pins.len(), usize::from(count));
        for n in 1..=count {
            let p = pin(n);
            let stacked = match name {
                "KSZ8081MLX" => matches!(n, 2 | 3 | 13 | 17 | 24 | 30 | 37),
                "KSZ9031RNXCA" => false,
                _ => n == 65,
            };
            assert_eq!(p.hidden, stacked || p.name == "NC", "{name} pad {n}");
        }
        check_ksz(part, name, check);
        return;
    }
    if name.starts_with("LAN951") {
        assert_eq!(pins.len(), 65);
        for n in 1..=65 {
            let p = pin(n);
            let stacked = matches!(n, 10 | 27 | 33 | 38 | 39 | 46 | 49 | 51 | 54 | 57 | 64);
            assert_eq!(p.hidden, stacked || p.name == "NC", "{name} pad {n}");
        }
        assert_eq!(pin(32).shape, "clock");
        check_hub(part, name, check);
        return;
    }
    if matches!(name, "LAN8710A" | "LAN8720A" | "LAN8742A") {
        let mii = name == "LAN8710A";
        assert_eq!(pins.len(), if mii { 33 } else { 25 });
        assert_eq!(pin(if mii { 17 } else { 13 }).shape, "clock");
        check_lan(name, check);
        return;
    }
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
}

fn check_abzj(part: &tiara_parts::Component, name: &str, style: u16) {
    let usb = name == "LAN7500-ABJZ";
    let pins: Vec<_> = part.pins.iter().filter(|pin| pin.style == style).collect();
    assert_eq!(pins.len(), 57);
    let pin = |n: u8| {
        let number = n.to_string();
        pins.iter()
            .copied()
            .find(|p| p.number == number)
            .unwrap_or_else(|| panic!("{name} lost pad {n}"))
    };
    for n in 1..=57 {
        let stacked = if usb {
            matches!(n, 11 | 19 | 20 | 23 | 24 | 30 | 36 | 37 | 48 | 53 | 56)
        } else {
            matches!(n, 15 | 23 | 30 | 31 | 32 | 47 | 55)
        };
        assert_eq!(pin(n).hidden, stacked, "{name} pad {n}");
        if usb {
            let data = matches!(n, 12..=14 | 16 | 41 | 43 | 44 | 46 | 47 | 51 | 52 | 54 | 55);
            assert_eq!(pin(n).unit, if data { 2 } else { 1 });
        }
    }
    let check = |n, label: &str, role: &str| {
        assert_eq!(pin(n).name, label, "{name} pad {n}");
        assert_eq!(pin(n).electrical, role, "{name} pad {n}");
    };
    check(57, "VSS", "power_in");
    assert!(
        part.field("Footprint")
            .contains("QFN-56-1EP_8x8mm_P0.5mm_EP5.9x5.9mm")
    );
    if usb {
        // Keep the original lookup key but put the orderable part on the BOM.
        assert_eq!(part.field("Value"), "LAN7500-ABZJ");
        assert_eq!(pin(2).shape, "clock");
        check(6, "XO", "output");
        check(9, "SW_MODE", "output");
        check(39, "TEST", "input");
        check(42, "~{RESET}", "input");
        for (pair, n) in [(0, 43), (1, 46), (2, 51), (3, 54)] {
            check(n, &format!("TR{pair}N"), "bidirectional");
            check(n + 1, &format!("TR{pair}P"), "bidirectional");
        }
        return;
    }
    assert!(part.field("Description").contains(&format!("{name}-ABZJ")));
    check(8, "P0_INCLK", "bidirectional");
    check(10, "VDD18CORE", "power_out");
    check(17, "P0_OUTCLK", "bidirectional");
    check(18, "P0_COL", "bidirectional");
    check(19, "P0_CRS", "bidirectional");
    check(33, "TEST1", "input");
    check(34, "TEST2", "input");
    check(37, "~{RST}", "input");
    check(38, "IRQ", "output");
    check(40, "XO", "output");
    check(41, "VDD18PLL", "power_in");
    check(48, "VDD18TX1", "power_in");
    check(51, "VDD18TX2", "power_out");
    for bit in 0..4 {
        check(5 - bit, &format!("P0_IND{bit}"), "input");
        check(14 - bit, &format!("P0_OUTD{bit}"), "bidirectional");
    }
}

#[test]
fn kicad_ethernet_usb_port_swap_and_wakeup() -> Result<(), String> {
    super::check_unit_functions(
        LIBRARY,
        &[
            (
                "LAN7500-ABJZ",
                1,
                &[
                    ("5", "CLKIN_25MHz", "input"),
                    ("6", "NC", "no_connect"),
                    ("31", "LED0", "open_collector"),
                    ("35", "LED4", "open_collector"),
                    ("38", "PME_OD", "open_collector"),
                    ("40", "PME_MODE_SEL", "input"),
                    ("42", "PME_CLEAR", "input"),
                ],
            ),
            (
                "LAN7500-ABJZ",
                2,
                &[
                    ("12", "USBDP_SWAP", "bidirectional"),
                    ("13", "USBDM_SWAP", "bidirectional"),
                ],
            ),
        ],
    )
}

#[test]
fn kicad_ethernet_lan9303_port_zero_and_reset_straps() -> Result<(), String> {
    super::check_unit_functions(
        LIBRARY,
        &[
            (
                "LAN9303",
                1,
                &[
                    ("8", "MAC_RX_CLK", "input"),
                    ("17", "MAC_TX_CLK", "input"),
                    ("18", "MAC_COL", "input"),
                    ("19", "MAC_CRS", "input"),
                    ("22", "MDC_OUT", "output"),
                    ("38", "IRQ_OD", "open_collector"),
                ],
            ),
            (
                "LAN9303i",
                1,
                &[
                    ("8", "PHY_TX_CLK", "output"),
                    ("17", "PHY_RX_CLK", "output"),
                    ("18", "PHY_COL", "output"),
                    ("19", "PHY_CRS", "output"),
                    ("22", "MDC_IN", "input"),
                    ("24", "LED5_OS", "open_emitter"),
                    ("29", "GPIO0_OD", "open_collector"),
                ],
            ),
            (
                "LAN9303",
                1,
                &[
                    ("8", "NC_RMII", "no_connect"),
                    ("16", "RMII_CRS_DV", "output"),
                    ("17", "RMII_CLK_IN", "input"),
                    ("36", "SCL", "input"),
                ],
            ),
            (
                "LAN9303i",
                1,
                &[
                    ("11", "DUPLEX_POL_0", "input"),
                    ("12", "P0_MODE2", "input"),
                    ("13", "P0_MODE1", "input"),
                    ("14", "P0_MODE0", "input"),
                    ("17", "RMII_CLK_OUT", "output"),
                    ("24", "PHYADDR_LED5P", "input"),
                    ("25", "MNGT1_LED4P", "input"),
                    ("26", "MNGT0_LED3P", "input"),
                    ("27", "E2PSIZE_LED2P", "input"),
                    ("28", "AMDIX2_LED1P", "input"),
                    ("29", "AMDIX1_LED0P", "input"),
                ],
            ),
        ],
    )
}

fn check_ksz(part: &tiara_parts::Component, name: &str, check: impl Fn(u8, &str, &str)) {
    match name {
        "KSZ8081MLX" => {
            assert!(part.field("Description").contains(" MII "));
            check(4, "VDD_1.2", "power_out");
            check(31, "VDD_1.2", "passive");
            check(32, "~{INTRP}/~{NAND_Tree}", "open_collector");
            check(44, "TEST/NC", "no_connect");
            check(48, "NC", "no_connect");
        }
        "KSZ9031RNXCA" => {
            // DS00002117G p. 79 distinguishes the CA and CC lead frames.
            assert_eq!(
                part.field("Footprint"),
                "Package_DFN_QFN:QFN-48-1EP_7x7mm_P0.5mm_EP3.5x3.5mm"
            );
            check(17, "LED1/PHYAD0/~{PME1}", "bidirectional");
            check(35, "RX_CLK/PHYAD2", "bidirectional");
            check(37, "MDIO", "bidirectional");
            check(38, "~{INT}/~{PME2}", "output");
            check(43, "LDO_O", "output");
            check(45, "XO", "output");
            check(48, "ISET", "passive");
            check(49, "P_GND", "power_in");
        }
        "KSZ9563RNX" | "KSZ9893RNX" => {
            check(25, "RX_CLK/REFCLKO", "bidirectional");
            check(33, "TX_CLK/REFCLKI", "bidirectional");
            check(45, "~{INTRP}", "open_collector");
            check(59, "GND", "power_in");
            check(65, "GND", "passive");
            if name == "KSZ9893RNX" {
                check(39, "NC", "no_connect");
                check(40, "NC", "no_connect");
            } else {
                check(39, "GPIO_1", "bidirectional");
                check(40, "GPIO_2", "bidirectional");
            }
        }
        _ => panic!("missing KSZ pinout for {name}"),
    }
}

#[test]
fn kicad_ethernet_ksz_straps_and_test_modes() -> Result<(), String> {
    super::check_functions(
        LIBRARY,
        &[
            (
                "KSZ8081MLX",
                &[
                    ("14", "NC", "no_connect"),
                    ("15", "CLKIN_25MHz", "input"),
                    ("20", "PHYAD0", "input"),
                    ("28", "RXC", "output"),
                    ("32", "~{INTRP}", "open_collector"),
                    ("33", "TXC_MII", "output"),
                ],
            ),
            (
                "KSZ8081MLX",
                &[
                    ("18", "NAND1", "input"),
                    ("32", "~{NAND_Tree}", "input"),
                    ("40", "NAND19", "input"),
                    ("41", "NAND_OUT", "output"),
                    ("44", "TEST", "input"),
                ],
            ),
            (
                "KSZ9031RNXCA",
                &[
                    ("17", "PHYAD0", "input"),
                    ("27", "RXD3", "output"),
                    ("33", "RX_DV", "output"),
                    ("35", "RX_CLK", "output"),
                    ("38", "~{PME2}", "output"),
                    ("43", "NC", "no_connect"),
                ],
            ),
            (
                "KSZ9031RNXCA",
                &[
                    ("15", "NAND1", "input"),
                    ("37", "NAND13", "input"),
                    ("41", "NAND_OUT", "output"),
                ],
            ),
        ],
    )
}

#[test]
fn kicad_ethernet_ksz_switch_clock_and_management_modes() -> Result<(), String> {
    super::check_functions(
        LIBRARY,
        &[
            (
                "KSZ9563RNX",
                &[
                    ("25", "MII_PHY_RX_CLK", "output"),
                    ("33", "MII_PHY_TX_CLK", "output"),
                    ("39", "GPIO_1_CAPTURE", "input"),
                    ("40", "GPIO_2_TRIGGER", "output"),
                    ("48", "SDA", "bidirectional"),
                ],
            ),
            (
                "KSZ9893RNX",
                &[
                    ("25", "MII_MAC_RX_CLK", "input"),
                    ("33", "MII_MAC_TX_CLK", "input"),
                    ("48", "MDIO", "bidirectional"),
                    ("50", "MDC", "input"),
                ],
            ),
            (
                "KSZ9563RNX",
                &[
                    ("25", "REFCLKO", "output"),
                    ("28", "NC_RMII", "no_connect"),
                    ("33", "NC_RMII", "no_connect"),
                    ("47", "SPI_SDO", "output"),
                    ("48", "SDI", "input"),
                ],
            ),
            (
                "KSZ9893RNX",
                &[
                    ("25", "NC_RMII", "no_connect"),
                    ("28", "RMII_RX_ER", "output"),
                    ("33", "REFCLKI", "input"),
                    ("36", "NC_RMII", "no_connect"),
                ],
            ),
            (
                "KSZ9893RNX",
                &[
                    ("25", "RGMII_RX_CLK", "output"),
                    ("27", "RX_CTL", "output"),
                    ("33", "RGMII_TX_CLK", "input"),
                    ("35", "TX_CTL", "input"),
                ],
            ),
        ],
    )
}

fn hub_ports(name: &str) -> u8 {
    match name {
        "LAN9512" | "LAN9512i" => 2,
        "LAN9513" | "LAN9513i" => 3,
        "LAN9514" | "LAN9514i" => 4,
        _ => panic!("unknown hub {name}"),
    }
}

pub(super) fn check_hub_placement(name: &str, unit: u16, pads: &[String]) {
    let ports = hub_ports(name);
    let has = |n: u8| pads.contains(&n.to_string());
    if unit == 1 {
        assert!(has(13) && has(47) && has(65));
        assert!(!has(1));
    } else {
        for (port, group) in [
            (2, [1, 2, 14]),
            (3, [3, 4, 16]),
            (4, [6, 7, 17]),
            (5, [8, 9, 18]),
        ] {
            for n in group {
                assert_eq!(has(n), port <= ports + 1, "{name} pad {n}");
            }
        }
        assert!(!has(65));
    }
}

fn check_hub(part: &tiara_parts::Component, name: &str, check: impl Fn(u8, &str, &str)) {
    let ports = hub_ports(name);
    assert!(
        part.field("Footprint")
            .ends_with("QFN-64-1EP_9x9mm_P0.5mm_EP7.3x7.3mm")
    );
    let desc = part.field("Description");
    assert!(desc.contains(&format!("{ports}-port")) && desc.contains("QFN-64"));
    assert!(desc.contains(if name.ends_with('i') {
        "-40°C to +85°C"
    } else {
        "0°C to +70°C"
    }));
    // Figure 2-2 puts the Ethernet PLL on the far side of the ferrite.
    check(15, "VDD18CORE", "power_out");
    check(38, "VDD18CORE", "passive");
    check(48, "VDD18ETHPLL", "power_in");
    check(62, "VDD18USBPLL", "power_out");
    check(65, "VSS", "power_in");
    check(60, "XO", "output");
    check(61, "XI", "input");
    check(13, "TEST1", "no_connect");
    check(34, "TEST2", "input");
    check(40, "TEST3", "input");
    check(47, "TEST4", "no_connect");
    for (n, label) in [
        (52, "RXP"),
        (53, "RXN"),
        (55, "TXP"),
        (56, "TXN"),
        (58, "USBDM0"),
        (59, "USBDP0"),
    ] {
        check(n, label, "bidirectional");
    }
    for (port, minus, control) in [(2, 1, 14), (3, 3, 16), (4, 6, 17), (5, 8, 18)] {
        if port <= ports + 1 {
            check(minus, &format!("USBDM{port}"), "bidirectional");
            check(minus + 1, &format!("USBDP{port}"), "bidirectional");
            check(control, &format!("PRTCTL{port}"), "bidirectional");
        } else {
            for n in [minus, minus + 1, control] {
                check(n, "NC", "no_connect");
            }
        }
    }
}

#[test]
fn kicad_ethernet_usb_hub_functions_survive_reload() -> Result<(), String> {
    super::check_unit_functions(
        LIBRARY,
        &[
            (
                "LAN9512i",
                1,
                &[
                    ("20", "~{FDX_LED}", "open_collector"),
                    ("21", "~{LNKA_LED}", "open_collector"),
                    ("22", "~{SPD_LED}", "open_collector"),
                    ("60", "NC", "no_connect"),
                    ("61", "CLKIN_25MHz", "input"),
                ],
            ),
            (
                "LAN9513",
                1,
                &[
                    ("20", "GPIO0_IN", "input"),
                    ("21", "GPIO1_OD", "open_collector"),
                    ("22", "GPIO2_OUT", "output"),
                    ("35", "GPIO3_IN", "input"),
                    ("43", "GPIO7_OD", "open_collector"),
                ],
            ),
            (
                "LAN9512",
                2,
                &[
                    ("14", "PWR_EN2", "open_collector"),
                    ("16", "~{OC3}", "input"),
                ],
            ),
            (
                "LAN9513i",
                2,
                &[
                    ("17", "PWR_EN4", "open_collector"),
                    ("52", "MDI_RXP", "input"),
                    ("56", "MDI_TXN", "output"),
                ],
            ),
            (
                "LAN9514i",
                2,
                &[
                    ("18", "~{OC5}", "input"),
                    ("52", "MDIX_TXP", "output"),
                    ("53", "MDIX_TXN", "output"),
                    ("55", "MDIX_RXP", "input"),
                    ("56", "MDIX_RXN", "input"),
                ],
            ),
        ],
    )
}

fn check_lan(name: &str, check: impl Fn(u8, &str, &str)) {
    check(2, "LED2/~{INTSEL}", "bidirectional");
    check(3, "LED1/REGOFF", "bidirectional");
    check(6, "VDDCR", "power_out");
    if name == "LAN8710A" {
        // DS00002164B marks straps with an underline, independently of polarity.
        for (n, label) in [
            (7, "RXCLK/PHYAD1"),
            (8, "RXD3/PHYAD2"),
            (9, "RXD2/RMIISEL"),
            (10, "RXD1/MODE1"),
            (11, "RXD0/MODE0"),
            (13, "RXER/RXD4/PHYAD0"),
            (15, "COL/CRS_DV/MODE2"),
        ] {
            check(n, label, "bidirectional");
        }
        check(18, "~{INT}/TXER/TXD4", "bidirectional");
        check(19, "~{RST}", "input");
        check(33, "VSS", "power_in");
    } else {
        check(10, "RXER/PHYAD0", "bidirectional");
        check(14, "~{INT}/REFCLKO", "open_collector");
        check(15, "~{RST}", "input");
        check(25, "VSS", "power_in");
    }
    let start = if name == "LAN8710A" { 28 } else { 20 };
    for (n, label) in (start..).zip(["TXN", "TXP", "RXN", "RXP"]) {
        check(n, label, "bidirectional");
    }
}

#[test]
fn kicad_ethernet_lan_straps_and_runtime_outputs() -> Result<(), String> {
    super::check_functions(
        LIBRARY,
        &[
            (
                "LAN8710A",
                &[
                    ("2", "~{INTSEL}", "input"),
                    ("3", "REGOFF", "input"),
                    ("6", "VDDCR_EXT", "power_in"),
                    ("7", "PHYAD1", "input"),
                    ("8", "PHYAD2", "input"),
                    ("9", "RMIISEL", "input"),
                    ("10", "MODE1", "input"),
                    ("11", "MODE0", "input"),
                    ("13", "PHYAD0", "input"),
                    ("15", "MODE2", "input"),
                ],
            ),
            (
                "LAN8710A",
                &[
                    ("13", "RXD4", "output"),
                    ("15", "COL", "output"),
                    ("18", "TXD4", "input"),
                ],
            ),
            (
                "LAN8720A",
                &[
                    ("4", "NC", "no_connect"),
                    ("5", "CLKIN_50MHz", "input"),
                    ("10", "PHYAD0", "input"),
                    ("14", "~{INT}", "open_collector"),
                ],
            ),
            (
                "LAN8742A",
                &[
                    ("2", "~{INT}", "output"),
                    ("3", "~{PME}", "output"),
                    ("4", "NC", "no_connect"),
                    ("5", "CLKIN_25MHz", "input"),
                    ("10", "RXER", "output"),
                    ("14", "REFCLKO", "output"),
                    ("20", "MDIX_RXN", "input"),
                    ("22", "MDIX_TXN", "output"),
                ],
            ),
        ],
    )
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
