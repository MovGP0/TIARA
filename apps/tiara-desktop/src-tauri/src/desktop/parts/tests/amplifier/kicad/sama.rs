use tiara_parts::Component;

const LIB: &str = "MCU_Microchip_SAMA";

#[test]
fn kicad_sama_keeps_all_bga_balls_and_supply_groups_in_both_styles() -> Result<(), String> {
    super::check_libraries([(LIB, 2)], check)
}

#[test]
fn kicad_sama_routes_signals_on_separate_pio_and_backup_units() -> Result<(), String> {
    super::check_unit_functions(
        LIB,
        &[
            ("ATSAMA5D21", 1, &[("P9", "QSPI0_SCK", "output")]),
            (
                "ATSAMA5D21",
                2,
                &[("B1", "PDMIC_DAT", "input"), ("B2", "PDMIC_CLK", "output")],
            ),
            ("ATSAMA5D21", 3, &[("J8", "ISC_VSYNC", "input")]),
            (
                "ATSAMA5D21",
                4,
                &[("H4", "AD0", "input"), ("G6", "TCK", "input")],
            ),
            (
                "SAMA7D65-4HB",
                4,
                &[
                    ("U18", "SDMMC0_CK", "output"),
                    ("A2", "AD14", "input"),
                    ("N21", "QSPI0_IO7", "bidirectional"),
                ],
            ),
            (
                "SAMA7D65-4HB",
                5,
                &[("G14", "CANTX0", "output"), ("F14", "CANRX0", "input")],
            ),
            (
                "SAMA7D65-4HB",
                6,
                &[("J10", "WKUP2", "input"), ("A4", "WKUP5", "input")],
            ),
        ],
    )
}

fn check(component: &Component, name: &str, style: u16) {
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    let ball = |n: &str, label: &str, role: &str| {
        let p = pins
            .iter()
            .find(|p| p.number == n)
            .unwrap_or_else(|| panic!("{name} ball {n}"));
        assert_eq!(p.name, label, "{name} ball {n}");
        assert_eq!(p.electrical, role, "{name} ball {n}");
    };
    let (balls, ports) = match name {
        "ATSAMA5D21" => {
            // Table 6-2 in revision L omits C9. Revision C lists DDR_D5 there.
            ball("C9", "DDR_D5", "bidirectional");
            for (n, signal) in [
                ("A8", "DDR_DQSN0"),
                ("B8", "DDR_DQS0"),
                ("K13", "DDR_DQSN1"),
                ("K14", "DDR_DQS1"),
            ] {
                ball(n, signal, "bidirectional");
            }
            ball("C12", "DDR_VREF", "input");
            ball("F11", "~{DDR_CS}", "output");
            ball("L7", "VBG", "passive");
            assert!(
                pins.iter()
                    .flat_map(|p| &p.functions)
                    .all(|f| !f.name.starts_with("CAN") && !f.name.starts_with("PTC_"))
            );
            (196, 72)
        }
        "SAMA7D65-4HB" => {
            // The regulator and power sequence specify the directions on E3 and W14.
            ball("E3", "VDDOUT25", "power_out");
            ball("W14", "VDDIN25", "power_in");
            ball("E4", "~{RST_OUT}", "open_collector");
            ball("AA2", "DDR_ZQ", "input");
            ball("Y20", "MIPI_DN0", "bidirectional");
            ball("Y21", "MIPI_DP0", "bidirectional");
            ball("W21", "MIPI_DP1", "output");
            ball("V21", "MIPI_CLKP", "output");
            (343, 142)
        }
        _ => panic!("unchecked package {name}"),
    };
    assert_eq!(pins.len(), balls);
    let unique: std::collections::BTreeSet<_> = pins.iter().map(|p| &p.number).collect();
    assert_eq!(unique.len(), balls);
    assert_eq!(
        pins.iter()
            .filter(|p| matches!(p.name.as_bytes(), [b'P', b'A'..=b'E', b'0'..=b'9', ..]))
            .count(),
        ports
    );
}

pub(super) fn bonds(name: &str, unit: u16) -> &'static [&'static [&'static str]] {
    match (name, unit) {
        ("ATSAMA5D21", 5) => &[
            &["H2", "K3"],
            &["J2", "K4"],
            &["E8", "G8", "H8", "H9", "J5"],
            &["F8", "G7", "G9", "H7", "J4"],
            &["D7", "F4"],
            &["E4", "E7"],
            &["K8", "L11"],
            &["K9", "L12"],
        ],
        ("ATSAMA5D21", 6) => &[
            &["C12", "H12"],
            &["C6", "E10", "E12", "G10", "G12", "H11", "J10"],
            &["C7", "D12", "E9", "F12", "G11", "H10", "J11"],
        ],
        ("SAMA7D65-4HB", 1) => &[
            &["E1", "E7", "H1", "V9"],
            &[
                "A1", "A11", "A14", "A17", "A21", "AA1", "AA11", "AA14", "AA17", "AA21", "AA8",
                "AA9", "B6", "C4", "C7", "D13", "D9", "E15", "E21", "F16", "G15", "G17", "H14",
                "H21", "H8", "H9", "J18", "J4", "K11", "L1", "L11", "L15", "L21", "N18", "N4",
                "P1", "P14", "P21", "P8", "R11", "R17", "R5", "R7", "T17", "T5", "U1", "U21", "U7",
                "V13", "W5",
            ],
            &["E5", "J6"],
            &[
                "B2", "F15", "F6", "H3", "J13", "J16", "J9", "N13", "N16", "T15", "U16", "U17",
                "U19", "V19",
            ],
            &["B20", "E16", "E17", "E19", "F17"],
            &[
                "AA5", "M11", "N12", "N6", "N9", "P13", "P3", "T6", "T7", "T9", "U3", "U5", "U6",
                "W8", "Y2",
            ],
            &["R15", "U15"],
        ],
        _ => &[],
    }
}
