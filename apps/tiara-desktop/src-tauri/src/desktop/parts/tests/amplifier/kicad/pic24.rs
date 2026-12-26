use tiara_parts::Component;

const LIB: &str = "MCU_Microchip_PIC24";

pub(super) fn bonds(name: &str) -> Option<&'static [&'static [&'static str]]> {
    Some(match name {
        "PIC24FJ256DA210-xBG" => &[&["B10", "D4", "D5", "F5", "F10", "G6", "G7", "H3"]],
        "PIC24FJ256DA210-xPT" => &[&["15", "36", "45", "65", "75"]],
        "PIC24FJ64GA306-xMR"
        | "PIC24FJ64GA306-xPT"
        | "PIC24FJ128GA306-xMR"
        | "PIC24FJ128GA306-xPT" => &[&["9", "25", "41"], &["10", "26", "38"]],
        _ => return None,
    })
}

#[test]
fn kicad_pic24_preserve_regulator_pins_and_package_wiring() -> Result<(), String> {
    super::check_libraries([(LIB, 7)], check)
}

#[test]
fn kicad_pic24_select_functions_by_package_and_voltage_variant() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            (
                "PIC24FJ256DA210-xBG",
                &[
                    ("K10", "USBID", "input"),
                    ("H8", "VBUS", "input"),
                    ("H2", "USBOEN", "output"),
                    ("L6", "GD2", "output"),
                ],
            ),
            (
                "PIC24FJ256DA210-xPT",
                &[
                    ("51", "USBID", "input"),
                    ("54", "VBUS", "input"),
                    ("21", "USBOEN", "output"),
                    ("39", "GD2", "output"),
                ],
            ),
            (
                "PIC24FV32KA304-IPT",
                &[
                    ("1", "SDA1", "bidirectional"),
                    ("10", "AN12", "input"),
                    ("19", "CTED1", "input"),
                    ("43", "C2OUT", "output"),
                    ("44", "CN22", "input"),
                ],
            ),
            (
                "PIC24FV32KA304-IPT",
                &[("10", "INT2", "input"), ("43", "OC1", "output")],
            ),
            ("PIC24FJ128GA306-xMR", &[("48", "SOSCO", "output")]),
            (
                "PIC24FJ128GA306-xMR",
                &[
                    ("48", "SCLKI", "input"),
                    ("64", "HLVDIN", "input"),
                    ("24", "TDO", "output"),
                ],
            ),
        ],
    )
}

fn check(component: &Component, name: &str, style: u16) {
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    let pin = |n: &str| {
        pins.iter()
            .find(|p| p.number == n)
            .unwrap_or_else(|| panic!("{name} pad {n}"))
    };
    let verify = |n: &str, label: &str, role: &str| {
        let p = pin(n);
        assert_eq!(p.name, label, "{name} pad {n}");
        assert_eq!(p.electrical, role, "{name} pad {n}");
        assert!(!p.hidden, "{name} pad {n}");
    };
    match name {
        "PIC24FV32KA304-IPT" => {
            verify("7", "VCAP", "passive");
            assert!(pin("7").functions.is_empty());
            verify("18", "RA5/~{MCLR}/VPP", "input");
            assert!(pin("18").functions.iter().all(|f| f.electrical == "input"));
        }
        "PIC24FJ256DA210-xPT" => {
            verify("39", "RF13", "bidirectional");
            verify("55", "VUSB", "power_in");
        }
        "PIC24FJ256DA210-xBG" => {
            verify("L6", "RF13", "bidirectional");
            verify("H9", "VUSB", "power_in");
            assert_eq!(
                pins.iter().filter(|p| p.electrical == "no_connect").count(),
                15
            );
            assert!(
                pin("L11")
                    .functions
                    .iter()
                    .all(|f| !matches!(f.name.as_str(), "GD5" | "SCL2"))
            );
        }
        _ => {
            if name.ends_with("MR") {
                verify("65", "EP", "passive");
            } else {
                assert_eq!(pins.len(), 64);
            }
            verify("56", "VCAP/VDDCORE", "passive");
            assert!(
                pins.iter()
                    .flat_map(|p| &p.functions)
                    .all(|f| !matches!(f.name.as_str(), "OCTRIG1" | "SCKLI"))
            );
        }
    }
}
