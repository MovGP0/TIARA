use tiara_parts::{Component, Terminal};

fn terminal<'a>(pins: &[&'a Terminal], name: &str, pad: &str) -> &'a Terminal {
    pins.iter()
        .copied()
        .find(|p| p.number == pad)
        .unwrap_or_else(|| panic!("{name} missing pad {pad}"))
}

fn supports(pins: &[&Terminal], port: &str, function: &str, role: &str) -> bool {
    pins.iter().any(|p| {
        p.name.split('/').any(|s| s == port)
            && p.functions
                .iter()
                .any(|f| f.name == function && f.electrical == role)
    })
}

pub(super) fn check(component: &Component, name: &str, style: u16, model: &str, case: &str) {
    let pins: Vec<_> = component
        .pins
        .iter()
        .filter(|pin| pin.style == style)
        .collect();
    let pin = |pad: &str| terminal(&pins, name, pad);
    let has = |port: &str, function: &str, role: &str| supports(&pins, port, function, role);
    let (contacts, functions) = match model {
        "4" | "5" | "9" | "10" => {
            let adc = matches!(model, "5" | "10");
            for i in 0..4 {
                assert_eq!(
                    has(&format!("PB{i}"), &format!("ADC{i}"), "input"),
                    adc,
                    "{name}"
                );
            }
            assert!(has("PB1", "ICP0", "input"));
            assert!(has("PB0", "TPIDATA", "bidirectional"));
            if case == "MA" {
                for n in ["2", "3", "9"] {
                    assert!(pin(n).hidden && pin(n).electrical == "no_connect");
                }
            }
            (if case == "MA" { 9 } else { 6 }, if adc { 21 } else { 17 })
        }
        "102" | "104" => {
            if case == "M" {
                assert_eq!(pin("9").electrical, "no_connect");
            }
            assert!(has("PB1", "XCK0", "bidirectional"));
            assert!(has("PB3", "T0", "input"));
            assert_eq!(has("PA5", "OC0B", "output"), model == "104");
            if model == "104" {
                (14, 44)
            } else {
                (if case == "M" { 9 } else { 8 }, 32)
            }
        }
        "20" => {
            assert!(has("PA6", "~{SS}", "input"));
            assert!(has("PB2", "CKOUT", "output"));
            assert_eq!(has("PA3", "ADC3", "input"), case != "U");
            match case {
                "U" => {
                    assert_eq!(pin("B6").name, "VDD");
                    assert!(!has("PA0", "ADC0", "input"));
                    (12, 38)
                }
                "CC" => (15, 42),
                "MM" => {
                    assert_eq!(pin("17").name, "PA5");
                    (21, 42)
                }
                _ => (14, 42),
            }
        }
        "40" => {
            assert!(has("PC0", "~{SS}", "input"));
            assert!(has("PC1", "ICP1", "input"));
            assert!(has("PC2", "CLKO", "output"));
            (if case == "MM" { 21 } else { 20 }, 50)
        }
        "2313" | "4313" => {
            let enhanced = name.starts_with("ATtiny2313A-") || model == "4313";
            assert_eq!(has("PA0", "PCINT8", "input"), enhanced);
            assert_eq!(has("PD6", "PCINT17", "input"), enhanced);
            assert_eq!(has("PD1", "MSPIM_MOSI", "output"), enhanced);
            assert!(has("PB5", "MOSI", "input"));
            assert!(has("PD6", "ICP1", "input"));
            (
                if matches!(case, "M" | "MM") { 21 } else { 20 },
                if enhanced { 72 } else { 59 },
            )
        }
        "261" | "461" | "861" => {
            // The port override tables in 2588F and 8197C resolve figure 1-1.
            for (p, s) in [("PA7", "AIN0"), ("PA6", "AIN1"), ("PA5", "AIN2")] {
                assert!(has(p, s, "input"));
            }
            for p in ["PA0", "PB0"] {
                assert!(has(p, "SDA", "bidirectional"));
            }
            assert!(!has("PA0", "MOSI", "input"));
            assert!(has("PB0", "MOSI", "input"));
            let qfn = case == "M";
            assert_eq!(pin(if qfn { "21" } else { "16" }).name, "AGND");
            (if qfn { 33 } else { 20 }, 84)
        }
        _ => panic!("Unknown ATtiny {name}"),
    };
    assert_eq!(pins.len(), contacts, "{name}");
    assert_eq!(
        pins.iter()
            .map(|p| p.functions.len().saturating_sub(1))
            .sum::<usize>(),
        functions,
        "{name}"
    );
}

#[test]
fn tpi_usart_and_parallel_programming_modes_survive_reload() -> Result<(), String> {
    super::super::check_functions(
        super::LIB,
        &[
            (
                "ATtiny10-MA",
                &[
                    ("1", "ADC1", "input"),
                    ("5", "ADC0", "input"),
                    ("6", "ADC3", "input"),
                    ("8", "ADC2", "input"),
                ],
            ),
            (
                "ATtiny4-TS",
                &[
                    ("1", "TPIDATA", "bidirectional"),
                    ("3", "TPICLK", "input"),
                    ("6", "~{RESET}", "input"),
                ],
            ),
            (
                "ATtiny104-SS",
                &[
                    ("5", "OC0A", "output"),
                    ("6", "ICP0", "input"),
                    ("7", "OC0B", "output"),
                    ("13", "T0", "input"),
                ],
            ),
            (
                "ATtiny102-M",
                &[
                    ("5", "MSPIM_SCK", "output"),
                    ("6", "MSPIM_MOSI", "output"),
                    ("7", "MSPIM_MISO", "input"),
                ],
            ),
            (
                "ATtiny20-U",
                &[
                    ("B2", "~{SS}", "input"),
                    ("C3", "SCL", "bidirectional"),
                    ("D6", "TPICLK", "input"),
                ],
            ),
            (
                "ATtiny40-MM",
                &[
                    ("15", "~{SS}", "input"),
                    ("14", "ICP1", "input"),
                    ("13", "CLKO", "output"),
                ],
            ),
            (
                "ATtiny2313V-10P",
                &[
                    ("3", "RDY/~{BSY}", "output"),
                    ("7", "~{WR}", "input"),
                    ("12", "DATA[0]", "bidirectional"),
                ],
            ),
            (
                "ATtiny4313-MM",
                &[
                    ("1", "MSPIM_MOSI", "output"),
                    ("4", "MSPIM_SCK", "output"),
                    ("20", "MSPIM_MISO", "input"),
                ],
            ),
            (
                "ATtiny861A-M",
                &[
                    ("30", "~{OC1A}", "output"),
                    ("32", "~{OC1B}", "output"),
                    ("7", "~{OC1D}", "output"),
                    ("13", "AIN0", "input"),
                ],
            ),
        ],
    )
}
