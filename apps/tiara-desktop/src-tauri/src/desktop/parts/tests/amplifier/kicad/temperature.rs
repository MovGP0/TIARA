use tiara_parts::Component;

pub(super) fn bonds(name: &str) -> Option<&'static [&'static [&'static str]]> {
    Some(match name {
        "MAX31865xAP" => &[&["13", "19"]],
        "MAX31865xTP" => &[&["10", "16", "21"]],
        "MAX6654" => &[&["7", "8"]],
        "MCP96xx01x-x-MX" => &[&["1", "3", "5", "10", "13", "17", "18", "21"]],
        "TMP20AIDCK" => &[&["2", "5"]],
        "TMP20AIDRL" => &[&["2", "6"]],
        "TMP464xxRGT" | "TMP468xxRGT" => &[&["8", "17"]],
        _ => return None,
    })
}

#[test]
fn kicad_temperature_sensors_keep_package_wiring_and_alert_roles() -> Result<(), String> {
    super::check_libraries([("Sensor_Temperature", 120)], check)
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
        "DS1621" | "DS1621S" | "DS1621V" => {
            check_pin("1", "SDA", "bidirectional");
            check_pin("2", "SCL", "input");
            check_pin("3", "TOUT", "output");
            assert!(!component.field("Description").contains("1-Wire"));
        }
        "DS18B20Z" | "DS18S20Z" | "DS1822Z" => {
            check_pin("3", "VDD", "power_in");
            check_pin("4", "DQ", "bidirectional");
            check_pin("5", "GND", "power_in");
        }
        "DS18B20U" => check_pin("1", "DQ", "bidirectional"),
        "DS18B20-PAR" | "DS18S20-PAR" | "DS1822-PAR" | "MAX31820PAR" => {
            check_pin("3", "NC", "no_connect");
        }
        "KTY82" => check_pin("3", "NC", "no_connect"),
        "KTY83" | "KTY84" | "KTY85" => {
            check_pin("1", "K", "passive");
            check_pin("2", "A", "passive");
        }
        "LMT01DQX" | "LMT01LPG" => {
            let (vp, vn) = if name == "LMT01DQX" {
                ("1", "2")
            } else {
                ("2", "1")
            };
            check_pin(vp, "VP", "power_in");
            check_pin(vn, "VN", "passive");
        }
        "MAX31856" => check_pin("2", "BIAS", "output"),
        "MAX31865xAP" | "MAX31865xTP" => {
            let (bias, ret) = if name == "MAX31865xAP" {
                ("4", "12")
            } else {
                ("1", "9")
            };
            check_pin(bias, "BIAS", "output");
            check_pin(ret, "FORCE-", "passive");
        }
        "MCP9808_MSOP" | "MCP9808_DFN" => {
            check_pin("3", "ALERT", "open_collector");
            assert!(component.field("Datasheet").contains("MCP9808"));
        }
        "TMP116xxDRV" | "TMP117xxDRV" => {
            check_pin("7", "EP", "passive");
            assert!(!pad("7").hidden);
        }
        "TMP117xxYBG" | "TMP119AIYBGR" => check_pin("C2", "ALERT", "open_collector"),
        "TMP1826DGK" => {
            for (n, io) in [("5", "IO3"), ("6", "IO0"), ("7", "IO1"), ("8", "IO2")] {
                check_pin(n, io, "bidirectional");
            }
        }
        "TMP36xS" => {
            for n in ["2", "3", "6", "7"] {
                check_pin(n, "NC", "no_connect");
            }
        }
        _ if name.starts_with("Si705") => {
            for n in ["3", "4"] {
                check_pin(n, "DNC", "passive");
                assert!(!pad(n).hidden);
            }
            check_pin("7", "EP", "no_connect");
            assert!(component.field("Footprint").is_empty());
        }
        _ => {}
    }
}
