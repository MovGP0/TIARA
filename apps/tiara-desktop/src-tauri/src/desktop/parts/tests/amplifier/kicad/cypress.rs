use tiara_parts::Component;

const LIB: &str = "MCU_Cypress";

pub(super) fn fx2lp_stacks(name: &str) -> &'static [&'static [&'static str]] {
    if name.ends_with("LTX") {
        &[
            &["3", "7"],
            &["6", "10"],
            &["11", "17", "27", "32", "43", "55"],
            &["12", "26", "28", "41", "53", "56"],
        ]
    } else {
        &[
            &["10", "14"],
            &["13", "17"],
            &["6", "18", "24", "34", "39", "50"],
            &["4", "7", "19", "33", "35", "48"],
        ]
    }
}

#[test]
fn kicad_cypress_devices_keep_supply_stacks_and_package_endpoints() -> Result<(), String> {
    super::check_libraries([(LIB, 36)], |component, name, style| {
        if name.starts_with("CY7C68") {
            check_fx2lp(component, name, style);
        } else if name.ends_with("445") || name.ends_with("475") || name.ends_with("485") {
            check_psoc(component, name, style);
        } else if name.starts_with("CYBL") {
            check_proc(component, name, style);
        } else {
            check_psoc_ble(component, name, style);
        }
    })
}

fn check_fx2lp(component: &Component, name: &str, style: u16) {
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    let qfn = name.ends_with("LTX");
    assert_eq!(pins.len(), if qfn { 57 } else { 56 });
    let verify = |pad: &str, label: &str, role: &str| {
        assert!(
            pins.iter()
                .any(|p| p.number == pad && p.name == label && p.electrical == role),
            "{name} pad {pad}"
        );
    };
    if qfn {
        verify("57", "EP(GND)", "power_in");
        verify("14", "RESERVED(GND)", "input");
        verify("15", "SCL", "bidirectional");
        verify("54", "CLKOUT", "tri_state");
        assert!(component.field("Footprint").contains("EP4.5x5.2mm"));
    } else {
        verify("1", "PD5", "bidirectional");
        verify("21", "RESERVED(GND)", "input");
        verify("22", "SCL", "bidirectional");
        verify("5", "CLKOUT", "tri_state");
    }
    assert_eq!(
        component.field("Description").contains("100 uA"),
        name.starts_with("CY7C68014A")
    );
}

fn check_psoc(component: &Component, name: &str, style: u16) {
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    assert_eq!(pins.len(), 64);
    for n in ["34", "35", "36"] {
        assert!(
            pins.iter()
                .any(|p| p.number == n && p.hidden && p.electrical == "no_connect")
        );
    }
    assert!(
        pins.iter()
            .any(|p| p.number == "48" && p.name == "VCCD" && p.electrical == "power_out")
    );
    assert!(
        pins.iter()
            .any(|p| p.number == "47" && p.name == "~{XRES}" && p.electrical == "input")
    );
    assert_eq!(pins.iter().filter(|p| p.name.starts_with('P')).count(), 51);
    let has = |pad: &str, label: &str| {
        pins.iter()
            .any(|p| p.number == pad && p.functions.iter().any(|f| f.name == label))
    };
    assert_eq!(has("13", "CAN0_RX"), name.ends_with("485"));
    assert_eq!(has("33", "CAN1_TX"), name.ends_with("485"));
    assert_eq!(has("29", "C_MOD"), !name.ends_with("475"));
    assert_eq!(has("2", "LCD_SEG"), !name.ends_with("475"));
    assert_eq!(has("53", "CTB1_OA0_OUT"), !name.ends_with("445"));
    assert!(has("20", "SWDIO") && has("21", "SWCLK"));
    let package = if name.contains("AXI") {
        "14x14mm_P0.8mm"
    } else {
        "10x10mm_P0.5mm"
    };
    assert!(component.field("Footprint").contains(package));
}

#[test]
fn kicad_cypress_fx2lp_switches_fifo_and_gpif_directions() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            (
                "CY7C68013A-56LTX",
                &[
                    ("1", "SLRD", "input"),
                    ("29", "FLAGA", "tri_state"),
                    ("37", "FIFOADR0", "input"),
                    ("38", "FIFOADR1", "input"),
                    ("40", "FLAGD", "tri_state"),
                    ("52", "FD15", "bidirectional"),
                ],
            ),
            (
                "CY7C68014A-56PVX",
                &[
                    ("1", "FD13", "bidirectional"),
                    ("9", "SLWR", "input"),
                    ("43", "WU2", "input"),
                    ("44", "FIFOADR0", "input"),
                    ("47", "~{SLCS}", "input"),
                ],
            ),
        ],
    )
}

#[test]
fn kicad_cypress_psoc_selects_regulator_and_peripheral_routes() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            (
                "CY8C4245AXI-M445",
                &[
                    ("1", "VREF", "passive"),
                    ("2", "SAR0", "input"),
                    ("20", "SWDIO", "bidirectional"),
                    ("21", "SWCLK", "input"),
                    ("48", "VCCD_EXT", "power_in"),
                ],
            ),
            (
                "CY8C4247AZI-M475",
                &[
                    ("12", "UART3_RX", "input"),
                    ("53", "CTB1_OA0_OUT", "output"),
                ],
            ),
            (
                "CY8C4247AXI-M485",
                &[
                    ("13", "CAN0_RX", "input"),
                    ("33", "CAN1_TX", "output"),
                    ("43", "WCO_IN", "input"),
                    ("44", "WCO_OUT", "output"),
                ],
            ),
        ],
    )
}

fn check_proc(component: &Component, name: &str, style: u16) {
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    let qfn = name.contains("-56");
    let verify = |pad: &str, label: &str, role: &str| {
        assert!(
            pins.iter()
                .any(|p| p.number == pad && p.name == label && p.electrical == role),
            "{name} pad {pad}"
        );
    };
    if qfn {
        assert_eq!(pins.len(), 57);
        verify("11", "GANT1", "power_in");
        verify("12", "ANT", "passive");
        verify("13", "GANT2", "power_in");
        verify("56", "VCCD", "power_out");
        verify("57", "EPAD(GND)", "power_in");
        assert!(component.field("Footprint").contains("EP5.6x5.6mm"));
    } else {
        // Cypress 001-90478, table 2. H and J are partial rows.
        let expected: std::collections::BTreeSet<_> = ('A'..='G')
            .flat_map(|row| (1..=8).map(move |col| format!("{row}{col}")))
            .chain((1..=7).map(|col| format!("H{col}")))
            .chain([1, 2, 3, 6, 7].map(|col| format!("J{col}")))
            .collect();
        assert_eq!(pins.len(), 68);
        assert_eq!(
            pins.iter()
                .map(|p| p.number.clone())
                .collect::<std::collections::BTreeSet<_>>(),
            expected
        );
        verify("B2", "VSSA", "power_in");
        verify("G7", "GANT", "power_in");
        verify("H7", "ANT", "passive");
        verify("J6", "VDDR", "power_in");
        verify("J7", "NC", "no_connect");
        assert!(component.field("Footprint").is_empty());
        assert!(component.field("ki_fp_filters").is_empty());
        assert_eq!(
            component.field("Description").contains("Thin"),
            name.ends_with("FLXIT")
        );
    }
    let has = |label: &str| {
        pins.iter()
            .any(|p| p.functions.iter().any(|f| f.name == label))
    };
    let limited = name.starts_with("CYBL10161") || name.starts_with("CYBL10x");
    assert_eq!(has("SCB0_UART_RX"), !limited);
    assert_eq!(has("TCPWM2_P"), !limited);
    assert!(has("SCB1_UART_RX") && has("TCPWM1_N"));
    assert_eq!(
        has("CMOD"),
        name.starts_with("CYBL104") || name.starts_with("CYBL105")
    );
    assert_eq!(
        has("LCD_COM"),
        name.starts_with("CYBL10463") || name.starts_with("CYBL10563")
    );
    assert_eq!(
        component
            .field("Description")
            .contains("engineering sample"),
        name.ends_with("FLXIT") || name.ends_with("XQ")
    );
}

#[test]
fn kicad_cypress_proc_routes_debug_adc_and_serial_by_package() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            (
                "CYBL10161-56LQXI",
                &[
                    ("2", "XTAL32O", "output"),
                    ("19", "SCB1_UART_RX", "input"),
                    ("26", "SWDIO", "bidirectional"),
                    ("27", "SWDCLK", "input"),
                    ("54", "SARMUX_7", "input"),
                ],
            ),
            (
                "CYBL10463-56LQXI",
                &[
                    ("5", "CMOD", "passive"),
                    ("6", "CTANK", "passive"),
                    ("24", "SCB0_I2C_SDA", "bidirectional"),
                    ("53", "LCD_SEG", "output"),
                ],
            ),
            (
                "CYBL10563-68FLXIT",
                &[
                    ("B7", "XTAL32I", "input"),
                    ("G1", "SWDIO", "bidirectional"),
                    ("F2", "SWDCLK", "input"),
                    ("C4", "SARMUX_0", "input"),
                    ("D8", "EXTPA_EN", "output"),
                ],
            ),
        ],
    )
}

fn check_psoc_ble(component: &Component, name: &str, style: u16) {
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    assert_eq!(pins.len(), 57);
    for (number, label, role) in [
        ("4", "~{XRES}", "input"),
        ("12", "ANT", "passive"),
        ("45", "VREF", "passive"),
        ("56", "VCCD", "power_out"),
        ("57", "EPAD(GND)", "power_in"),
    ] {
        assert!(
            pins.iter()
                .any(|p| p.number == number && p.name == label && p.electrical == role),
            "{name} pad {number}"
        );
    }
    let has = |label: &str| {
        pins.iter()
            .any(|p| p.functions.iter().any(|f| f.name == label))
    };
    assert_eq!(has("CTBm1_OA1_OUT"), name.starts_with("CY8C42"));
    assert_eq!(
        has("LCD_COM"),
        name.ends_with("463") || name.ends_with("483") || name.ends_with("493")
    );
    assert_eq!(
        has("CMOD"),
        name.ends_with("453") || name.ends_with("483") || name.ends_with("493")
    );
    assert!(has("COMP1_OUT") && has("SWDIO") && has("SCB0_I2C_SDA"));
    let description = component.field("Description");
    assert_eq!(description.contains("4 UDB"), name.starts_with("CY8C42"));
    assert_eq!(description.contains("gestures"), name.ends_with("493"));
    assert_eq!(description.contains("105 C"), name.contains("LQQ"));
    assert_eq!(description.contains("806 ksps"), name.starts_with("CY8C41"));
}

#[test]
fn kicad_cypress_psoc_ble_routes_comparators_reference_and_analog_functions() -> Result<(), String>
{
    super::check_functions(
        LIB,
        &[
            (
                "CY8C4127LQI-BL453",
                &[
                    ("5", "CMOD", "passive"),
                    ("19", "COMP0_INP", "input"),
                    ("22", "COMP1_OUT", "output"),
                    ("45", "VREF_EXT", "input"),
                    ("54", "SARMUX_7", "input"),
                ],
            ),
            (
                "CY8C4247LQQ-BL483",
                &[
                    ("26", "SWDIO", "bidirectional"),
                    ("30", "CTBm1_OA0_OUT", "output"),
                    ("38", "CTBm0_OA0_INN", "input"),
                    ("53", "LCD_SEG", "output"),
                ],
            ),
        ],
    )
}
