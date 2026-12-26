use tiara_parts::Component;

const LIB: &str = "MCU_AnalogDevices";

pub(super) fn bonds(name: &str) -> Option<&'static [&'static [&'static str]]> {
    match name {
        "ADUC816BSZ" => Some(&[&["20", "34", "48"], &["21", "35", "47"]]),
        "MAX32660GTP" => Some(&[&["6", "21"]]),
        "MAX32670GTL" => Some(&[&["36", "41"]]),
        _ => None,
    }
}

#[test]
fn kicad_adi_mcu_keeps_stacked_pads_and_supply_modes() -> Result<(), String> {
    super::check_libraries([(LIB, 3)], check)
}

#[test]
fn kicad_adi_mcu_selects_bus_clock_and_boot_roles() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            (
                "ADUC816BSZ",
                &[
                    ("3", "IEXC1", "output"),
                    ("4", "AIN5", "input"),
                    ("12", "DAC", "output"),
                    ("18", "~{INT0}", "input"),
                    ("25", "~{RD}", "output"),
                    ("27", "MOSI", "bidirectional"),
                    ("28", "A16", "output"),
                    ("39", "A23", "output"),
                    ("40", "EMU_IO", "bidirectional"),
                    ("41", "~{SERIAL_DOWNLOAD}", "input"),
                    ("52", "AD7", "bidirectional"),
                ],
            ),
            (
                "MAX32660GTP",
                &[
                    ("1", "SWDCLK", "input"),
                    ("2", "SWDIO", "bidirectional"),
                    ("3", "I2S_LRCLK", "input"),
                    ("4", "I2S_BCLK", "input"),
                    ("10", "VCORE_EXT", "power_in"),
                    ("13", "I2S_SDO", "output"),
                    ("14", "I2S_SDI", "input"),
                    ("19", "TMR0", "bidirectional"),
                    ("20", "32KCAL", "output"),
                ],
            ),
            (
                "MAX32670GTL",
                &[
                    ("1", "SWDCLKB", "input"),
                    ("3", "SWDIOB", "bidirectional"),
                    ("5", "~{BOOT_SWDCLK}", "input"),
                    ("19", "UART1A_CTS", "input"),
                    ("20", "~{BOOT_UART0_RX}", "input"),
                    ("21", "I2S0_LRCLK", "bidirectional"),
                    ("22", "I2S0_BCLK", "bidirectional"),
                    ("24", "EXT_CLK1", "input"),
                    ("25", "32KCAL", "output"),
                    ("29", "SPI1_SS0", "bidirectional"),
                    ("40", "VCORE_EXT", "power_in"),
                ],
            ),
        ],
    )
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
        assert!(!p.hidden);
    };
    match name {
        "ADUC816BSZ" => {
            assert_eq!(pins.len(), 52);
            for (i, pad) in ["3", "4", "9", "10", "11", "12"].iter().enumerate() {
                verify(pad, &format!("P1.{}", i + 2), "input");
            }
            verify("7", "REFIN(-)", "input");
            verify("8", "REFIN(+)", "input");
            verify("14", "MISO", "bidirectional");
            verify("15", "RESET", "input");
            verify("40", "~{EA}", "input");
            verify("41", "~{PSEN}", "output");
        }
        "MAX32660GTP" | "MAX32670GTL" => {
            let (total, gpio, reset, core) = if name == "MAX32660GTP" {
                verify("7", "32KOUT", "output");
                verify("8", "32KIN", "input");
                (21, 14, "5", "10")
            } else {
                verify("32", "VREG1", "passive");
                verify("33", "HFXIN", "input");
                verify("34", "HFXOUT", "output");
                (41, 31, "35", "40")
            };
            assert_eq!(pins.len(), total);
            verify(reset, "~{RST}", "input");
            verify(core, "VCORE", "passive");
            let ports: Vec<_> = pins.iter().filter(|p| p.name.starts_with("P0.")).collect();
            assert_eq!(ports.len(), gpio);
            assert!(
                ports
                    .iter()
                    .all(|p| p.electrical == "bidirectional" && !p.functions.is_empty())
            );
        }
        _ => panic!("unchecked package {name}"),
    }
}
