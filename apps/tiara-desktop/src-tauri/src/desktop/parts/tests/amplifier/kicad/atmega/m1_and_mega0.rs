use tiara_parts::Component;

pub(super) fn supports(model: &str) -> bool {
    matches!(
        model,
        "16M1" | "32M1" | "64M1" | "406" | "3208" | "4808" | "3209" | "4809"
    )
}

pub(super) fn bonds(model: &str, package: &str) -> Option<&'static [&'static [&'static str]]> {
    Some(match (model, package) {
        ("16M1" | "32M1" | "64M1", "M") => &[&["5", "33"]],
        ("406", "AA") => &[&["8", "16", "29", "37"]],
        ("3208" | "4808", "A") => &[&["19", "29"]],
        ("3208" | "4808", "M") => &[&["19", "29", "33"]],
        ("3208" | "4808", "X") => &[&["15", "21"]],
        ("3209" | "4809", "A") => &[&["14", "42"], &["15", "29", "43"]],
        ("3209" | "4809", "M") => &[&["14", "42"], &["15", "29", "43", "49"]],
        _ => return None,
    })
}

pub(super) fn check(component: &Component, name: &str, model: &str, style: u16) {
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    let pin = |number: &str| {
        pins.iter()
            .find(|p| p.number == number)
            .unwrap_or_else(|| panic!("{name} missing pad {number}"))
    };
    let exposed = name.ends_with('M');
    let (contacts, functions) = match model {
        "406" => {
            // SMBus clock stretching requires both bus pins to be bidirectional.
            for (pad, role) in [("23", "SCL"), ("24", "SDA")] {
                assert_eq!(pin(pad).name, role);
                assert_eq!(pin(pad).electrical, "bidirectional");
            }
            assert_eq!(pin("6").electrical, "power_out");
            assert_eq!(pin("30").electrical, "open_collector");
            assert_eq!(pin("1").name, "SGND");
            (48, 32)
        }
        "16M1" | "32M1" | "64M1" => {
            assert_eq!(pin("20").name, "AGND");
            assert_eq!(pin("21").name, "AREF/ISRC");
            assert_eq!(
                pins.iter()
                    .flat_map(|p| &p.functions)
                    .filter(|f| f.name.starts_with("PSCOUT") && f.electrical == "output")
                    .count(),
                6
            );
            (32, 95)
        }
        "3208" | "4808" | "3209" | "4809" => {
            let large = model.ends_with('9');
            let (npads, nfunctions, updi, analog) = if large {
                for pad in ["14", "42"] {
                    assert_eq!(pin(pad).name, "VDD");
                }
                if exposed {
                    assert_eq!(
                        component.field("Footprint"),
                        "Package_DFN_QFN:VQFN-48-1EP_6x6mm_P0.4mm_EP4.1x4.1mm"
                    );
                    assert!(component.field("Description").contains("VQFN-48"));
                    assert!(component.field("ki_fp_filters").starts_with("VQFN"));
                }
                (48, 150, "41", "28")
            } else if name.ends_with('X') {
                (28, 94, "19", "14")
            } else {
                (32, 113, "27", "18")
            };
            assert_eq!(pin(analog).name, "AVDD");
            assert_eq!(pin(updi).name, "UPDI");
            let routes = pins.iter().flat_map(|p| &p.functions);
            assert_eq!(
                routes.filter(|f| f.name == "TCB3_WO").count(),
                if large { 2 } else { 0 }
            );
            (npads, nfunctions)
        }
        _ => unreachable!(),
    };
    assert_eq!(pins.len(), contacts + usize::from(exposed), "{name}");
    if exposed {
        assert_eq!(pin(if contacts == 48 { "49" } else { "33" }).name, "GND");
    }
    assert!(pins.iter().all(|p| p.shape == "line"));
    assert_eq!(
        pins.iter()
            .map(|p| p.functions.len().saturating_sub(1))
            .sum::<usize>(),
        functions,
        "{name}"
    );
}

#[test]
fn can_battery_and_mega0_routes_survive_reload() -> Result<(), String> {
    super::super::check_functions(
        super::LIB,
        &[
            (
                "ATmega16M1-M",
                &[
                    ("6", "TXCAN", "output"),
                    ("7", "RXCAN", "input"),
                    ("21", "ISRC", "output"),
                    ("29", "PSCOUT0A", "output"),
                ],
            ),
            (
                "ATmega64M1-A",
                &[
                    ("1", "MISO_A", "bidirectional"),
                    ("17", "AMP1-", "input"),
                    ("31", "OCD", "bidirectional"),
                ],
            ),
            (
                "ATmega406-1AA",
                &[
                    ("9", "ADC4", "input"),
                    ("17", "TDO", "output"),
                    ("25", "OC0A", "output"),
                    ("27", "T0", "input"),
                ],
            ),
            (
                "ATmega3208-X",
                &[
                    ("4", "TWI0_SDA_DUAL", "bidirectional"),
                    ("13", "VREFA", "input"),
                    ("18", "~{RESET}", "input"),
                ],
            ),
            (
                "ATmega4808-M",
                &[
                    ("9", "TWI0_SCL", "bidirectional"),
                    ("22", "AIN12", "input"),
                    ("30", "EXTCLK", "input"),
                ],
            ),
            (
                "ATmega3209-M",
                &[
                    ("9", "TCB3_WO", "output"),
                    ("11", "USART1_RXD", "input"),
                    ("33", "SPI0_~{SS}", "input"),
                ],
            ),
            (
                "ATmega4809-A",
                &[
                    ("4", "USART3_TXD", "output"),
                    ("27", "EVOUTD", "output"),
                    ("40", "LUT3_OUT", "output"),
                ],
            ),
        ],
    )
}
