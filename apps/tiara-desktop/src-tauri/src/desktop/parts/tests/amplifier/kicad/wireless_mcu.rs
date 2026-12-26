use tiara_parts::Component;

const DIALOG: &str = "MCU_Dialog";
const SIMPLELINK: &str = "MCU_Texas_SimpleLink";

#[test]
fn kicad_wireless_mcu_keeps_radio_grounds_and_supply_roles() -> Result<(), String> {
    super::check_libraries([(DIALOG, 2), (SIMPLELINK, 1)], check)
}

#[test]
fn kicad_wireless_mcu_routes_peripherals_to_package_pads() -> Result<(), String> {
    super::check_functions(
        DIALOG,
        &[
            (
                "DA14691",
                &[
                    ("A3", "M33_SWDIO", "bidirectional"),
                    ("B4", "CMAC_SWCLK", "input"),
                    ("H9", "XTAL32K_M", "output"),
                    ("H10", "XTAL32K_P", "input"),
                    ("D6", "GPADC_2", "input"),
                    ("K7", "USB_M", "bidirectional"),
                ],
            ),
            (
                "DA14695",
                &[
                    ("D1", "QSPIR_CLK", "output"),
                    ("E1", "~{QSPIR_CS}", "output"),
                    ("B9", "NTC_INPUT", "input"),
                    ("J9", "LCD_TE", "input"),
                    ("E6", "LCD_BLUE1", "output"),
                    ("K6", "USB_P", "bidirectional"),
                ],
            ),
        ],
    )?;
    super::check_functions(
        SIMPLELINK,
        &[(
            "CC1312R1F3RGZ",
            &[
                ("26", "JTAG_TDO", "output"),
                ("27", "JTAG_TDI", "input"),
                ("6", "UART1_RX", "input"),
                ("36", "ADC_AUXIO7", "input"),
                ("43", "ADC_AUXIO0", "input"),
            ],
        )],
    )
}

fn check(component: &Component, name: &str, style: u16) {
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    let pin = |n: &str| {
        pins.iter()
            .find(|p| p.number == n)
            .unwrap_or_else(|| panic!("{name} pad {n}"))
    };
    let verify = |n: &str, label: &str, role: &str| {
        let p = pin(n);
        assert_eq!(p.name, label, "{name} pad {n}");
        assert_eq!(p.electrical, role, "{name} pad {n}");
        assert!(!p.hidden, "{name} pad {n}");
    };
    match name {
        "DA14691" | "DA14695" => {
            assert_eq!(pins.len(), 86);
            verify("K2", "VBAT2", "power_in");
            verify("K5", "VBAT1", "power_in");
            verify("A5", "VSUP_RF", "power_in");
            verify("E10", "XTAL32M_GND", "power_in");
            verify("B8", "~{RESET}", "input");
            verify("B1", "~{QSPIF_CS}", "output");
            for n in ["J4", "K4"] {
                assert_eq!(pin(n).electrical, "no_connect");
                assert!(pin(n).hidden);
            }
            for prefix in ["LCD", "PLCD", "NTC", "QSPIR"] {
                assert_eq!(
                    pins.iter()
                        .flat_map(|p| &p.functions)
                        .any(|f| f.name.trim_start_matches("~{").starts_with(prefix)),
                    name == "DA14695",
                    "{name} {prefix}"
                );
            }
        }
        "CC1312R1F3RGZ" => {
            assert_eq!(pins.len(), 49);
            verify("1", "RF_P", "bidirectional");
            verify("2", "RF_N", "bidirectional");
            verify("23", "DCOUPL", "passive");
            verify("33", "DCDC_SW", "power_out");
            verify("35", "~{RESET}", "input");
            verify("49", "GND", "power_in");
            for p in pins.iter().filter(|p| p.name.starts_with("DIO_")) {
                let adc: Vec<_> = p
                    .functions
                    .iter()
                    .filter(|f| f.name.starts_with("ADC_"))
                    .collect();
                let pad = p.number.parse::<u8>().unwrap_or_default();
                if (36..=43).contains(&pad) {
                    assert_eq!(adc.len(), 1);
                    assert_eq!(adc[0].name, format!("ADC_AUXIO{}", 43 - pad));
                } else {
                    assert!(adc.is_empty());
                }
            }
        }
        _ => panic!("unchecked package {name}"),
    }
}
