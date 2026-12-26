use tiara_parts::Component;
const LIB: &str = "MCU_ST_STM32L0";

pub(super) fn bonds(name: &str) -> Option<&'static [&'static [&'static str]]> {
    if !name.starts_with("STM32L0") {
        return None;
    }
    let series = name.as_bytes().get(7)?;
    Some(
        match (
            name.as_bytes().get(9)?,
            name.get(name.len().checked_sub(2)?..)?,
        ) {
            (b'C', "Tx" | "Ux") => &[&["23", "35", "47"]],
            (b'G', "Ux") if matches!(series, b'3' | b'4') => &[&["16", "28"]],
            (b'K', "Tx") => &[&["16", "32"]],
            (b'K', "Ux") if matches!(series, b'7' | b'8') => &[&["16", "31"]],
            (b'R', "Hx" | "Ix") => &[&["C2", "D4", "D5", "D6"]],
            (b'R', "Tx") => &[&["18", "31", "47", "63"]],
            (b'V', "Tx") => &[&["27", "49", "74", "99"]],
            (b'V', "Ix") => &[&["D3", "E3", "F11", "F12"]],
            _ => return None,
        },
    )
}

#[test]
fn kicad_stm32l0_checks_shared_boot_input_and_ground_pad() -> Result<(), String> {
    super::check_libraries([(LIB, 245)], check_part)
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
    let shared = name.starts_with("STM32L011")
        || name.starts_with("STM32L021")
        || matches!(name, "STM32L010F4Px" | "STM32L010K4Tx");
    assert_eq!(count("~{NRST}", "bidirectional"), 1);
    assert_eq!(count("BOOT0", "input"), usize::from(!shared));
    assert_eq!(count("PB9", "input"), usize::from(shared));
    assert_eq!(
        count("VLCD", "passive"),
        usize::from(name.as_bytes().get(8) == Some(&b'3'))
    );
    let pin = |n: &str, label: &str, role: &str| {
        pins.iter()
            .any(|p| p.number == n && p.name == label && p.electrical == role && !p.hidden)
    };
    if name.ends_with("Ux") {
        match name.as_bytes().get(9) {
            Some(b'C') => assert!(pin("49", "EP", "passive")),
            Some(b'K') if matches!(name.as_bytes().get(7), Some(b'7' | b'8')) => {
                assert!(pin("33", "EP", "passive"));
            }
            Some(b'K') => assert!(pin("33", "VSS/VSSA", "power_in")),
            _ => {}
        }
    }
    if name == "STM32L062C8Ux" {
        assert!(pin("1", "VDD", "power_in"));
        assert!(pin("36", "VDD_USB", "power_in"));
        assert!(pin("46", "PB9", "bidirectional"));
    }
    if name.ends_with("UxS") {
        assert!(pin("28", "PB7", "bidirectional"));
    }
    let legacy = matches!(name, "STM32L041C4Tx" | "STM32L041C_4-6_Tx");
    assert_eq!(description.contains("legacy"), legacy);
    assert_eq!(
        component
            .field("Datasheet")
            .ends_with("stm32l041c6.pdf#page=121"),
        legacy
    );
    for p in pins {
        if name.as_bytes().get(8) == Some(&b'3') {
            let rail = match p.name.as_str() {
                "PB12" => Some("LCD_VLCD1"),
                "PB2" => Some("LCD_VLCD2"),
                "PB0" => Some("LCD_VLCD3"),
                _ => None,
            };
            if let Some(expected) = rail {
                let mut bias = p
                    .functions
                    .iter()
                    .filter(|f| f.name.starts_with("LCD_VLCD"));
                assert_eq!(
                    bias.next().map(|f| f.name.as_str()),
                    Some(expected),
                    "{name} {}",
                    p.name
                );
                assert!(bias.next().is_none());
            }
        }
        let boot = p
            .functions
            .iter()
            .any(|f| f.name == "BOOT0" && f.electrical == "input");
        assert_eq!(boot, shared && p.name == "PB9");
    }
}

#[test]
fn kicad_stm32l0_selects_boot_usb_and_lcd_routes() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            (
                "STM32L011D3Px",
                &[("1", "BOOT0", "input"), ("5", "ADC_IN0", "input")],
            ),
            (
                "STM32L052K6Ux",
                &[
                    ("21", "USB_DM", "bidirectional"),
                    ("22", "USB_DP", "bidirectional"),
                ],
            ),
            (
                "STM32L073VZTx",
                &[("24", "LCD_SEG0", "output"), ("96", "EVENTOUT", "output")],
            ),
        ],
    )
}
