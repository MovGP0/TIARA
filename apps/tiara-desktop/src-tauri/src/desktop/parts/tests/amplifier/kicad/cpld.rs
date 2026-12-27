const ATF: &str = "CPLD_Microchip";
const GREENPAK: &str = "CPLD_Renesas";

pub(super) fn bonds(name: &str) -> Option<&'static [&'static [&'static str]]> {
    Some(match name {
        "ATF1508ASx-xxJx84" => &[
            &["3", "43"],
            &["13", "26", "38", "53", "66", "78"],
            &["7", "19", "32", "42", "47", "59", "72", "82"],
        ],
        "SLG46582" => &[&["11", "13"], &["14", "16"]],
        "SLG46583" => &[&["11", "13", "14", "16"], &["12", "15"]],
        _ if name.starts_with("ATF15") && name.ends_with("-xAx44") => {
            &[&["4", "16", "24", "36"], &["9", "17", "29", "41"]]
        }
        _ => return None,
    })
}

#[test]
fn kicad_cpld_preserves_package_pads_and_supply_groups() -> Result<(), String> {
    super::check_libraries([(ATF, 8), (GREENPAK, 5)], |part, name, style| {
        let pins: Vec<_> = part.pins.iter().filter(|p| p.style == style).collect();
        let pad = |n: &str, label: &str, role: &str| {
            pins.iter()
                .any(|p| p.number == n && p.name == label && p.electrical == role)
        };
        let count = match name {
            "ATF1508ASx-xxJx84" => {
                assert!(pad("3", "VCCINT", "power_in") && pad("13", "VCCIO", "power_in"));
                assert!(
                    pad("12", "I/O/PD1", "bidirectional") && pad("45", "I/O/PD2", "bidirectional")
                );
                84
            }
            "SLG46580" | "SLG46582" | "SLG46583" => {
                // SLG46580/82/83 sec. 2 requires external connections on the shared LDO pads.
                let regulators = match name {
                    "SLG46580" => 4,
                    "SLG46582" => 2,
                    _ => 1,
                };
                assert_eq!(
                    pins.iter().filter(|p| p.electrical == "power_out").count(),
                    regulators
                );
                assert!(pad("6", "IO5", "input") && pad("17", "AGND", "power_in"));
                20
            }
            "SLG46826G" => {
                assert!(pad("9", "IO7", "output") && pad("11", "IO6", "output"));
                assert!(pad("13", "SCL", "input") && pad("12", "SDA", "bidirectional"));
                20
            }
            "SLG47011V" => {
                assert!(pad("1", "V_{DD}", "power_in") && pad("2", "GND", "power_in"));
                assert!(pad("3", "GPI", "input"));
                16
            }
            _ => {
                assert!(pad("38", "I/OE1", "input"));
                // Both densities expose 32 I/O in TQFP-44.
                assert_eq!(
                    pins.iter()
                        .filter(|p| p.electrical == "bidirectional")
                        .count(),
                    32
                );
                let density = if name.starts_with("ATF1504") {
                    "64 Macrocell"
                } else {
                    "32 Macrocell"
                };
                assert!(part.field("Description").contains(density), "{name}");
                44
            }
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
fn kicad_cpld_keeps_jtag_clock_and_power_down_choices_on_reload() -> Result<(), String> {
    super::check_functions(
        ATF,
        &[
            (
                "ATF1504ASVL-xAx44",
                &[
                    ("1", "TDI", "input"),
                    ("5", "PD1", "input"),
                    ("7", "TMS", "input"),
                    ("19", "PD2", "input"),
                    ("26", "TCK", "input"),
                    ("32", "TDO", "output"),
                    ("35", "GCLK3", "input"),
                    ("38", "OE1", "input"),
                    ("40", "GCLK2", "input"),
                ],
            ),
            (
                "ATF1508ASx-xxJx84",
                &[
                    ("1", "GCLR", "input"),
                    ("2", "OE2", "input"),
                    ("14", "I/O", "bidirectional"),
                    ("71", "TDO", "output"),
                    ("83", "GCLK1", "input"),
                ],
            ),
        ],
    )
}

#[test]
fn kicad_cpld_greenpak_analog_and_serial_functions_follow_the_selected_role() -> Result<(), String>
{
    super::check_functions(
        GREENPAK,
        &[
            (
                "SLG46583",
                &[("6", "RESET", "input"), ("10", "EXT_VREF", "input")],
            ),
            (
                "SLG46826G",
                &[
                    ("5", "EXT_OSC1", "input"),
                    ("6", "I2C_EXP3", "output"),
                    ("8", "EXT_OSC2", "input"),
                    ("11", "I2C_EXP2", "output"),
                    ("14", "SLA_3", "input"),
                    ("15", "SLA_2", "input"),
                    ("16", "SLA_1", "input"),
                    ("17", "SLA_0", "input"),
                    ("19", "EXT_OSC0", "input"),
                ],
            ),
            (
                "SLG47011V",
                &[
                    ("6", "SPI_MISO", "output"),
                    ("8", "PGA_In1+", "input"),
                    ("12", "SLA_3", "input"),
                    ("15", "DAC_VREF_BUF_OUT", "output"),
                ],
            ),
            ("SLG47011V", &[("15", "ADC_VREF_IN", "input")]),
            ("SLG47011V", &[("15", "DAC_VREF_IN", "input")]),
        ],
    )
}
