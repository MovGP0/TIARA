use tiara_parts::Component;

pub(super) fn check(component: &Component, name: &str, style: u16, model: &str, case: &str) {
    for key in ["Description", "ki_keywords"] {
        let value = component.field(key);
        assert_eq!(value.contains("EOL"), model == "28", "{name} {key}");
        assert!(!value.contains("NRND") && !value.to_ascii_lowercase().contains("obsolete"));
    }
    let pins: Vec<_> = component
        .pins
        .iter()
        .filter(|pin| pin.style == style)
        .collect();
    let pin = |port: &str| {
        pins.iter()
            .find(|p| p.name.split('/').any(|s| s == port))
            .unwrap_or_else(|| panic!("{name} missing {port}"))
    };
    let has = |port: &str, signal: &str, role: &str| {
        pin(port)
            .functions
            .iter()
            .any(|f| f.name == signal && f.electrical == role)
    };
    let functions = match model {
        "26" => {
            assert!(has("PB0", "~{OC1A}", "output"));
            assert!(has("PB1", "OC1A", "output"));
            assert!(has("PB2", "SCK", "input") && has("PB2", "USCK", "bidirectional"));
            67
        }
        "28" => {
            assert!(component.field("Description").contains("end of life"));
            assert_eq!(pin("PA2").electrical, "output");
            assert!(has("PA2", "IR", "output"));
            // Port B is input-only during normal operation and drives data during flash reads.
            for i in 0..8 {
                let port = format!("PB{i}");
                assert_eq!(pin(&port).electrical, "input");
                assert!(has(&port, "LOW_LEVEL", "input"));
                assert!(has(&port, &format!("DATA[{i}]"), "bidirectional"));
            }
            29
        }
        "43" => {
            // STK600 TinyX3U sheet 1 confirms figure 19-1 over table 19-10.
            assert!(has("PA4", "~{OE}", "input"));
            assert!(has("PA5", "RDY/~{BSY}", "output"));
            assert!(has("PA6", "CLKI", "input"));
            assert_eq!(pin("LSW").electrical, "passive");
            62
        }
        "48" | "88" => {
            assert!(has("PB2", "OC1B", "output"));
            assert!(has("PC4", "SDA", "bidirectional"));
            assert!(has("PC5", "SCL", "bidirectional"));
            if matches!(case, "P" | "MM") { 73 } else { 79 }
        }
        "87" | "167" => {
            assert!(has("PA3", "ISRC", "output"));
            assert!(has("PA7", "XREF", "output") && has("PA7", "AREF", "input"));
            96
        }
        "441" | "841" => {
            assert!(has("PB0", "ADC11", "input"));
            assert!(has("PB1", "ADC10", "input"));
            assert!(has("PA1", "OC2B", "output"));
            assert!(has("PA2", "OC2A", "output"));
            115
        }
        "828" => {
            assert!(has("PB4", "DATA[6]", "bidirectional"));
            assert!(has("PC7", "OC1B", "output"));
            143
        }
        "1634" => {
            assert!(has("PB0", "ADC5", "input"));
            assert!(has("PB1", "ADC6", "input"));
            assert!(has("PA3", "SNS", "input"));
            92
        }
        _ => panic!("Unknown ATtiny {name}"),
    };
    assert_eq!(
        pins.iter()
            .map(|p| p.functions.len().saturating_sub(1))
            .sum::<usize>(),
        functions,
        "{name}"
    );
}

#[test]
fn tiny_programming_and_port_overrides_survive_reload() -> Result<(), String> {
    super::super::check_functions(
        super::LIB,
        &[
            (
                "ATtiny26L-8P",
                &[("1", "~{OC1A}", "output"), ("3", "USCK", "bidirectional")],
            ),
            (
                "ATtiny28V-1M",
                &[("12", "DATA[0]", "bidirectional"), ("25", "IR", "output")],
            ),
            (
                "ATtiny43U-M",
                &[("15", "~{OE}", "input"), ("16", "RDY/~{BSY}", "output")],
            ),
            (
                "ATtiny48-P",
                &[("16", "OC1B", "output"), ("27", "SDA", "bidirectional")],
            ),
            (
                "ATtiny87-S",
                &[("4", "ISRC", "output"), ("10", "XREF", "output")],
            ),
            (
                "ATtiny441-SS",
                &[("2", "ADC11", "input"), ("3", "ADC10", "input")],
            ),
            (
                "ATtiny828-M",
                &[("8", "OC1B", "output"), ("23", "DATA[6]", "bidirectional")],
            ),
            (
                "ATtiny1634-S",
                &[("1", "ADC5", "input"), ("20", "ADC6", "input")],
            ),
        ],
    )
}
