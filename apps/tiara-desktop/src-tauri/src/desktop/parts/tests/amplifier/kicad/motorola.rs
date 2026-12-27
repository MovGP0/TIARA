const CLASSIC: &str = "CPU_NXP_6800";
const M68K: &str = "CPU_NXP_68000";

pub(super) fn bonds(name: &str) -> Option<&'static [&'static [&'static str]]> {
    Some(match name {
        "MC6802" | "MC68A02" | "MC68B02" => &[&["1", "21"]],
        "MC68000P" | "MC68010P" => &[&["14", "49"], &["16", "53"]],
        "MC68000FN" => &[&["14", "52"], &["16", "17", "56", "57"]],
        "MC68008FN" => &[&["17", "39"]],
        "MC68008P" => &[&["15", "35"]],
        _ => return None,
    })
}

#[test]
fn kicad_motorola_bus_release_and_clock_sources_follow_the_variant() -> Result<(), String> {
    super::check_libraries([(CLASSIC, 12)], |part, name, style| {
        let pins: Vec<_> = part.pins.iter().filter(|p| p.style == style).collect();
        let pad = |n: &str, label: &str, role: &str| {
            pins.iter()
                .any(|p| p.number == n && p.name == label && p.electrical == role)
        };
        assert_eq!(pins.len(), 40);
        let address: Vec<_> = pins
            .iter()
            .filter(|p| p.name.starts_with('A') && p.name[1..].parse::<u8>().is_ok())
            .collect();
        assert_eq!(address.len(), 16);
        // Only the 6802 keeps driving the address bus during HALT.
        let driver = if name.ends_with("02") {
            "output"
        } else {
            "tri_state"
        };
        assert!(address.iter().all(|p| p.electrical == driver));
        assert!(
            pins.iter()
                .any(|p| p.name == "R/~{W}" && p.electrical == driver)
        );
        if name.ends_with("09E") || name.ends_with("09") {
            let clock = if name.ends_with('E') {
                "input"
            } else {
                "output"
            };
            assert!(pad("34", "E", clock) && pad("35", "Q", clock));
            if name.ends_with('E') {
                assert!(pad("38", "LIC", "output") && pad("39", "TSC", "input"));
                assert!(part.field("Datasheet").ends_with("/6809E.pdf"));
            } else {
                assert!(pad("38", "EXTAL", "input") && pad("39", "XTAL", "passive"));
            }
        } else if name.ends_with("02") {
            assert!(pad("35", "VCC_STANDBY", "power_in") && pad("39", "EXTAL", "input"));
        } else {
            assert!(pad("35", "NC", "no_connect") && pad("38", "NC", "no_connect"));
            assert!(pad("3", "Phi1", "input") && pad("37", "Phi2", "input"));
        }
    })
}

#[test]
fn kicad_motorola_checks_interrupt_and_bus_pins_by_package() -> Result<(), String> {
    super::check_libraries([(M68K, 6)], |part, name, style| {
        let pins: Vec<_> = part.pins.iter().filter(|p| p.style == style).collect();
        let pad = |n: &str, label: &str, role: &str| {
            pins.iter()
                .any(|p| p.number == n && p.name == label && p.electrical == role)
        };
        let count = match name {
            "MC68000P" | "MC68010P" => {
                assert!(pad("23", "~{IPL2}", "input") && pad("25", "~{IPL0}", "input"));
                64
            }
            "MC68000FN" => {
                assert!(pad("18", "NC", "no_connect") && pad("31", "NC", "no_connect"));
                assert!(pad("26", "~{IPL1}", "input"));
                68
            }
            "MC68008P" => {
                assert!(pad("42", "~{IPL2}/~{IPL0}", "input"));
                assert!(!pins.iter().any(|p| p.name == "~{BGACK}" || p.name == "A20"));
                48
            }
            "MC68008FN" => {
                assert!(pad("13", "A21", "tri_state") && pad("36", "~{BGACK}", "input"));
                assert!(pad("46", "~{IPL2}", "input") && pad("47", "~{IPL0}", "input"));
                52
            }
            "MC68332" => {
                assert!(
                    pad("2", "VSS", "power_in")
                        && pad("19", "VSTBY", "power_in")
                        && pad("61", "VDDSYN", "power_in")
                );
                assert!(pad("52", "TXD", "output") && pad("53", "RXD", "input"));
                for n in 0..16 {
                    for prefix in ["D", "TPUCH"] {
                        let label = format!("{prefix}{n}");
                        assert!(
                            pins.iter()
                                .any(|p| p.name == label && p.electrical == "bidirectional")
                        );
                    }
                }
                132
            }
            _ => return,
        };
        assert_eq!(pins.len(), count);
        let numbers = pins
            .iter()
            .map(|p| p.number.parse::<usize>())
            .collect::<Result<std::collections::BTreeSet<_>, _>>();
        assert_eq!(numbers, Ok((1..=count).collect()));
    })
}

#[test]
fn kicad_motorola_mc68332_keeps_mux_selections_on_reload() -> Result<(), String> {
    // MC68332TS tables 2 and 16 agree on PE4 for DS. Figure 2 repeats PE5.
    super::check_functions(
        M68K,
        &[(
            "MC68332",
            &[
                ("46", "~{SS}", "input"),
                ("52", "PQS7", "bidirectional"),
                ("55", "DSI", "input"),
                ("71", "PF7", "bidirectional"),
                ("82", "PE5", "bidirectional"),
                ("85", "PE4", "bidirectional"),
                ("113", "~{CS0}", "tri_state"),
                ("124", "PC6", "output"),
                ("125", "ECLK", "output"),
            ],
        )],
    )
}
