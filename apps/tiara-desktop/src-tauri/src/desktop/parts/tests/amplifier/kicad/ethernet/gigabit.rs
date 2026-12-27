use super::LIBRARY;

const RTL: &str = "RTL8211EG-VB-CG";
const VSC: &str = "VSC8541XMV-0x";
const I210: &str = "WGI210AT";

pub(super) fn check_pins(part: &tiara_parts::Component, name: &str, style: u16) {
    let count = if name == VSC { 69 } else { 65 };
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
            RTL => matches!(n, 4 | 16 | 17 | 63 | 65),
            VSC => matches!(n, 28 | 34 | 39 | 44 | 65 | 66),
            I210 => matches!(n, 27 | 41 | 64),
            _ => panic!("untested Gigabit controller {name}"),
        };
        assert_eq!(pin(n).hidden, hidden, "{name} pad {n}");
    }
    let package = match name {
        RTL => "QFN-64-1EP_9x9mm_P0.5mm_EP3.8x3.8mm",
        VSC => "QFN-68-1EP_8x8mm_P0.4mm_EP5.2x5.2mm",
        _ => "QFN-64-1EP_9x9mm_P0.5mm_EP3.4x3.4mm",
    };
    assert!(part.field("Footprint").ends_with(package));
    let description = part.field("Description");
    match name {
        RTL => {
            assert!(!description.contains("RMII"));
            check(3, "REG_OUT", "power_out");
            for n in [20, 26, 37] {
                check(n, "DVDD33_IO", "power_in");
            }
            check(49, "DVDD33", "power_in");
            check(55, "~{PME}", "open_collector");
            check(56, "~{INT}", "open_collector");
            check(65, "GND", "passive");
            assert_eq!(pin(34).shape, "clock");
        }
        VSC => {
            check(51, "~{MDINT}", "open_collector");
            check(53, "~{RESET}", "input");
            check(59, "~{LED1}", "tri_state");
            check(60, "~{LED0}", "tri_state");
            check(69, "VSS", "power_in");
            for (pair, n) in [(3, 3), (2, 6), (1, 9), (0, 12)] {
                check(n, &format!("P0_D{pair}N"), "bidirectional");
                check(n + 1, &format!("P0_D{pair}P"), "bidirectional");
            }
        }
        _ => {
            assert!(description.contains("PCIe") && !description.contains("SerDes"));
            check(4, "JTAG_TDO", "open_collector");
            check(12, "NVM_SI", "tri_state");
            check(22, "NC", "no_connect");
            check(35, "~{SMB_ALRT}", "open_collector");
            check(51, "VDD3p3", "power_in");
            check(56, "VDD1p5", "power_in");
            check(65, "GND", "power_in");
            for (pair, n) in [(0, 57), (1, 54), (2, 52), (3, 49)] {
                check(n, &format!("MDI_MINUS[{pair}]"), "bidirectional");
                check(n + 1, &format!("MDI_PLUS[{pair}]"), "bidirectional");
            }
        }
    }
}

#[test]
fn kicad_ethernet_realtek_straps_and_external_clock() -> Result<(), String> {
    super::super::check_unit_functions(
        LIBRARY,
        &[
            (
                RTL,
                1,
                &[
                    ("18", "PHY_AD2", "input"),
                    ("25", "SELRGV", "input"),
                    ("27", "TXDLY", "input"),
                    ("28", "RXDLY", "input"),
                    ("29", "AN0", "input"),
                    ("30", "AN1", "input"),
                    ("31", "MODE", "input"),
                    ("50", "PHY_AD0", "input"),
                    ("51", "PHY_AD1", "input"),
                ],
            ),
            (
                RTL,
                1,
                &[
                    ("1", "NC", "no_connect"),
                    ("5", "MDIX_RX+", "input"),
                    ("9", "MDIX_TX-", "output"),
                    ("11", "MDIX_DD+", "bidirectional"),
                    ("15", "MDIX_DC-", "bidirectional"),
                    ("18", "RXCTL", "output"),
                    ("35", "TXCTL", "input"),
                    ("61", "CLKIN_50M", "input"),
                    ("62", "GND_EXT", "passive"),
                ],
            ),
        ],
    )
}

#[test]
fn kicad_ethernet_vsc8541_managed_address_and_rmii() -> Result<(), String> {
    super::super::check_unit_functions(
        LIBRARY,
        &[
            (
                VSC,
                1,
                &[
                    ("29", "PHYAD0", "input"),
                    ("27", "PHYAD1", "input"),
                    ("26", "PHYAD2", "input"),
                    ("25", "PHYAD3", "input"),
                    ("30", "PHYAD4", "input"),
                    ("32", "UNMANAGED", "input"),
                    ("36", "MAC_MODE", "input"),
                ],
            ),
            (
                VSC,
                1,
                &[
                    ("25", "RMII_RX_ER", "output"),
                    ("30", "CRS_DV", "output"),
                    ("32", "RMII_CLKOUT", "output"),
                    ("37", "RMII_CLKIN", "input"),
                    ("42", "RMII_TX_ER", "input"),
                    ("59", "LED_CLK", "output"),
                    ("60", "LED_DATA", "output"),
                    ("63", "CLKIN_125M", "input"),
                    ("64", "NC", "no_connect"),
                ],
            ),
            (
                VSC,
                1,
                &[
                    ("23", "UNMG_ADDR1", "input"),
                    ("24", "UNMG_ADDR0", "input"),
                    ("30", "RMII_SEL", "input"),
                    ("59", "LED1_HI", "tri_state"),
                    ("60", "~{LED0_PP}", "output"),
                ],
            ),
        ],
    )
}

#[test]
fn kicad_ethernet_i210_copper_pairing_and_power_options() -> Result<(), String> {
    super::super::check_unit_functions(
        LIBRARY,
        &[
            (
                I210,
                1,
                &[
                    ("12", "SECURITY_EN", "input"),
                    ("22", "VEXT_PCIE", "power_in"),
                    ("28", "AUX_PWR1", "input"),
                    ("61", "~{PCIE_DIS}", "input"),
                ],
            ),
            (
                I210,
                1,
                &[
                    ("49", "BI_DD-", "bidirectional"),
                    ("53", "BI_DC+", "bidirectional"),
                    ("54", "MDIX_DA-", "bidirectional"),
                    ("58", "MDIX_DB+", "bidirectional"),
                    ("60", "AUX_PWR2", "input"),
                ],
            ),
        ],
    )
}
