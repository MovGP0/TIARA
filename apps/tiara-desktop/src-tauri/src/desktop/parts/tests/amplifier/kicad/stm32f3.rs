use tiara_parts::Component;
const LIB: &str = "MCU_ST_STM32F3";

// Only pins on the same VSS contact are stacked. Sigma-delta supplies and EP are separate.
pub(super) fn bonds(name: &str) -> Option<&'static [&'static [&'static str]]> {
    if !name.starts_with("STM32F3") {
        return None;
    }
    let sigma = name.starts_with("STM32F37");
    let medium = matches!(name.as_bytes().get(10), Some(b'B' | b'C')) || name.contains("_B-C_");
    Some(
        match (
            name.as_bytes().get(9)?,
            name.get(name.len().checked_sub(2)?..)?,
        ) {
            (b'C', "Tx") if !sigma => &[&["23", "35", "47"]],
            (b'C', "Yx") if name.starts_with("STM32F303") || name.starts_with("STM32F334") => {
                &[&["B1", "B7", "F6"]]
            }
            (b'C', "Yx") => &[&["B1", "D3", "F7"]],
            (b'K', "Tx" | "Ux") => &[&["16", "32"]],
            (b'R', "Tx") if !sigma && medium => &[&["31", "47", "63"]],
            (b'R', "Tx") if !sigma => &[&["18", "31", "47", "63"]],
            (b'R', "Yx") => &[&["C6", "G4", "G5"]],
            (b'V', "Tx") if sigma => &[&["74", "99"]],
            (b'V', "Tx") if medium => &[&["49", "74", "99"]],
            (b'V', "Tx") => &[&["27", "49", "74", "99"]],
            (b'V', "Hx") if sigma => &[&["D3", "F11"]],
            (b'V', "Hx") => &[&["D3", "E3", "F11", "F12"]],
            (b'V', "Yx") => &[&["A1", "A2", "B1", "C7", "J1", "K1", "K2", "K9", "K10"]],
            (b'Z', "Tx") => &[&[
                "16", "38", "51", "61", "71", "83", "94", "107", "120", "130", "143",
            ]],
            _ => return None,
        },
    )
}

#[test]
fn kicad_stm32f3_checks_option_bit_event_routes_and_supplies() -> Result<(), String> {
    super::check_libraries([(LIB, 126)], check_part)
}

fn check_part(component: &Component, name: &str, style: u16) {
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    let count = |label: &str, role: &str| {
        pins.iter()
            .filter(|p| p.name == label && p.electrical == role)
            .count()
    };
    let ports = pins.iter().filter(|p| p.name.starts_with('P')).count();
    let description = component.field("Description");
    assert!(description.contains(&format!("{ports} GPIO")));
    assert_eq!(count("~{NRST}", "bidirectional"), 1);
    assert_eq!(
        count("~{NPOR}", "input"),
        usize::from(name.as_bytes().get(8) == Some(&b'8'))
    );
    assert_eq!(count("BOOT0", "input"), 1);
    assert_eq!(count("EP", "passive"), usize::from(name.ends_with("Ux")));
    if name.ends_with("Ux") {
        assert_eq!(count("VSSA/VREF-", "power_in"), 1);
        assert!(pins.iter().any(|p| p.number == "7" && p.name == "PA0"));
        assert!(
            pins.iter()
                .any(|p| p.number == "33" && p.name == "EP" && !p.hidden)
        );
        assert_eq!(count("PB1", "bidirectional"), 0);
    }
    if name.starts_with("STM32F37") && name.as_bytes().get(9) == Some(&b'C') {
        assert!(pins.iter().any(|p| p.number == "17" && p.name == "VDD"));
        assert_eq!(count("PA7", "bidirectional"), 0);
    }
    let small = name.starts_with("STM32F303K") || name.starts_with("STM32F334K");
    let high = matches!(name.as_bytes().get(10), Some(b'D' | b'E')) || name.contains("_D-E_");
    for p in pins {
        assert!(!p.functions.iter().any(|f| f.name == "BOOT1"));
        if small {
            assert!(
                !p.functions
                    .iter()
                    .any(|f| f.name.starts_with("COMP6_") || f.name.starts_with("USART3_"))
            );
        }
        let event = p
            .functions
            .iter()
            .any(|f| f.name == "EVENTOUT" && f.electrical == "output");
        assert_eq!(
            event,
            p.name.starts_with('P')
                && (high || !matches!(p.name.as_str(), "PC13" | "PC14" | "PC15" | "PF0" | "PF1")),
            "{name} {}",
            p.number
        );
    }
}

#[test]
fn kicad_stm32f3_selects_fmc_high_resolution_timer_and_sigma_delta() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            (
                "STM32F303ZETx",
                &[
                    ("10", "FMC_A0", "output"),
                    ("85", "FMC_D0", "bidirectional"),
                    ("103", "USB_DM", "bidirectional"),
                ],
            ),
            (
                "STM32F334K4Ux",
                &[
                    ("13", "OPAMP2_VOUT", "output"),
                    ("22", "HRTIM1_FLT1", "input"),
                ],
            ),
            ("STM32F303ZETx", &[("10", "EVENTOUT", "output")]),
            ("STM32F334K4Ux", &[("13", "OPAMP2_DIG", "passive")]),
            (
                "STM32F378VCHx",
                &[
                    ("L9", "SDADC1_AIN0P", "input"),
                    ("A10", "SYS_JTCK-SWCLK", "input"),
                ],
            ),
        ],
    )
}
