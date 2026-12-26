use tiara_parts::Component;
const LIB: &str = "MCU_ST_STM32G0";

#[test]
fn kicad_stm32g0_keeps_physical_gpio_remaps_and_supplies() -> Result<(), String> {
    super::check_libraries([(LIB, 228)], check_part)
}

fn check_part(component: &Component, name: &str, style: u16) {
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    assert!(pins.iter().all(|p| !p.hidden), "{name}");
    let count = |label: &str, role: &str| {
        pins.iter()
            .filter(|p| p.name == label && p.electrical == role)
            .count()
    };
    let pin = |n: &str, label: &str, role: &str| {
        pins.iter()
            .any(|p| p.number == n && p.name == label && p.electrical == role && !p.hidden)
    };
    assert_eq!(count("~{NRST}", "bidirectional"), 1);
    assert_eq!(count("VDD/VDDA", "power_in"), 1);
    assert_eq!(count("VSS/VSSA", "power_in"), 1);
    assert_eq!(
        count("EP", "passive"),
        usize::from(name.contains("Ux") && matches!(name.as_bytes().get(9), Some(b'K' | b'C')))
    );
    let boot = pins
        .iter()
        .filter(|p| {
            p.functions
                .iter()
                .any(|f| f.name == "BOOT0" && f.electrical == "input")
        })
        .collect::<Vec<_>>();
    assert_eq!(boot.len(), 1);
    assert!(boot.first().is_some_and(|p| p.name.contains("PA14")));
    let mut ports = 0;
    for p in &pins {
        assert!(!p.name.starts_with("NC/"));
        if p.name.starts_with('P')
            || p.functions
                .iter()
                .any(|f| matches!(f.name.as_str(), "PF2" | "PA0"))
        {
            ports += 1;
        }
        if matches!(p.name.as_str(), "PA11" | "PA12") {
            let alt = if p.name == "PA11" { "PA9" } else { "PA10" };
            assert!(
                p.functions
                    .iter()
                    .any(|f| f.name == alt && f.electrical == "bidirectional")
            );
        }
    }
    assert!(
        component
            .field("Description")
            .contains(&format!("{ports} GPIO")),
        "{name} {ports}"
    );
    match name {
        "STM32G031K8Tx" => {
            assert!(pin("19", "PA9", "bidirectional"));
            assert!(pin("21", "PA10", "bidirectional"));
        }
        "STM32G0B0VETx" => {
            assert!(pin("56", "PA9", "bidirectional"));
            assert!(pin("69", "PA10", "bidirectional"));
        }
        "STM32G0B1NEYx" => {
            assert!(pin("E12", "VSS/VSSA", "power_in"));
            assert!(pin("E2", "VSS", "power_in"));
        }
        "STM32G0B1CBTxN" => assert!(pin("31", "VDDIO2", "power_in")),
        "STM32G0B1CBTx" => assert!(pin("31", "PC7", "bidirectional")),
        _ => {}
    }
}

#[test]
fn kicad_stm32g0_selects_shared_pins_reset_and_serial_roles() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            (
                "STM32G030J6Mx",
                &[
                    ("4", "PA0", "bidirectional"),
                    ("5", "PA11", "bidirectional"),
                    ("8", "SYS_SWCLK (PA14)", "input"),
                ],
            ),
            (
                "STM32G031K8Tx",
                &[
                    ("6", "PF2", "bidirectional"),
                    ("19", "RCC_MCO (PA9)", "output"),
                    ("22", "PA9", "bidirectional"),
                    ("25", "BOOT0", "input"),
                ],
            ),
            (
                "STM32G0B1CBTxN",
                &[
                    ("29", "UCPD1_DBCC1", "passive"),
                    ("32", "USART1_RX (PA10)", "input"),
                ],
            ),
        ],
    )
}
