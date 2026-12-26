use tiara_parts::Component;

const LIB: &str = "MCU_ST_STM32F2";

// The 25 center balls of UFBGA176+25 are VSS, in addition to the 11 outer grounds.
pub(super) fn ground_bonds(name: &str) -> &'static [&'static [&'static str]] {
    if name.ends_with("Hx") {
        return &[&[
            "D5", "D7", "D8", "D9", "F2", "F6", "F7", "F8", "F9", "F10", "F12", "G2", "G6", "G7",
            "G8", "G9", "G10", "G12", "H6", "H7", "H8", "H9", "H10", "H12", "J6", "J7", "J8", "J9",
            "J10", "K6", "K7", "K8", "K9", "K10", "M8", "M9",
        ]];
    }
    if name.ends_with("Yx") || name.ends_with("Ex") {
        return &[&["B1", "D8", "F1", "H9"]];
    }
    match name.as_bytes().get(9) {
        Some(b'R') => &[&["18", "63"]],
        Some(b'V') => &[&["10", "27", "74"]],
        Some(b'Z') => &[&["16", "38", "51", "61", "83", "94", "107", "120", "130"]],
        Some(b'I') => &[&[
            "14", "22", "48", "61", "71", "90", "102", "113", "126", "135", "148", "158",
        ]],
        _ => &[],
    }
}

#[test]
fn kicad_stm32f2_keeps_ground_arrays_and_regulator_modes_in_both_styles() -> Result<(), String> {
    super::check_libraries([(LIB, 62)], check_part)
}

fn check_part(component: &Component, name: &str, style: u16) {
    let csp = name.ends_with("Yx") || name.ends_with("Ex");
    let bga = name.ends_with("Hx");
    let (pads, ports) = match name.as_bytes().get(9) {
        Some(b'R') => (if csp { 66 } else { 64 }, 51),
        Some(b'V') => (100, 82),
        Some(b'Z') => (144, 114),
        Some(b'I') => (if bga { 201 } else { 176 }, 140),
        _ => (0, 0),
    };
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    assert_eq!(pins.len(), pads, "{name}");
    let count = |label: &str| {
        pins.iter()
            .flat_map(|p| &p.functions)
            .filter(|f| f.name == label)
            .count()
    };
    assert_eq!(count("EVENTOUT"), ports);
    assert_eq!(count("BOOT1"), 1);
    assert_eq!(count("V12_IN"), if csp || bga { 2 } else { 0 });
    assert_eq!(count("~{V12_RESET}"), usize::from(csp || bga));
    assert!(
        pins.iter()
            .any(|p| p.name == "~{NRST}" && p.electrical == "bidirectional")
    );
    assert!(
        pins.iter()
            .filter(|p| p.name.starts_with("VREF"))
            .all(|p| p.electrical == "power_in")
    );
    assert_eq!(
        pins.iter().filter(|p| p.name == "VSS").count(),
        ground_bonds(name)[0].len()
    );
    assert_eq!(
        pins.iter()
            .any(|p| p.name == "RFU" && p.hidden && p.electrical == "no_connect"),
        ports > 51
    );
    assert_eq!(pins.iter().any(|p| p.name == "IRROFF"), csp);
    assert_eq!(pins.iter().any(|p| p.name == "REGOFF"), bga || csp);
    let ethernet = name.starts_with("STM32F207") || name.starts_with("STM32F217");
    assert_eq!(count("ETH_TXD0") > 0, ethernet);
    assert_eq!(count("DCMI_D0") > 0, ethernet);
    let desc = component.field("Description");
    assert_eq!(desc.contains("UFBGA176+25"), bga);
    assert_eq!(desc.contains("Ethernet"), ethernet);
    if name == "STM32F205RCTx" {
        assert!(desc.contains("256 kB flash, 96 kB RAM"));
    }
    if name == "STM32F207VCTx" {
        assert!(desc.contains("256 kB flash, 128 kB RAM"));
    }
}

#[test]
fn kicad_stm32f2_routes_external_core_power_and_peripheral_signals() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            (
                "STM32F205RGEx",
                &[
                    ("C2", "V12_IN", "power_in"),
                    ("J3", "V12_IN", "power_in"),
                    ("E7", "~{V12_RESET}", "input"),
                    ("J4", "BOOT1", "input"),
                ],
            ),
            (
                "STM32F205RBTx",
                &[
                    ("14", "ADC1_IN0", "input"),
                    ("23", "TIM1_CH1N", "output"),
                    ("41", "TIM1_CH1", "bidirectional"),
                    ("42", "USB_OTG_FS_VBUS", "input"),
                    ("45", "USB_OTG_FS_DP", "bidirectional"),
                ],
            ),
            (
                "STM32F207IGHx",
                &[
                    ("D1", "RTC_AF1", "bidirectional"),
                    ("D2", "RTC_AF2", "input"),
                    ("A8", "ETH_TXD0", "output"),
                    ("M5", "ETH_TX_CLK", "input"),
                    ("E15", "DCMI_D0", "input"),
                    ("L2", "FSMC_CD", "input"),
                    ("M6", "BOOT1", "input"),
                ],
            ),
            (
                "STM32F215RETx",
                &[
                    ("44", "CAN1_RX", "input"),
                    ("45", "CAN1_TX", "output"),
                    ("46", "SYS_JTMS-SWDIO", "bidirectional"),
                ],
            ),
            (
                "STM32F217IEHx",
                &[
                    ("F13", "V12_IN", "power_in"),
                    ("M10", "V12_IN", "power_in"),
                    ("N3", "~{V12_RESET}", "input"),
                ],
            ),
        ],
    )
}
