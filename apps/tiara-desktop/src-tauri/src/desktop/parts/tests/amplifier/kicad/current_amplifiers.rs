use tiara_parts::Component;

// Only group pads that must share a net. The INA240 and INA28x
// reserved pads can float, while INA241 pad 4 requires ground.
pub(super) fn bonds(name: &str) -> Option<&'static [&'static [&'static str]]> {
    Some(match name {
        "AD8218xCP" => &[&["4", "9"]],
        "BQ500100DCK" => &[&["1", "2"]],
        "INA253" => &[&["1", "2", "3"], &["6", "15"], &["18", "19", "20"]],
        "LTC6102xDD" | "LTC6102HVxDD" => &[&["3", "5", "9"]],
        "LTC6102xDD-1" => &[&["5", "9"]],
        "LTC6102xMS8" | "LTC6102HVxMS8" => &[&["3", "5"]],
        _ if name.starts_with("INA241") => &[&["2", "4"]],
        _ => return None,
    })
}

#[test]
fn kicad_current_amplifiers_keep_sense_polarity_and_variant_pad_roles() -> Result<(), String> {
    super::check_libraries([("Amplifier_Current", 152)], check)
}

fn check(component: &Component, name: &str, style: u16) {
    let pad = |number: &str| {
        component
            .pins
            .iter()
            .find(|p| p.number == number && p.style == style)
            .unwrap_or_else(|| panic!("{name} pad {number}"))
    };
    let check_pin = |n: &str, label: &str, role: &str| {
        let p = pad(n);
        assert_eq!(p.name, label, "{name} pad {n}");
        assert_eq!(p.electrical, role, "{name} pad {n}");
    };

    match name {
        "AD8209" => {
            check_pin("6", "NC", "no_connect");
            check_pin("7", "VS", "power_in");
            assert!(component.field("Footprint").contains("MSOP-8"));
        }
        "AD8212" => check_pin("6", "ALPHA", "input"),
        "AD8213" => {
            assert_eq!(pad("7").unit, 1);
            assert_eq!(pad("4").unit, 2);
            check_pin("1", "IN2-", "input");
            check_pin("9", "IN1+", "input");
        }
        "INA253" => {
            for n in ["7", "14"] {
                check_pin(n, "DNC", "no_connect");
            }
            check_pin("15", "GND", "passive");
            check_pin("4", "SH-", "passive");
            check_pin("17", "SH+", "passive");
        }
        "INA2180AxxDSG" => {
            check_pin("9", "EP", "passive");
            assert_eq!(pad("9").unit, 3);
            assert!(!pad("9").hidden);
        }
        "LMP8640" => check_pin("5", "NC", "no_connect"),
        "LT6106" => {
            check_pin("1", "IOUT", "output");
            check_pin("3", "IN-", "input");
            check_pin("4", "IN+", "input");
        }
        "ZXCT1009F" | "ZXCT1109" | "ZXCT1107" => {
            let (pos, neg) = if name == "ZXCT1107" {
                ("1", "2")
            } else {
                ("2", "1")
            };
            check_pin(pos, "IN+", "input");
            check_pin(neg, "IN-", "input");
            check_pin("3", "IOUT", "output");
        }
        "ZXCT1010" | "ZXCT1110" => {
            check_pin("4", "IN+", "input");
            check_pin("5", "IN-", "input");
        }
        _ if name.starts_with("MAX408") => check_pin("5", "OUT", "output"),
        _ if name.starts_with("INA20") => check_pin("6", "CMPOUT", "open_collector"),
        _ if name.starts_with("INA241") => {
            check_pin("4", "GND", "passive");
            assert!(pad("4").hidden);
        }
        _ if name.starts_with("INA240")
            || matches!(name, "INA282" | "INA283" | "INA284" | "INA285" | "INA286") =>
        {
            let n = if name.ends_with("PW") { "1" } else { "4" };
            check_pin(n, "NC", "passive");
            assert!(!pad(n).hidden);
            if n == "4" {
                check_pin("6", "VS", "power_in");
            }
        }
        _ if name.starts_with("INA280")
            || name.starts_with("INA290")
            || name.starts_with("INA293B") =>
        {
            check_pin("3", "VS", "power_in");
            check_pin("4", "IN+", "input");
            check_pin("5", "IN-", "input");
        }
        _ if name.starts_with("INA281A") || name.starts_with("INA293A") => {
            check_pin("3", "IN+", "input");
            check_pin("4", "IN-", "input");
            check_pin("5", "VS", "power_in");
        }
        _ => {}
    }
}
