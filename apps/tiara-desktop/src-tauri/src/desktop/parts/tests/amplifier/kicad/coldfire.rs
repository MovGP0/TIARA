const LIB: &str = "MCU_NXP_ColdFire";

#[test]
fn kicad_coldfire_checks_bonded_pins_by_package() -> Result<(), String> {
    super::check_libraries([(LIB, 6)], |part, name, style| {
        let pins: Vec<_> = part.pins.iter().filter(|p| p.style == style).collect();
        let pad = |n: &str, label: &str, role: &str| {
            pins.iter()
                .any(|p| p.number == n && p.name == label && p.electrical == role)
        };
        let has = |label: &str| {
            pins.iter()
                .flat_map(|p| &p.functions)
                .any(|f| f.name == label)
        };
        let (count, nc): (usize, &[&str]) = match name {
            "MCF5211CAE66" | "MCF5212CAE66" => {
                assert!(!has("CANTX") && !has("CANRX"));
                (64, &[])
            }
            "MCF5213-LQFP100" => {
                assert!(has("CANTX") && has("CANRX"));
                (100, &[])
            }
            "MCF5282" => {
                for n in ["A6", "C11"] {
                    assert!(pad(n, "VPP", "power_in"));
                }
                for (n, label) in [
                    ("R1", "PQB3"),
                    ("R2", "PQB1"),
                    ("T2", "PQB2"),
                    ("T3", "PQB0"),
                ] {
                    assert!(pad(n, label, "bidirectional"));
                }
                assert!(pad("T8", "EXTAL", "input"));
                (256, &["D8", "D13", "F4", "K4", "M13", "N4", "N9"])
            }
            "MCF5328-BGA256" => {
                assert!(pad("N13", "PLL_TEST", "no_connect"));
                assert!(pad("D3", "FEC_TXD3", "output") && pad("T8", "D0", "bidirectional"));
                assert!(pad("D12", "~{FB_CS0}", "output") && pad("G13", "~{TA}", "input"));
                assert!(!has("CANTX") && !has("CANRX"));
                (256, &["A1", "F12", "T1", "T16"])
            }
            "MCF5407" => {
                assert!(pad("174", "CLKIN", "input"));
                (208, &["179"])
            }
            _ => return,
        };
        assert_eq!(pins.len(), count);
        assert!(!part.field("Footprint").is_empty());
        for &n in nc {
            assert!(pad(n, "NC", "no_connect") && pins.iter().any(|p| p.number == n && p.hidden));
        }
        let numbers = pins
            .iter()
            .map(|p| p.number.clone())
            .collect::<std::collections::BTreeSet<_>>();
        let expected = if count == 256 {
            "ABCDEFGHJKLMNPRT"
                .chars()
                .flat_map(|row| (1..=16).map(move |col| format!("{row}{col}")))
                .collect()
        } else {
            (1..=count).map(|n| n.to_string()).collect()
        };
        assert_eq!(numbers, expected);
    })
}

#[test]
fn kicad_coldfire_keeps_peripheral_selections_on_reload() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            (
                "MCF5211CAE66",
                &[("13", "UTXD1", "output"), ("42", "PWM5", "output")],
            ),
            (
                "MCF5212CAE66",
                &[
                    ("13", "QSPI_DOUT", "output"),
                    ("42", "GPT2", "bidirectional"),
                ],
            ),
            (
                "MCF5213-LQFP100",
                &[
                    ("9", "CANTX", "output"),
                    ("11", "CANRX", "input"),
                    ("17", "UTXD1", "output"),
                ],
            ),
            (
                "MCF5282",
                &[("D9", "ERXD0", "input"), ("R1", "AN3", "input")],
            ),
            (
                "MCF5328-BGA256",
                &[
                    ("E1", "U2TXD", "output"),
                    ("N6", "SD_DQM0", "output"),
                    ("D3", "ULPI_DATA3", "bidirectional"),
                ],
            ),
            (
                "MCF5407",
                &[
                    ("35", "A24", "bidirectional"),
                    ("44", "A31", "bidirectional"),
                    ("203", "~{DACK1}", "output"),
                ],
            ),
        ],
    )
}
