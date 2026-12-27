const LIBRARY: &str = "MCU_SiFive";

#[test]
fn kicad_sifive_checks_clock_direction_and_power_groups() -> Result<(), String> {
    super::check_libraries([(LIBRARY, 3)], |component, name, style| {
        let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
        let has = |pad: &str, label: &str, role: &str| {
            pins.iter()
                .any(|p| p.number == pad && p.name == label && p.electrical == role)
        };
        if name == "FU540-C000" {
            // FU540-C000 manual v1p5, GEMGXL TX clock select.
            assert!(has("C8", "GEMGXL_0_TX_CLK", "input"));
            assert!(has("E12", "GEMGXL_0_GTX_CLK", "output"));
            assert!(has("F12", "GEMGXL_0_RX_CLK", "input"));
            assert!(has("B16", "PRCI_RTCXALTCLKIN", "input"));
            assert!(has("A15", "HFXOSCIN", "input"));
            assert!(has("B15", "HFXOSCOUT", "output"));
            assert_eq!(
                pins.iter()
                    .filter(|p| p.name.starts_with("PWM_") && p.electrical == "output")
                    .count(),
                8
            );
            for (unit, count) in [(1, 70), (2, 137), (3, 27), (4, 51), (5, 32), (6, 167)] {
                assert_eq!(pins.iter().filter(|p| p.unit == unit).count(), count);
            }
            return;
        }
        let g002 = name == "FE310-G002";
        let desc = component.field("Description");
        assert!(desc.contains(if g002 { "AON 3.3 V" } else { "AON 1.8 V" }));
        assert!(desc.contains("19 GPIO"));
        assert_eq!(pins.len(), 49);
        assert_eq!(
            pins.iter().filter(|p| p.name.starts_with("GPIO_")).count(),
            19
        );
        assert!(has("8", "PLL_AVSS", "passive"));
        assert!(has("49", "GND", "power_in"));
        let route = |pad: &str, label: &str| {
            pins.iter()
                .any(|p| p.number == pad && p.functions.iter().any(|f| f.name == label))
        };
        for (pad, label) in [
            ("36", "I2C0_SDA"),
            ("37", "I2C0_SCL"),
            ("40", "UART1_TX"),
            ("45", "UART1_RX"),
        ] {
            assert_eq!(route(pad, label), g002, "{name} pad {pad}");
        }
        // Table 2.1 of the revised G000 and G002 datasheets agrees here.
        assert!(route("41", "PWM1_1") && route("42", "PWM1_0"));
        assert!(!route("41", "PWM1_0") && !route("42", "PWM1_1"));
    })
}

#[test]
fn kicad_sifive_reloads_bonded_gpio_choices() -> Result<(), String> {
    super::check_functions(
        LIBRARY,
        &[
            (
                "FE310-G000",
                &[
                    ("27", "SPI1_SS0", "output"),
                    ("29", "SPI1_MISO", "input"),
                    ("41", "PWM1_1", "output"),
                    ("42", "PWM1_0", "output"),
                ],
            ),
            (
                "FE310-G002",
                &[
                    ("36", "I2C0_SDA", "bidirectional"),
                    ("37", "I2C0_SCL", "bidirectional"),
                    ("40", "UART1_TX", "output"),
                    ("45", "UART1_RX", "input"),
                ],
            ),
        ],
    )
}

// HiFive Unleashed A00, sheets 3 and 4. Each group is one physical supply rail.
pub(super) const SUPPLIES: &[&[&str]] = &[
    // VDD
    &[
        "AA17", "B14", "B18", "B9", "E21", "E3", "G11", "G15", "G9", "H10", "H12", "H14", "H16",
        "H8", "J15", "J9", "K10", "K21", "K8", "L11", "L13", "M10", "M12", "M14", "M8", "N11",
        "N13", "N9", "P10", "P12", "P14", "P16", "P2", "P21", "P8", "R11", "R13", "R15", "R9",
        "T10", "T12", "T14", "T16", "T8", "U11", "U13", "U15", "U9", "V10", "V12", "V14", "V21",
        "V6", "V8",
    ],
    // VSS
    &[
        "A1", "A14", "A18", "A2", "A22", "A3", "A9", "AA2", "AB1", "AB10", "AB13", "AB17", "AB22",
        "AB4", "AB7", "D1", "D12", "E22", "E4", "F7", "G10", "G12", "G16", "G2", "G6", "G8", "H15",
        "H7", "H9", "J1", "J10", "J16", "J22", "J6", "J8", "K11", "K7", "K9", "L10", "L12", "L14",
        "L6", "L8", "M11", "M13", "M7", "N10", "N12", "N14", "N6", "N8", "P1", "P11", "P13", "P15",
        "P22", "P7", "P9", "R10", "R12", "R14", "R16", "R6", "R8", "T11", "T13", "T15", "T17",
        "T7", "T9", "U10", "U12", "U14", "U16", "U6", "U8", "V1", "V11", "V13", "V15", "V22", "V7",
        "V9",
    ],
    // IVDD
    &["K16", "L16", "M16", "N16"],
    // IVSS
    &["K15", "L15", "M15", "N15"],
    // DDR_VDDQ
    &["G7", "H6", "J7", "K6", "L7", "M6", "N7", "P6", "R7", "T6"],
    // DDR_VDDPLL
    &["L9", "M9"],
];
