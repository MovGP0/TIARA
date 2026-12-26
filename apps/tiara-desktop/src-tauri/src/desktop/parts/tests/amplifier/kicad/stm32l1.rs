use tiara_parts::Component;
const LIB: &str = "MCU_ST_STM32L1";

pub(super) fn bonds(name: &str) -> Option<&'static [&'static [&'static str]]> {
    if !name.starts_with("STM32L1") {
        return None;
    }
    let package = name.trim_end_matches(['A', 'X']);
    Some(
        match (
            name.as_bytes().get(9)?,
            package.get(package.len().checked_sub(2)?..)?,
        ) {
            (b'C', "Tx" | "Ux") => &[&["23", "35", "47"]],
            (b'Q', "Hx") => &[&["D3", "E3", "F2", "F6", "F7", "F11", "F12"]],
            (b'R', "Hx") => &[&["C2", "D4", "D5", "D6"]],
            (b'R', "Tx") => &[&["18", "31", "47", "63"]],
            (b'R', "Yx") => &[&["A7", "B1", "F5", "H2"]],
            (b'U', "Yx") => &[&["A1", "A7", "H5", "J1"]],
            (b'V', "Tx") => &[&["10", "27", "49", "74", "99"]],
            (b'V', "Hx") => &[&["D3", "E3", "F2", "F11", "F12"]],
            (b'V', "Yx") => &[&["A1", "C7", "D2", "E8", "K8", "L2", "M1"]],
            (b'Z', "Tx") => &[&[
                "16", "38", "51", "61", "71", "83", "94", "107", "120", "130", "143",
            ]],
            _ => return None,
        },
    )
}

#[test]
fn kicad_stm32l1_checks_lcd_references_and_boot_routes() -> Result<(), String> {
    super::check_libraries([(LIB, 158)], check_part)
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
    let lcd = !name.starts_with("STM32L151");
    assert_eq!(count("~{NRST}", "bidirectional"), 1);
    assert_eq!(count("BOOT0", "input"), 1);
    assert_eq!(count("VLCD/VDD", "power_in"), usize::from(!lcd));
    assert_eq!(count("VLCD", "passive"), usize::from(lcd));
    assert_eq!(count("EP", "passive"), usize::from(name.contains("Ux")));
    if name.contains("Ux") {
        assert!(
            pins.iter()
                .any(|p| p.number == "49" && p.name == "EP" && !p.hidden)
        );
    }
    if let Some(ram) = match name {
        "STM32L100C6UxA" => Some(4),
        "STM32L100R8TxA" => Some(8),
        "STM32L100RBTxA" => Some(16),
        _ => None,
    } {
        assert!(description.contains(&format!(", {ram} kB SRAM,")));
    }
    if name.as_bytes().get(9) == Some(&b'Q') {
        assert_eq!(ports, 109);
        let k1 = match name.as_bytes().get(10) {
            Some(b'C') => ("K1?", "passive"),
            Some(b'D') => ("OPAMP3_VINM", "input"),
            Some(b'E') => ("NC", "no_connect"),
            _ => panic!("Unknown density for {name}"),
        };
        assert!(
            pins.iter()
                .any(|p| p.number == "K1" && p.name == k1.0 && p.electrical == k1.1)
        );
        assert_eq!(count("OPAMP1_VINM", "input"), 1);
        assert_eq!(count("OPAMP2_VINM", "input"), 1);
    }
    for p in pins {
        let has = |label: &str, role: &str| {
            p.functions
                .iter()
                .any(|f| f.name == label && f.electrical == role)
        };
        assert_eq!(has("BOOT1", "input"), p.name == "PB2");
        assert_eq!(
            has("EVENTOUT", "output"),
            p.name.starts_with('P') && !p.name.starts_with("PH"),
            "{name} {}",
            p.number
        );
        if !lcd {
            assert!(
                !p.functions
                    .iter()
                    .any(|f| f.name.starts_with("LCD_") || f.name.starts_with("VLCDRAIL"))
            );
        }
    }
}

#[test]
fn kicad_stm32l1_selects_adc_bank_lcd_rails_and_analog_inputs() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            (
                "STM32L151C6Tx",
                &[("5", "RCC_OSC_IN", "input"), ("20", "BOOT1", "input")],
            ),
            ("STM32L152C6TxA", &[("20", "VLCDRAIL1", "passive")]),
            (
                "STM32L152CCTx",
                &[("20", "ADC_IN0b", "input"), ("43", "COMP2_INP", "input")],
            ),
            (
                "STM32L151QDHx",
                &[
                    ("J2", "OPAMP3_VINP", "input"),
                    ("K2", "OPAMP3_VOUT", "output"),
                ],
            ),
            (
                "STM32L162ZETx",
                &[("27", "LCD_SEG19", "output"), ("48", "ADC_IN0b", "input")],
            ),
        ],
    )
}
