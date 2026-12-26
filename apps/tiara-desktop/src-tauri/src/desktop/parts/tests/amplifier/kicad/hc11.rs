use tiara_parts::Component;

const LIB: &str = "MCU_NXP_HC11";

#[test]
fn kicad_hc11_preserves_package_wiring_and_variant_memory() -> Result<(), String> {
    super::check_libraries([(LIB, 10)], check)
}

fn check(component: &Component, name: &str, style: u16) {
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    let verify = |n: &str, label: &str, role: &str| {
        let p = pins
            .iter()
            .find(|p| p.number == n)
            .unwrap_or_else(|| panic!("{name} pad {n}"));
        assert_eq!(p.name, label, "{name} pad {n}");
        assert_eq!(p.electrical, role, "{name} pad {n}");
        assert_eq!(p.hidden, role == "no_connect");
    };
    let description = component.field("Description");
    let (total, reset) = match name {
        "68HC11" | "68HC11A8" => {
            verify("5", "PA3", "output");
            verify("20", "PE3", "input");
            verify("21", "VRL", "power_in");
            assert!(!pins.iter().any(|p| p.name == "PE4"));
            (48, "39")
        }
        "68HC711_PLCC" => {
            verify("1", "EVSS", "power_in");
            verify("2", "VSS", "power_in");
            verify("27", "PA3", "bidirectional");
            verify("31", "NC", "no_connect");
            verify("32", "PB7", "bidirectional");
            (44, "14")
        }
        "68HC11F1" | "MC68HC11F1CC" => {
            verify("6", "EXTAL", "input");
            verify("7", "XTAL", "output");
            verify("12", "PC3", "bidirectional");
            verify("24", "PG3", "bidirectional");
            verify("42", "PA0", "bidirectional");
            verify("50", "PB0", "output");
            verify("58", "PF0", "output");
            (68, "17")
        }
        _ => {
            let memory = match name {
                "68HC11_PLCC" => "MC68HC11A family",
                "MC68HC11A0CC" => "ROMless, no EEPROM",
                "MC68HC11A1CC" => "ROMless, 512 bytes EEPROM",
                "MC68HC11A7CC" => "8 kB ROM, no EEPROM",
                "MC68HC11A8CC" => "8 kB ROM, 512 bytes EEPROM",
                _ => panic!("unchecked variant {name}"),
            };
            assert!(description.contains(memory), "{name} {description}");
            verify("27", "PA7", "bidirectional");
            verify("34", "PA0", "input");
            verify("44", "PE4", "input");
            (52, "17")
        }
    };
    assert_eq!(pins.len(), total);
    verify(reset, "~{RESET}", "bidirectional");
}

#[test]
fn kicad_hc11_selects_bus_timer_and_programming_roles() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            (
                "68HC11A8",
                &[
                    ("1", "PAI", "input"),
                    ("5", "OC1", "output"),
                    ("24", "VSTBY", "power_in"),
                    ("25", "~{LIR}", "open_collector"),
                    ("26", "AS", "output"),
                    ("28", "R/~{W}", "output"),
                    ("31", "AD0", "bidirectional"),
                    ("47", "~{SS}", "input"),
                ],
            ),
            (
                "MC68HC11A7CC",
                &[
                    ("16", "AD7", "bidirectional"),
                    ("22", "MISO", "bidirectional"),
                    ("23", "MOSI", "bidirectional"),
                    ("50", "AN7", "input"),
                ],
            ),
            (
                "68HC711_PLCC",
                &[
                    ("11", "VPP", "power_in"),
                    ("12", "R/~{W}", "output"),
                    ("13", "AS", "output"),
                    ("15", "~{CE}", "input"),
                    ("27", "IC4", "input"),
                    ("32", "A15", "output"),
                ],
            ),
            (
                "MC68HC11F1CC",
                &[
                    ("9", "D0", "bidirectional"),
                    ("20", "~{CSPROG}", "output"),
                    ("23", "CSIO2", "output"),
                    ("39", "IC4", "input"),
                    ("43", "A15", "output"),
                    ("58", "A0", "output"),
                ],
            ),
        ],
    )
}
