use tiara_parts::Component;
const LIB: &str = "MCU_ST_STM32F4";

pub(super) fn bonds(name: &str) -> Option<&'static [&'static [&'static str]]> {
    if !name.starts_with("STM32F4") {
        return None;
    }
    let series = name.get(6..9)?;
    let dsi = matches!(series, "469" | "479");
    let ccm = matches!(
        series,
        "405" | "407" | "415" | "417" | "427" | "429" | "437" | "439"
    );
    let package = name.trim_end_matches('P');
    Some(
        match (
            name.as_bytes().get(9)?,
            package.get(package.len().checked_sub(2)?..)?,
        ) {
            (b'A', "Hx") if dsi => &[
                &[
                    "D11", "E3", "F5", "F8", "G7", "G9", "J1", "J10", "J6", "J7", "M9",
                ],
                &["H11", "K11"],
            ],
            (b'A', "Hx") => &[&["D11", "D7", "E7", "F5", "F6", "G7", "G9", "J10", "J6", "J7"]],
            (b'A', "Yx") => &[&[
                "A4", "B10", "B7", "C1", "F12", "F2", "H7", "J11", "M1", "N11", "N8", "P4",
            ]],
            (b'B', "Tx") if dsi => &[
                &[
                    "114", "136", "14", "149", "170", "184", "202", "25", "51", "60", "72", "82",
                    "93",
                ],
                &["122", "128"],
            ],
            (b'B', "Tx") => &[&[
                "114", "125", "136", "14", "149", "170", "184", "202", "25", "51", "60", "72",
                "82", "93",
            ]],
            (b'C', "Fx" | "Yx") => &[&["A6", "B1", "D3"]],
            (b'C', "Tx") => &[&["23", "35", "46"]],
            (b'C', "Ux") => &[&["23", "35", "47"]],
            (b'I', "Hx") if dsi => &[&[
                "D5", "D7", "D8", "D9", "F10", "F12", "F2", "F6", "F7", "F8", "F9", "G10", "G12",
                "G2", "G6", "G7", "G8", "G9", "H10", "H6", "H7", "H8", "H9", "J10", "J6", "J7",
                "J8", "J9", "K10", "K6", "K7", "K8", "K9", "M8", "M9",
            ]],
            (b'I', "Hx") => &[&[
                "D5", "D7", "D8", "D9", "F10", "F12", "F2", "F6", "F7", "F8", "F9", "G10", "G12",
                "G2", "G6", "G7", "G8", "G9", "H10", "H12", "H6", "H7", "H8", "H9", "J10", "J6",
                "J7", "J8", "J9", "K10", "K6", "K7", "K8", "K9", "M8", "M9",
            ]],
            (b'I', "Tx") if dsi => &[
                &["103", "109"],
                &[
                    "117", "130", "135", "14", "148", "158", "22", "61", "71", "95",
                ],
            ],
            (b'I', "Tx") => &[&[
                "102", "113", "126", "135", "14", "148", "158", "22", "61", "71", "90",
            ]],
            (b'M', "Yx") if series == "446" => &[&["B1", "B7", "G8", "H3"]],
            (b'M', "Yx") => &[&["A8", "B1", "D8", "H7", "J2"]],
            (b'N', "Hx") => &[&[
                "F10", "F2", "F6", "F7", "F8", "F9", "G10", "G6", "H10", "H6", "J10", "J6", "K10",
                "K6", "K7", "K8", "K9", "L6",
            ]],
            (b'O', "Yx") => &[&["C9", "E5", "E7", "E8"]],
            (b'R', "Ix") => &[&["C2", "D5", "D6"]],
            (b'R', "Tx") if matches!(series, "405" | "415") => &[&["18", "63"]],
            (b'R', "Tx") => &[&["18", "31", "47", "63"]],
            (b'R', "Yx") => &[&["A7", "B1", "H2"]],
            (b'T', "Yx") => &[&["A5", "B1", "F2"]],
            (b'V', "Hx") => &[&["D3", "F11", "F12", "F2"]],
            (b'V', "Tx") if dsi => &[&["2", "23", "44", "7", "78"]],
            (b'V', "Tx") if ccm => &[&["10", "27", "74", "99"]],
            (b'V', "Tx") => &[&["10", "27", "49", "74", "99"]],
            (b'Z', "Hx" | "Jx") => &[&["D2", "E6", "E7", "G10", "G4", "G8", "H6"]],
            (b'Z', "Tx") if dsi => &[&["109", "122", "129", "15", "33", "55", "76"]],
            (b'Z', "Tx") => &[&["107", "120", "130", "16", "38", "51", "61", "83", "94"]],
            (b'Z', "Yx") => &[&["D2", "E7", "F5", "H2", "H3", "H7"]],
            _ => return None,
        },
    )
}

#[test]
fn kicad_stm32f4_checks_supplies_and_package_functions() -> Result<(), String> {
    super::check_libraries([(LIB, 300)], check_part)
}

fn check_part(component: &Component, name: &str, style: u16) {
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    let count = |label: &str, role: &str| {
        pins.iter()
            .filter(|p| p.name == label && p.electrical == role)
            .count()
    };
    let pad = |number: &str, label: &str, role: &str| {
        assert!(
            pins.iter()
                .any(|p| p.number == number && p.name == label && p.electrical == role),
            "{name} {number} {label}"
        );
    };
    let ports = pins
        .iter()
        .filter(|p| p.name.starts_with('P') && p.name != "PDR_ON")
        .count();
    let description = component.field("Description");
    assert!(
        description.contains(&format!("{ports} GPIO")),
        "{name} {ports}"
    );
    assert!(description.contains("VDD 1.8-3.6 V"));
    assert_eq!(
        description.contains("1.7 V with external supervisor"),
        count("PDR_ON", "input") == 1
    );
    let bypass = count("BYPASS_REG", "input") == 1;
    if name.ends_with("Ux") {
        pad("49", "EP", "passive");
        assert!(pins.iter().any(|p| p.number == "49" && !p.hidden));
    }
    match name {
        "STM32F401CCUx" => pad("9", "VDDA/VREF+", "power_in"),
        "STM32F446MCYx" => pad("H8", "VDDA/VREF+", "power_in"),
        "STM32F413ZGJx" => pad("F4", "VDD", "power_in"),
        "STM32F469VGTx" => {
            pad("56", "VCAPDSI", "power_out");
            assert_eq!(ports, 71);
        }
        _ => {}
    }
    for p in pins {
        let has = |label: &str, role: &str| {
            p.functions
                .iter()
                .any(|f| f.name == label && f.electrical == role)
        };
        let no_event = match name.get(6..9) {
            Some("405" | "407" | "415" | "417") => {
                matches!(p.name.as_str(), "PI8" | "PC13" | "PC14" | "PC15")
            }
            Some("411") => matches!(p.name.as_str(), "PH0" | "PH1" | "PC13" | "PC14" | "PC15"),
            _ => false,
        };
        assert_eq!(
            has("EVENTOUT", "output"),
            p.name.starts_with('P') && p.name != "PDR_ON" && !no_event,
            "{name} {}",
            p.number
        );
        assert_eq!(has("~{V12_RESET}", "input"), bypass && p.name == "PA0");
        assert_eq!(has("BOOT1", "input"), p.name == "PB2");
    }
}

#[test]
fn kicad_stm32f4_selects_trace_external_memory_and_reset() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            ("STM32F401CCUx", &[("20", "BOOT1", "input")]),
            ("STM32F410RBTx", &[("54", "SYS_TRACED3", "output")]),
            ("STM32F412VGTx", &[("25", "FSMC_D4", "bidirectional")]),
            ("STM32F401VCHx", &[("L2", "~{V12_RESET}", "input")]),
        ],
    )
}
