mod edip;
mod panels;
mod tft;

const LIB: &str = "Display_Graphic";
const LARGE: &str = "EA_DOGL128X-6";
const MEDIUM: &str = "EA_DOGM128X-6";
const CHARACTER: &str = "EA_DOGS104B-A";
const XL: &str = "EA_DOGXL160-7";

// Display Visions pin tables on page 8 (DOGXL160 on page 2).
#[test]
fn kicad_graphic_display_contact_gaps_and_backlights() -> Result<(), String> {
    super::check_libraries([(LIB, 40)], |part, name, style| {
        if name.starts_with("EA_eDIPTFT") {
            tft::check(part, name, style);
            return;
        }
        if name.starts_with("EA_eDIP") {
            edip::check(part, name, style);
            return;
        }
        let pins: Vec<_> = part.pins.iter().filter(|p| p.style == style).collect();
        let (fp, edge, first_right) = match name {
            LARGE => ("EA_DOGL128-6", 3, 18),
            MEDIUM => ("EA_DOGM128-6", 3, 18),
            CHARACTER => ("EA_DOGS104X-A", 2, 9),
            XL => ("EA_DOGXL160-7", 3, 14),
            _ => return panels::check(part, name, style),
        };
        assert_eq!(part.field("Footprint"), format!("Display:{fp}"));
        let last = 2 * (edge + first_right - 1);
        let pin = |n: u8| {
            let number = n.to_string();
            pins.iter()
                .copied()
                .find(|p| p.number == number)
                .unwrap_or_else(|| panic!("{name} lost pad {n}"))
        };
        assert_eq!(pins.len(), usize::from(edge + last - first_right + 1));
        for n in (1..=edge).chain(first_right..=last) {
            let p = pin(n);
            assert_eq!(p.hidden, n == 33);
            if n <= last / 2 {
                assert_eq!(p.electrical, "passive");
                assert!(
                    p.functions
                        .iter()
                        .any(|f| f.name == "NC" && f.electrical == "no_connect")
                );
            }
        }
        let check = |n, label: &str, role: &str| {
            let p = pin(n);
            assert_eq!(p.name, label, "{name} pad {n}");
            assert_eq!(p.electrical, role, "{name} pad {n}");
        };
        if name == CHARACTER {
            for (n, label) in [(1, "A1"), (2, "C1"), (9, "C2"), (10, "A2")] {
                check(n, label, "passive");
            }
            check(12, "IM1", "input");
            check(15, "SOD", "output");
            check(16, "SID", "input");
            check(19, "SA0", "input");
            assert_eq!(pin(17).shape, "clock");
            assert!(part.field("Description").contains("character"));
            return;
        }
        for i in 0..3 {
            check(i + 1, &format!("A{}+", i + 1), "passive");
            check(first_right + i, &format!("C{}-", i + 1), "passive");
            assert_eq!(
                pin(i + 1).functions.iter().any(|f| f.name == "ARGB"),
                name != MEDIUM || i == 0
            );
        }
        if name == XL {
            check(22, "VDD", "power_in");
            check(23, "VDD2/3", "power_in");
            check(24, "VSS2", "power_in");
            check(25, "VSS", "power_in");
            check(26, "BM0", "input");
            check(28, "~{CS0}/A2", "input");
            check(30, "D6", "input");
            check(31, "D3/SDA", "bidirectional");
            assert_eq!(pin(32).shape, "clock");
        } else {
            check(26, "VSS", "power_in");
            check(33, "VSS", "passive");
            check(32, "VOUT", "passive");
            check(36, "SI", "input");
            check(39, "~{RST}", "input");
            check(40, "~{CS1B}", "input");
            assert_eq!(pin(37).shape, "clock");
        }
    })
}

#[test]
fn kicad_graphic_display_spi_i2c_and_contrast_supply_reloads() -> Result<(), String> {
    for name in [LARGE, MEDIUM] {
        super::check_functions(
            LIB,
            &[
                (
                    name,
                    &[
                        ("32", "VOUT_BOOST", "power_out"),
                        ("36", "MOSI", "input"),
                        ("37", "SCK", "input"),
                    ],
                ),
                (name, &[("32", "VOUT_EXT", "power_in")]),
            ],
        )?;
    }
    super::check_functions(
        LIB,
        &[
            (
                CHARACTER,
                &[("15", "MISO", "output"), ("16", "MOSI", "input")],
            ),
            (
                CHARACTER,
                &[
                    ("15", "SDAout", "open_collector"),
                    ("16", "SDAin", "input"),
                    ("17", "SCL", "input"),
                ],
            ),
            (
                XL,
                &[
                    ("28", "~{CS0}", "input"),
                    ("31", "SI", "input"),
                    ("32", "SCK", "input"),
                ],
            ),
            (
                XL,
                &[
                    ("28", "A2", "input"),
                    ("31", "SDA", "bidirectional"),
                    ("32", "SCL", "input"),
                ],
            ),
        ],
    )
}

// The RGB anode contacts differ even though the two ST7565 displays
// use the same numbering and the same monochrome LED terminals.
#[test]
fn kicad_graphic_display_led_options_and_bare_glass_reload() -> Result<(), String> {
    const BARE_128: &[(&str, &str, &str)] = &[
        ("1", "NC", "no_connect"),
        ("2", "NC", "no_connect"),
        ("3", "NC", "no_connect"),
        ("18", "NC", "no_connect"),
        ("19", "NC", "no_connect"),
        ("20", "NC", "no_connect"),
    ];
    super::check_functions(
        LIB,
        &[
            (LARGE, BARE_128),
            (MEDIUM, BARE_128),
            (
                LARGE,
                &[
                    ("1", "ARGB", "passive"),
                    ("2", "ARGB", "passive"),
                    ("3", "ARGB", "passive"),
                    ("18", "CR", "passive"),
                    ("19", "CG", "passive"),
                    ("20", "CB", "passive"),
                ],
            ),
            (
                MEDIUM,
                &[
                    ("1", "ARGB", "passive"),
                    ("2", "NC", "no_connect"),
                    ("3", "NC", "no_connect"),
                    ("18", "CR", "passive"),
                    ("19", "CG", "passive"),
                    ("20", "CB", "passive"),
                ],
            ),
            (
                CHARACTER,
                &[
                    ("1", "AGR", "passive"),
                    ("2", "CR", "passive"),
                    ("9", "CG", "passive"),
                    ("10", "NC", "no_connect"),
                ],
            ),
            (
                CHARACTER,
                &[
                    ("1", "AERW", "passive"),
                    ("2", "CR", "passive"),
                    ("9", "CE", "passive"),
                    ("10", "CW", "passive"),
                ],
            ),
            (
                CHARACTER,
                &[
                    ("1", "NC", "no_connect"),
                    ("2", "NC", "no_connect"),
                    ("9", "NC", "no_connect"),
                    ("10", "NC", "no_connect"),
                ],
            ),
            (
                XL,
                &[
                    ("1", "ARGB", "passive"),
                    ("2", "ARGB", "passive"),
                    ("3", "ARGB", "passive"),
                    ("14", "CR", "passive"),
                    ("15", "CG", "passive"),
                    ("16", "CB", "passive"),
                ],
            ),
            (
                XL,
                &[
                    ("1", "NC", "no_connect"),
                    ("2", "NC", "no_connect"),
                    ("3", "NC", "no_connect"),
                    ("14", "NC", "no_connect"),
                    ("15", "NC", "no_connect"),
                    ("16", "NC", "no_connect"),
                ],
            ),
        ],
    )
}
