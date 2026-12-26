use tiara_parts::Component;

pub(super) fn bonds(name: &str) -> Option<&'static [&'static [&'static str]]> {
    Some(match name {
        "AT42QT1010-M" | "AT42QT1011-M" | "AT42QT1012-M" => &[&["4", "9"]],
        "AT42QT1040-M" | "AT42QT1050-M" | "AT42QT1070-M" => &[&["8", "21"]],
        "AT42QT1060-M" => &[&["3", "16", "17"], &["4", "18", "29"]],
        "AT42QT1110-M" => &[&["4", "18"], &["5", "21", "33"]],
        _ => return None,
    })
}

#[test]
fn kicad_touch_controllers_keep_pad_numbers_and_output_types() -> Result<(), String> {
    super::check_libraries([("Sensor_Touch", 24)], check)
}

fn check(component: &Component, name: &str, style: u16) {
    let pad = |number: &str| {
        component
            .pins
            .iter()
            .find(|p| p.number == number && p.style == style)
            .unwrap_or_else(|| panic!("{name} pad {number}"))
    };
    let alert = |number: &str| {
        assert_eq!(pad(number).electrical, "open_collector");
        assert!(pad(number).name.starts_with("~{"));
    };
    match name {
        "AT42QT1010-M" | "AT42QT1011-M" | "AT42QT1012-M" => {
            assert_eq!(pad("5").name, "OUT");
            assert_eq!(pad("1").electrical, "bidirectional");
        }
        "AT42QT1010-TSHR" | "AT42QT1011-TSHR" | "AT42QT1012-T" => {
            assert_eq!(pad("1").name, "OUT");
            assert_eq!(pad("3").electrical, "bidirectional");
        }
        "AT42QT1040-M" => {
            assert_eq!(pad("13").name, "~{OUT3}");
            assert_eq!(pad("14").name, "~{OUT2}");
        }
        "AT42QT1050-U" => {
            assert_eq!(pad("C3").name, "SCL");
            assert_eq!(pad("C5").name, "SDA");
            alert("D2");
        }
        "AT42QT1050-M" => alert("14"),
        "AT42QT1060-M" => assert_eq!(pad("24").electrical, "bidirectional"),
        "AT42QT1070-M" | "AT42QT1070-S" => {
            let n = if name.ends_with('M') { "16" } else { "7" };
            assert_eq!(pad(n).name, "KEY6");
        }
        "AT42QT1110-M" => assert_eq!(pad("31").name, "SNS10K"),
        "CAP1206-x-SL" => {
            for n in ["1", "6", "14"] {
                assert!(pad(n).hidden);
                assert_eq!(pad(n).electrical, "no_connect");
            }
            alert("3");
            assert_eq!(pad("8").electrical, "power_in");
        }
        "CAP1206-x-AIA" => {
            alert("2");
            assert_eq!(pad("11").electrical, "power_in");
        }
        "CY8CMBR3002" => {
            alert("1");
            alert("8");
        }
        "CY8CMBR3108" => {
            assert_eq!(pad("5").name, "VDDIO");
            assert_eq!(pad("12").name, "CS2");
            assert!(component.field("Footprint").ends_with("EP1.7x1.7mm"));
            alert("16");
        }
        "CY8CMBR3106S" | "CY8CMBR3116" => {
            assert!(component.field("Footprint").ends_with("EP2.65x2.65mm"));
            alert("23");
        }
        "MPR121QR2" => {
            alert("1");
            assert_eq!(pad("12").name, "ELE4");
            assert_eq!(pad("19").name, "ELE11");
        }
        "PCA8886" | "PCF8883" => {
            // P-channel switches source current into a load connected to ground.
            let pairs: &[(&str, &str)] = if name == "PCA8886" {
                &[("14", "16"), ("10", "12")]
            } else {
                &[("6", "8")]
            };
            for &(out, reg) in pairs {
                assert_eq!(pad(out).electrical, "open_emitter");
                assert_eq!(pad(reg).electrical, "power_out");
            }
        }
        "CY8CMBR3102" | "CY8CMBR3110" => assert_eq!(pad("1").electrical, "bidirectional"),
        _ => panic!("missing touch controller check for {name}"),
    }
}

#[test]
fn kicad_touch_modes_survive_wiring_and_reload() -> Result<(), String> {
    super::check_functions(
        "Sensor_Touch",
        &[
            ("AT42QT1011-M", &[("6", "MODE", "input")]),
            ("AT42QT1012-T", &[("1", "~{OUT}", "output")]),
            (
                "AT42QT1040-M",
                &[
                    ("11", "DBG_CLK", "tri_state"),
                    ("12", "DBG_DATA", "tri_state"),
                ],
            ),
            (
                "AT42QT1060-M",
                &[("6", "OUT6", "output"), ("19", "IN0", "input")],
            ),
            (
                "AT42QT1070-M",
                &[
                    ("12", "OUT0", "open_collector"),
                    ("16", "OUT2", "open_collector"),
                ],
            ),
            (
                "AT42QT1070-S",
                &[
                    ("5", "OUT4", "open_collector"),
                    ("8", "OUT1", "open_collector"),
                ],
            ),
            (
                "AT42QT1110-M",
                &[("31", "SYNC", "input"), ("30", "DETECT6", "output")],
            ),
            ("CY8CMBR3102", &[("6", "GPO0/OD", "open_collector")]),
            (
                "CY8CMBR3106S",
                &[("14", "SLD20", "passive"), ("18", "SLD24", "passive")],
            ),
            (
                "CY8CMBR3108",
                &[("12", "AXRES", "input"), ("16", "BUZ", "output")],
            ),
            ("CY8CMBR3110", &[("14", "~{HI}", "open_collector")]),
            (
                "CY8CMBR3116",
                &[("9", "SH", "output"), ("23", "GPO7", "output")],
            ),
            (
                "MPR121QR2",
                &[("12", "GPIO0", "bidirectional"), ("19", "LED7", "output")],
            ),
        ],
    )
}
