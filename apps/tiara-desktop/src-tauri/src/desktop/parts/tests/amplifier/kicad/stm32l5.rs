use tiara_parts::Component;

const LIB: &str = "MCU_ST_STM32L5";

// The switch node and supply pins change the ground map on internal SMPS variants.
pub(super) fn ground_bonds(name: &str) -> &'static [&'static [&'static str]] {
    match (name.as_bytes().get(9), name.ends_with("xQ")) {
        (Some(b'C'), _) if name.contains("Ux") => &[&["23", "35", "47", "49"]],
        (Some(b'C'), _) => &[&["23", "35", "47"]],
        (Some(b'M'), _) => &[&["B2", "B5", "B8", "E8", "H2", "J9"]],
        (Some(b'Q'), true) => &[&["E4", "E9", "F6", "G7", "H4", "H9"]],
        (Some(b'Q'), false) => &[&["E4", "E9", "F6", "G7", "H4", "H9", "L10"]],
        (Some(b'R'), true) => &[&["18", "31", "47", "62"]],
        (Some(b'R'), false) => &[&["18", "31", "47", "63"]],
        (Some(b'V'), true) => &[&["10", "26", "49", "74", "98"]],
        (Some(b'V'), false) => &[&["10", "27", "49", "74", "99"]],
        (Some(b'Z'), true) => &[&[
            "16", "37", "48", "58", "71", "83", "94", "107", "120", "129", "142",
        ]],
        (Some(b'Z'), false) => &[&[
            "16", "38", "51", "61", "71", "83", "94", "107", "120", "130", "143",
        ]],
        _ => &[],
    }
}

#[test]
fn kicad_stm32l5_preserves_package_power_and_references_in_both_styles() -> Result<(), String> {
    super::check_libraries([(LIB, 44)], check_part)
}

fn check_part(component: &Component, name: &str, style: u16) {
    let internal = name.ends_with("xQ");
    let external = name.ends_with("xP");
    let package = name.as_bytes().get(9);
    let pads = match package {
        Some(b'C') => 48 + usize::from(name.contains("Ux")),
        Some(b'R') => 64,
        Some(b'M') => 81,
        Some(b'V') => 100,
        Some(b'Q') => 132,
        Some(b'Z') => 144,
        _ => 0,
    };
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    assert_eq!(pins.len(), pads, "{name}");
    let count = |label: &str, role: &str| {
        pins.iter()
            .filter(|p| p.name == label && p.electrical == role)
            .count()
    };
    let functions = |label: &str, role: &str| {
        pins.iter()
            .flat_map(|p| &p.functions)
            .filter(|f| f.name == label && f.electrical == role)
            .count()
    };
    assert_eq!(count("VDD12", "power_in"), 2 * usize::from(external));
    assert_eq!(count("V15SMPS", "power_in"), 2 * usize::from(internal));
    assert_eq!(count("VLXSMPS", "power_out"), usize::from(internal));
    assert_eq!(
        pins.iter().filter(|p| p.name == "VSS").count(),
        ground_bonds(name)[0].len()
    );
    let shared = pads <= 64;
    let separate = pads >= 100 && pads != 132 && !internal;
    assert_eq!(count("VDDA/VREF+", "power_in"), usize::from(shared));
    assert_eq!(count("VREF+", "power_in"), usize::from(!shared));
    assert_eq!(functions("VREFBUF_OUT", "power_out"), usize::from(!shared));
    assert_eq!(count("VREF-", "power_in"), usize::from(separate));
    assert_eq!(count("VSSA/VREF-", "power_in"), usize::from(!separate));
    assert_eq!(count("~{NRST}", "bidirectional"), 1);
    assert_eq!(functions("BOOT0", "input"), 1);
    assert_eq!(functions("DEBUG_NJTRST", "input"), 1);
    let ports = functions("EVENTOUT", "output");
    assert!(
        ports > 0
            && component
                .field("Description")
                .contains(&format!("{ports} GPIO"))
    );
    if pads == 132 {
        for (ball, label) in [("H3", "OPAMP1_VINM"), ("M2", "OPAMP2_VINM")] {
            assert!(
                pins.iter()
                    .any(|p| p.number == ball && p.name == label && p.electrical == "input")
            );
        }
    }
}

#[test]
fn kicad_stm32l5_switches_boot_analog_timer_and_serial_roles() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            (
                "STM32L552CETxP",
                &[
                    ("10", "ADC1_IN5", "input"),
                    ("11", "OPAMP1_VINM", "input"),
                    ("14", "DAC1_OUT1", "output"),
                    ("17", "TIM17_CH1", "bidirectional"),
                    ("26", "TIM1_CH1N", "output"),
                    ("31", "TIM17_BKIN", "bidirectional"),
                    ("33", "FDCAN1_TX", "output"),
                    ("40", "DEBUG_NJTRST", "input"),
                    ("41", "UCPD1_DBCC1", "passive"),
                    ("44", "BOOT0", "input"),
                ],
            ),
            (
                "STM32L552MEYxP",
                &[
                    ("G8", "VREFBUF_OUT", "power_out"),
                    ("D7", "BOOT0", "input"),
                    ("B6", "DEBUG_NJTRST", "input"),
                ],
            ),
            (
                "STM32L562RETxQ",
                &[
                    ("14", "USART2_NSS", "input"),
                    ("20", "SPI1_NSS", "bidirectional"),
                    ("22", "USART3_NSS", "input"),
                    ("44", "USART1_NSS", "input"),
                    ("60", "BOOT0", "input"),
                ],
            ),
        ],
    )
}
