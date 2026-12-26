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
fn kicad_cypress_fx2lp_and_psoc_keep_supply_stacks_and_package_endpoints() -> Result<(), String> {
    super::check_libraries([(LIB, 12)], |component, name, style| {
        if name.starts_with("CY7C68") {
            check_fx2lp(component, name, style);
        } else if name.ends_with("445") || name.ends_with("475") || name.ends_with("485") {
            check_psoc(component, name, style);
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
