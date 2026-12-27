const LIBRARY: &str = "MCU_STC";

#[test]
fn kicad_stc_checks_8051_clocks_reset_and_analog_pins() -> Result<(), String> {
    super::check_libraries([(LIBRARY, 10)], |component, name, style| {
        let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
        let desc = component.field("Description");
        let routes = |n: &str, label: &str, role: &str| {
            pins.iter().any(|p| {
                p.number == n
                    && p.functions
                        .iter()
                        .any(|f| f.name == label && f.electrical == role)
            })
        };
        let data = component.field("Datasheet");
        assert!(data.starts_with("https://stcmicro.com/datasheet/"));
        let stc15 = name.ends_with("SOP16");
        let dfn = name.ends_with("DFN8");
        let (reset, label, adc, gpio) = if stc15 {
            assert!(data.ends_with("STC15-English.pdf"));
            assert_eq!(desc.contains("fixed 24 MHz"), name.starts_with("IRC"));
            assert_eq!(
                desc.contains("IAP in program flash"),
                !name.starts_with("STC")
            );
            assert!(routes("15", "RSTOUT_LOW", "output"));
            ("5", "RST", 0, 14)
        } else if dfn {
            // The substrate can float. It must not be joined to ground internally.
            assert!(pins.iter().any(|p| p.number == "9"
                && p.name == "EPAD"
                && p.electrical == "passive"
                && !p.hidden));
            assert!(routes("1", "T1CLKO", "output"));
            assert!(routes("6", "CCP0_{2}", "bidirectional"));
            ("1", "~{RST}", 6, 6)
        } else {
            assert!(routes("5", "XTALO", "output") && routes("6", "XTALI", "input"));
            assert_eq!(
                desc.contains("IAP in program flash"),
                name.starts_with("STC8G1K17")
            );
            ("7", "~{RST}", 15, 18)
        };
        assert_eq!(pins.len(), gpio + 2 + usize::from(dfn));
        assert_eq!(
            pins.iter()
                .filter(|p| p.electrical == "bidirectional")
                .count(),
            gpio
        );
        assert!(pins.iter().any(|p| p.number == reset && p.name == "P5.4"));
        assert!(routes(reset, label, "input"), "{name}");
        let mut channels: Vec<_> = pins
            .iter()
            .flat_map(|p| &p.functions)
            .filter_map(|f| {
                f.name
                    .strip_prefix("ADC")
                    .and_then(|n| n.parse::<u8>().ok())
            })
            .collect();
        channels.sort_unstable();
        assert_eq!(channels, (0..adc).collect::<Vec<_>>(), "{name}");
    })
}

#[test]
fn kicad_stc_keeps_pin_choices_on_wired_reload() -> Result<(), String> {
    super::check_functions(
        LIBRARY,
        &[
            (
                "STC15W204S-35x-SOP16",
                &[
                    ("5", "RST", "input"),
                    ("9", "T2CLKO", "output"),
                    ("15", "RSTOUT_LOW", "output"),
                ],
            ),
            (
                "IRC15W207S-35x-SOP16",
                &[("1", "CMPO", "output"), ("7", "CMP+", "input")],
            ),
            (
                "STC8G1K04-38I-TSSOP20",
                &[
                    ("7", "~{RST}", "input"),
                    ("17", "ADC14", "input"),
                    ("18", "CCP2_2", "bidirectional"),
                ],
            ),
            (
                "STC8G1K17-38I-TSSOP20",
                &[
                    ("13", "SCL_4", "bidirectional"),
                    ("14", "SDA_4", "bidirectional"),
                ],
            ),
            (
                "STC8G1K08A-36I-DFN8",
                &[
                    ("1", "T1CLKO", "output"),
                    ("6", "CCP0_{2}", "bidirectional"),
                ],
            ),
        ],
    )
}
