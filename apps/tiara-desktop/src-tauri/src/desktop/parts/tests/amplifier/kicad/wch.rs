const LIBRARY: &str = "MCU_WCH_RiscV";

// Repeated supply pins on these packages share a single wire endpoint.
pub(super) fn supplies(name: &str) -> &'static [&'static [&'static str]] {
    match name {
        "CH32V003FxUx" => &[&["4", "21"]],
        "CH32V203CxTx" => &[&["23", "35", "47"]],
        "CH32V203GxUx" => &[&["16", "29"]],
        "CH32V30xCxTx" => &[&["23", "35", "47"], &["24", "36", "48"]],
        "CH32V30xRxTx" => &[&["18", "31", "47", "63"], &["19", "48"], &["32", "64"]],
        "CH32V30xVxTx" => &[
            &["10", "27", "49", "74", "99"],
            &["11", "28", "75"],
            &["50", "100"],
        ],
        "CH32V30xWxUx" => &[
            &["17", "31", "51", "67"],
            &["18", "49", "69"],
            &["32", "50", "68"],
        ],
        _ => &[],
    }
}

#[test]
fn kicad_wch_checks_package_limits_and_stacked_pads() -> Result<(), String> {
    super::check_libraries([(LIBRARY, 15)], |part, name, style| {
        let pins: Vec<_> = part.pins.iter().filter(|p| p.style == style).collect();
        let lacks = |prefix: &str| {
            pins.iter()
                .flat_map(|p| &p.functions)
                .all(|f| !f.name.starts_with(prefix))
        };
        let pad = |n: &str, label: &str| pins.iter().any(|p| p.number == n && p.name == label);
        assert!(
            part.field("Datasheet")
                .starts_with("https://www.wch-ic.com/downloads/")
        );
        assert!(lacks("TICH") && lacks("TIETR"));
        match name {
            "CH32V003AxMx" | "CH32V003JxMx" => assert!(lacks("MOSI") && lacks("NSS")),
            "CH32V005D6U6" => assert!(lacks("SPI") && pad("12", "PD7/PA4")),
            "CH32V203F6P6" | "CH32V203GxUx" => {
                let boot = pins.iter().find(|p| p.number == "1");
                assert!(boot.is_some_and(|p| p.name == "BOOT0"
                    && p.electrical == "input"
                    && p.functions.len() == 2
                    && p.functions[1].name == "PB8"
                    && p.functions[1].electrical == "output"));
            }
            "CH32V203CxTx" | "CH32V30xCxTx" => {
                let rail = if name == "CH32V203CxTx" {
                    "VDD_VIO"
                } else {
                    assert!(part.field("Description").contains("VIO on 24/48"));
                    "VDD"
                };
                assert!(pad("24", rail) && pad("36", "VDD") && pad("48", rail));
                assert!(lacks("CAN2") && lacks("USBHS") && lacks("ETH_"));
            }
            "CH32V30xFxPx" => {
                assert!(pad("2", "PA1/PA5") && pad("12", "PA8/PC9"));
                assert!(lacks("OPA") && lacks("SDIO") && lacks("ETH_") && lacks("DVP"));
            }
            "CH32V30xVxTx" => assert!(
                pins.iter()
                    .any(|p| p.number == "73" && p.hidden && p.electrical == "no_connect")
            ),
            "CH32V30xWxUx" => {
                let pa9 = pins.iter().find(|p| p.number == "44");
                assert!(pa9.is_some_and(|p| {
                    p.name == "PA9"
                        && p.functions.len() == 7
                        && !p
                            .functions
                            .iter()
                            .any(|f| f.name.starts_with("ETH_") || f.name == "SDIO_D1")
                }));
            }
            "CH32X035G8U6" => {
                assert!(pad("16", "PB1/PB5") && pad("26", "PC11/PC16") && pad("27", "PC10/PC17"));
            }
            "CH592F" => {
                let lcd: std::collections::BTreeSet<_> = pins
                    .iter()
                    .flat_map(|p| &p.functions)
                    .filter(|f| f.name.starts_with("SEG") || f.name.starts_with("COM"))
                    .map(|f| f.name.as_str())
                    .collect();
                assert_eq!(lcd.len(), 16 + 4);
                assert!(lacks("SEG16"));
            }
            _ => {}
        }
    })
}

#[test]
fn kicad_wch_routes_shared_pads_and_peripherals_on_reload() -> Result<(), String> {
    super::check_functions(
        LIBRARY,
        &[
            ("CH32V003AxMx", &[("8", "T1ETR_2", "input")]),
            (
                "CH32V003FxPx",
                &[("6", "T1CH2N_2", "output"), ("15", "SCK", "bidirectional")],
            ),
            ("CH32V003FxUx", &[("5", "T1CH1N", "output")]),
            (
                "CH32V003JxMx",
                &[("1", "OSCI", "input"), ("8", "UTX", "output")],
            ),
            ("CH32V005D6U6", &[("12", "OPA_N2", "input")]),
            ("CH32V203CxTx", &[("38", "SPI1_NSS", "bidirectional")]),
            (
                "CH32V203F6P6",
                &[("1", "PB8", "output"), ("17", "CAN1_RX", "input")],
            ),
            (
                "CH32V203GxUx",
                &[
                    ("19", "USART1_RX", "input"),
                    ("27", "I2C1_SCL", "bidirectional"),
                ],
            ),
            ("CH32V30xCxTx", &[("10", "USART2_CTS", "input")]),
            (
                "CH32V30xFxPx",
                &[
                    ("2", "DAC2_OUT", "output"),
                    ("13", "USART1_TX", "output"),
                    ("16", "USBHS_DM", "bidirectional"),
                ],
            ),
            (
                "CH32V30xRxTx",
                &[
                    ("5", "CAN1_RX_3", "input"),
                    ("22", "SPI1_MISO", "bidirectional"),
                    ("40", "SDIO_D1", "bidirectional"),
                ],
            ),
            (
                "CH32V30xVxTx",
                &[
                    ("59", "TIM4_CH1_1", "bidirectional"),
                    ("96", "TIM4_CH4", "bidirectional"),
                ],
            ),
            (
                "CH32V30xWxUx",
                &[("42", "ETH_TXN", "output"), ("44", "USART1_TX", "output")],
            ),
            (
                "CH32X035G8U6",
                &[
                    ("16", "RX4", "input"),
                    ("26", "UDM", "bidirectional"),
                    ("27", "BOOT", "input"),
                ],
            ),
            (
                "CH592F",
                &[
                    ("5", "VBAT", "power_in"),
                    ("8", "COM3", "output"),
                    ("14", "SEG0", "output"),
                    ("13", "SEG15", "output"),
                ],
            ),
        ],
    )
}
