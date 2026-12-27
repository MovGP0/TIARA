const MAC: &str = "MCU_NXP_MAC7100";
const MCORE: &str = "MCU_NXP_MCore";
const NTAG: &str = "MCU_NXP_NTAG";

#[test]
fn kicad_nxp_mcu_checks_references_and_package_bonds() -> Result<(), String> {
    super::check_libraries([(MAC, 2), (MCORE, 1), (NTAG, 1)], |part, name, style| {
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
        let count = match name {
            "MAC7101" | "MAC7111" => {
                // MAC7100EC table 38. Both devices need TEST tied to ground.
                assert!(pad("62", "TEST", "input"));
                assert!(pad("110", "VRH", "input") && pad("111", "VRL", "input"));
                for n in ["53", "54", "57", "59", "126", "127"] {
                    assert!(
                        pins.iter()
                            .any(|p| p.number == n && p.electrical == "power_in")
                    );
                }
                assert_eq!(
                    pins.iter()
                        .filter(|p| p
                            .functions
                            .iter()
                            .any(|f| f.name == "Debug Status" && f.electrical == "output"))
                        .count(),
                    16
                );
                assert_eq!(has("AN15_B"), name == "MAC7101");
                assert_eq!(has("ADDR21"), name == "MAC7111");
                assert_eq!(has("DATA0"), name == "MAC7111");
                assert_eq!(pad("79", "VSSX", "power_in"), name == "MAC7101");
                144
            }
            "MMC2114CFCPU" => {
                assert!(pad("94", "TDO", "tri_state"));
                assert!(pad("44", "TEST", "input") && pad("42", "ICOC11", "bidirectional"));
                assert!(pad("59", "NC", "no_connect") && pad("99", "DE", "bidirectional"));
                assert!(pins.iter().any(|p| p.number == "59" && p.hidden));
                assert_eq!(
                    part.field("Footprint"),
                    "Package_QFP:LQFP-100_14x14mm_P0.5mm"
                );
                // The PU package supports single-chip mode only.
                assert!(!has("D31") && !has("SHS") && !has("TEA"));
                100
            }
            "NHS3100" => {
                assert!(
                    pins.iter()
                        .any(|p| p.number == "10" && p.electrical == "no_connect" && p.hidden)
                );
                assert!(pad("19", "LB", "passive") && pad("20", "LA", "passive"));
                assert!(pad("8", "VSS", "power_in"));
                for n in ["17", "18", "21", "22", "23", "24", "25"] {
                    assert!(pad(n, "VSS", "passive"));
                }
                25
            }
            _ => return,
        };
        let numbers = pins
            .iter()
            .map(|p| p.number.parse::<usize>())
            .collect::<Result<std::collections::BTreeSet<_>, _>>();
        assert_eq!(pins.len(), count);
        assert_eq!(numbers, Ok((1..=count).collect()));
    })
}

#[test]
fn kicad_nxp_mcu_keeps_peripheral_selections_on_reload() -> Result<(), String> {
    super::check_functions(
        MAC,
        &[
            (
                "MAC7101",
                &[
                    ("22", "PCS2_A", "output"),
                    ("76", "SCK_B", "bidirectional"),
                    ("122", "AN15_B", "input"),
                ],
            ),
            (
                "MAC7111",
                &[
                    ("79", "AS", "output"),
                    ("123", "ADDR21", "output"),
                    ("138", "DATA0", "bidirectional"),
                ],
            ),
        ],
    )?;
    super::check_functions(
        MCORE,
        &[(
            "MMC2114CFCPU",
            &[
                ("42", "IC11", "input"),
                ("60", "TSIZ0", "output"),
                ("75", "AN56", "input"),
            ],
        )],
    )?;
    super::check_functions(
        NTAG,
        &[(
            "NHS3100",
            &[
                ("5", "MISO", "output"),
                ("6", "MOSI", "input"),
                ("15", "CT32B_M0", "output"),
                ("16", "CT32B_M1", "output"),
            ],
        )],
    )
}
