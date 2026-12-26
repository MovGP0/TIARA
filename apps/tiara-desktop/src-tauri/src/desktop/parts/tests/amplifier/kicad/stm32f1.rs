use tiara_parts::Component;

const LIB: &str = "MCU_ST_STM32F1";

// The center pads on the QFN packages need their own PCB connections.
pub(super) fn bonds(name: &str) -> Option<&'static [&'static [&'static str]]> {
    if !name.starts_with("STM32F1") {
        return None;
    }
    Some(
        match (
            name.as_bytes().get(9)?,
            name.get(name.len().checked_sub(2)?..)?,
        ) {
            (b'T', "Ux") => &[&["18", "26", "36"]],
            (b'C', "Ux" | "Tx") => &[&["23", "35", "47"]],
            (b'R', "Hx") => &[&["C2", "D4", "D5", "D6"]],
            (b'R', "Tx") => &[&["18", "31", "47", "63"]],
            (b'R', "Yx") => &[&["A7", "B1", "F5", "H2"]],
            (b'V', "Tx") => &[&["10", "27", "49", "74", "99"]],
            (b'V', "Hx") => &[&["C2", "E4", "E5", "E6", "E7"]],
            (b'V', "Ix") => &[&["D3", "E3", "F2", "F11", "F12"]],
            (b'Z', "Tx") => &[&[
                "16", "38", "51", "61", "71", "83", "94", "107", "120", "130", "143",
            ]],
            (b'Z', "Hx") => &[&[
                "D2", "E5", "E6", "E7", "G4", "G8", "G9", "G10", "H5", "H6", "H7",
            ]],
            _ => return None,
        },
    )
}

#[test]
fn kicad_stm32f1_checks_package_references_and_event_routing() -> Result<(), String> {
    super::check_libraries([(LIB, 178)], check_part)
}

fn check_part(component: &Component, name: &str, style: u16) {
    let ep = name.ends_with("Ux");
    let (pads, ports) = match name.as_bytes().get(9) {
        Some(b'T') => (37, 26),
        Some(b'C') => (48 + usize::from(ep), 37),
        Some(b'R') => (64, if name.ends_with("Tx") { 51 } else { 50 }),
        Some(b'V') => (100, 80),
        Some(b'Z') => (144, 112),
        _ => panic!("unrecognized package {name}"),
    };
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    assert_eq!(pins.len(), pads, "{name}");
    let count = |label: &str, role: &str| {
        pins.iter()
            .filter(|p| p.name == label && p.electrical == role)
            .count()
    };
    assert_eq!(count("~{NRST}", "bidirectional"), 1);
    assert_eq!(count("BOOT0", "input"), 1);
    assert_eq!(
        count("VREF+", "power_in"),
        usize::from(ports == 50 || pads >= 100)
    );
    assert_eq!(
        count("VDDA/VREF+", "power_in"),
        usize::from(ports != 50 && pads < 100)
    );
    assert_eq!(count("VREF-", "power_in"), usize::from(pads >= 100));
    assert_eq!(count("VSSA/VREF-", "power_in"), usize::from(pads < 100));
    assert_eq!(count("OSC_OUT", "output"), usize::from(pads >= 100));
    assert_eq!(count("EP", "passive"), usize::from(ep));
    if ep {
        assert!(
            pins.iter()
                .any(|p| p.name == "EP" && p.number == pads.to_string() && !p.hidden)
        );
    }
    assert_eq!(
        pins.iter().filter(|p| p.name.starts_with('P')).count(),
        ports
    );
    assert!(
        component
            .field("Description")
            .contains(&format!("{ports} GPIO"))
    );
    for p in pins {
        let has = |label: &str, role: &str| {
            p.functions
                .iter()
                .any(|f| f.name == label && f.electrical == role)
        };
        assert_eq!(has("BOOT1", "input"), p.name == "PB2");
        // The shared pin table covers F105 and F107. Table 2 limits I2C2 to F105.
        if name.starts_with("STM32F105") || name.starts_with("STM32F107") {
            for (pin, function) in [
                ("PB10", "I2C2_SCL"),
                ("PB11", "I2C2_SDA"),
                ("PB12", "I2C2_SMBA"),
            ] {
                assert_eq!(
                    has(function, "bidirectional"),
                    name.starts_with("STM32F105") && p.name == pin,
                    "{name} {function} {}",
                    p.number
                );
            }
        }
        // AFIO_EVCR selects only ports A through E, even on the 144-pin devices.
        assert_eq!(
            has("EVENTOUT", "output"),
            matches!(p.name.as_bytes(), [b'P', b'A'..=b'E', ..]),
            "{name} {}",
            p.number
        );
    }
}

#[test]
fn kicad_stm32f1_selects_ethernet_usb_clock_and_memory_signals() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            (
                "STM32F100C4Tx",
                &[("14", "DAC_OUT1", "output"), ("21", "CEC", "bidirectional")],
            ),
            (
                "STM32F101T4Ux",
                &[("3", "RCC_OSC_OUT", "output"), ("17", "BOOT1", "input")],
            ),
            (
                "STM32F103CBUx",
                &[
                    ("16", "TIM1_BKIN", "input"),
                    ("30", "USART1_TX", "bidirectional"),
                    ("32", "USB_DM", "bidirectional"),
                    ("33", "USB_DP", "bidirectional"),
                ],
            ),
            (
                "STM32F103VBIx",
                &[
                    ("A11", "SYS_JTMS-SWDIO", "bidirectional"),
                    ("B12", "CAN_RX", "input"),
                ],
            ),
            (
                "STM32F103ZETx",
                &[("49", "FSMC_NIOS16", "input"), ("113", "SDIO_CK", "output")],
            ),
            (
                "STM32F103RCYx",
                &[("C4", "SDIO_CK", "output"), ("H3", "BOOT1", "input")],
            ),
            (
                "STM32F107VCTx",
                &[
                    ("18", "ETH_TX_CLK", "input"),
                    ("24", "ETH_REF_CLK", "input"),
                    ("25", "ETH_MDIO", "bidirectional"),
                    ("51", "ETH_TXD0", "output"),
                    ("68", "USB_OTG_FS_VBUS", "input"),
                ],
            ),
        ],
    )
}
