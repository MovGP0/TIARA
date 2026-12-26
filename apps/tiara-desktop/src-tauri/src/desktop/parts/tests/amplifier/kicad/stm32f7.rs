use tiara_parts::Component;
const LIB: &str = "MCU_ST_STM32F7";

pub(super) fn bonds(name: &str) -> Option<&'static [&'static [&'static str]]> {
    if !name.starts_with("STM32F7") {
        return None;
    }
    let series = name.get(6..9)?;
    let dsi = matches!(series, "769" | "779");
    let phy = matches!(series, "723" | "733");
    Some(
        match (
            name.as_bytes().get(9)?,
            name.get(name.len().checked_sub(2)?..)?,
        ) {
            (b'A', "Yx") => &[&[
                "A11", "A8", "B6", "C2", "F1", "F13", "J13", "J9", "M1", "N4", "N5", "P9",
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
            (b'I', "Kx") => &[&[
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
            (b'I', "Tx") if phy => &[&[
                "104", "113", "126", "135", "14", "148", "158", "22", "61", "71", "90",
            ]],
            (b'I', "Tx") => &[&[
                "102", "113", "126", "135", "14", "148", "158", "22", "61", "71", "90",
            ]],
            (b'N', "Hx") => &[&[
                "F10", "F2", "F6", "F7", "F8", "F9", "G10", "G6", "H10", "H6", "J10", "J6", "K10",
                "K6", "K7", "K8", "K9", "L6",
            ]],
            (b'R', "Tx") => &[&["18", "31", "47", "63"]],
            (b'V', "Hx") => &[&["C2", "E4", "E5", "J1"]],
            (b'V', "Tx") => &[&["10", "26", "49", "74", "99"]],
            (b'V', "Yx") => &[&["A2", "A8", "F9", "K3", "K8"]],
            (b'Z', "Ix") => &[&["D2", "E6", "E7", "G10", "G4", "G8", "H6"]],
            (b'Z', "Tx") if phy || series == "730" => {
                &[&["107", "120", "130", "16", "38", "51", "61", "85", "94"]]
            }
            (b'Z', "Tx") => &[&["107", "120", "130", "16", "38", "51", "61", "83", "94"]],
            (b'Z', "Yx") => &[&["D2", "E7", "F5", "H2", "H3", "H7"]],
            _ => return None,
        },
    )
}

#[test]
fn kicad_stm32f7_checks_regulator_and_phy_packages() -> Result<(), String> {
    super::check_libraries([(LIB, 156)], check_part)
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
    assert!(description.contains("VDD 1.8-3.6 V"));
    assert_eq!(
        description.contains("1.7 V with external supervisor"),
        count("PDR_ON", "input") == 1
    );
    assert!(
        description.contains(&format!("{ports} GPIO")),
        "{name} {ports}"
    );
    let fixed = name.starts_with("STM32F768") || name.starts_with("STM32F778");
    let bypass = count("BYPASS_REG", "input") == 1;
    assert_eq!(count("~{PA0}", "input"), usize::from(fixed));
    if fixed {
        assert_eq!(ports, 127);
        pad("M13", "~{PA0}", "input");
        pad("C1", "VCAP_2", "power_in");
        pad("P5", "VCAP_1", "power_in");
    }
    let phy = name.starts_with("STM32F723")
        || name.starts_with("STM32F733")
        || matches!(name, "STM32F730I8Kx" | "STM32F730Z8Tx");
    assert_eq!(count("OTG_HS_REXT", "passive"), usize::from(phy));
    assert_eq!(count("VDD12OTGHS", "power_out"), usize::from(phy));
    if name == "STM32F723VETx" {
        pad("53", "OTG_HS_REXT", "passive");
        pad("54", "VDDPHYHS", "power_in");
        pad("55", "VDD12OTGHS", "power_out");
    }
    if name == "STM32F769BITx" {
        pad("119", "VCAPDSI", "power_out");
        pad("120", "DSIHOST_D0P", "bidirectional");
        pad("125", "VDD12DSI", "power_in");
    }
    for p in pins {
        let has = |label: &str, role: &str| {
            p.functions
                .iter()
                .any(|f| f.name == label && f.electrical == role)
        };
        assert_eq!(
            has("EVENTOUT", "output"),
            p.name.starts_with('P') && p.name != "PDR_ON"
        );
        assert_eq!(has("~{V12_RESET}", "input"), bypass && p.name == "PA0");
        if p.name == "~{PA0}" {
            assert!(p.functions.is_empty());
        }
        if p.name == "PC1" {
            assert!(has("RTC_TAMP3", "input"));
            assert!(!p.functions.iter().any(|f| f.name == "RTC_TS"));
        }
        if phy {
            assert!(!p.functions.iter().any(|f| f.name.contains("_ULPI_")));
        }
    }
}

#[test]
fn kicad_stm32f7_selects_timestamp_ulpi_and_bypass_reset() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            (
                "STM32F723VETx",
                &[("7", "RTC_TS", "input"), ("16", "RTC_TAMP3", "input")],
            ),
            (
                "STM32F730R8Tx",
                &[
                    ("8", "USB_OTG_HS_ULPI_STP", "output"),
                    ("21", "USB_OTG_HS_ULPI_CK", "input"),
                ],
            ),
            ("STM32F746IEKx", &[("N3", "~{V12_RESET}", "input")]),
        ],
    )
}
