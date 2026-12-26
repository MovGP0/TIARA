use tiara_parts::Component;

pub(super) fn bonds(name: &str) -> Option<&'static [&'static [&'static str]]> {
    Some(match name {
        "ADE7953xCP" => &[&["7", "8"]],
        "MAX30102" => &[&["9", "10"]],
        "LPS22DF" => &[&["3", "9"]],
        "LPS25HB" | "LPS22HB" | "LPS22HH" | "WSEN-PADS_2511020213301" => &[&["3", "8", "9"]],
        "MS5525DSO" => &[&["1", "3"], &["2", "4"], &["11", "13"], &["12", "14"]],
        "MS5607-02BA" | "MS5611-01BA" => &[&["4", "5"]],
        _ => return None,
    })
}

#[test]
fn kicad_sensor_packages_keep_pad_roles_in_both_drawings() -> Result<(), String> {
    super::check_libraries(
        [
            ("Sensor", 16),
            ("Sensor_Voltage", 1),
            ("Sensor_Pressure", 27),
        ],
        check,
    )
}

fn check(component: &Component, name: &str, style: u16) {
    let pad = |number: &str| {
        component
            .pins
            .iter()
            .find(|p| p.number == number && p.style == style)
            .unwrap_or_else(|| panic!("{name} pad {number}"))
    };
    let unused = |n: &str| {
        assert!(pad(n).hidden, "{name} pad {n}");
        assert_eq!(pad(n).electrical, "no_connect", "{name} pad {n}");
    };
    match name {
        "AS3935" => {
            unused("14");
            assert_eq!(pad("10").electrical, "output");
            assert_eq!(pad("11").electrical, "input");
            assert_eq!(pad("12").electrical, "tri_state");
            assert_eq!(pad("17").electrical, "power_in");
        }
        "SHT1x" => {
            for n in ["5", "6", "7", "8"] {
                unused(n);
            }
        }
        "AM2302" | "DHT11" | "CHT11" => {
            unused("3");
            assert!(!pad("4").hidden);
            assert_eq!(pad("4").name, "GND");
            assert_eq!(pad("4").electrical, "power_in");
        }
        "ADE7758" => {
            assert_eq!(pad("13").electrical, "input");
            assert_eq!(pad("24").electrical, "tri_state");
        }
        "ADE7763xRS" => assert_eq!(pad("19").electrical, "tri_state"),
        "ADE7953xCP" => assert_eq!(pad("29").electrical, "power_in"),
        "APDS-9960" | "MAX30102" | "RPR-0521RS" => {
            let n = match name {
                "APDS-9960" => "2",
                "MAX30102" => "13",
                _ => "7",
            };
            assert_eq!(pad(n).electrical, "open_collector");
            assert_eq!(pad(n).shape, "inverted");
        }
        "LV25-P" => {
            assert_eq!(pad("1").name, "+HT");
            assert_eq!(pad("3").name, "-HT");
            assert_eq!(pad("4").electrical, "output");
        }
        "ABPxxxxxxxxxA" => {
            unused("2");
            assert_eq!(pad("3").electrical, "output");
            assert_eq!(pad("6").electrical, "power_in");
        }
        "ABPxxxxxxxxx0" | "ABPxxxxxxxxxS" => {
            assert_eq!(pad("2").electrical, "power_in");
            assert_eq!(
                pad("5").electrical,
                if name.ends_with('S') {
                    "tri_state"
                } else {
                    "bidirectional"
                }
            );
            assert_eq!(pad("6").electrical, "input");
        }
        "MPL3115A2" => assert_eq!(pad("7").name, "SDA"),
        "MS5525DSO" => assert_eq!(pad("6").electrical, "bidirectional"),
        "MS5837-xxBA" | "XGZP6899D" => assert_eq!(pad("3").electrical, "input"),
        "XGZP6897D" => assert_eq!(pad("7").electrical, "input"),
        _ => {}
    }
}

#[test]
fn kicad_sensor_pin_selections_survive_wiring_and_reload() -> Result<(), String> {
    super::check_functions(
        "Sensor",
        &[
            (
                "AS3935",
                &[("6", "VREG_OUT", "power_out"), ("13", "MOSI", "input")],
            ),
            (
                "ADE7953xCP",
                &[("26", "TX", "output"), ("27", "RX", "input")],
            ),
            (
                "BME280",
                &[("5", "ADDR", "input"), ("3", "SDA", "bidirectional")],
            ),
            (
                "BME680",
                &[("5", "SPI_SDO", "tri_state"), ("3", "SDI", "input")],
            ),
            (
                "LTC2990",
                &[("1", "D1+", "bidirectional"), ("2", "D1-", "input")],
            ),
        ],
    )?;
    super::check_functions(
        "Sensor_Pressure",
        &[
            ("BMP280", &[("3", "SDIO", "bidirectional")]),
            (
                "LPS22HH",
                &[("4", "SDI/SDO", "bidirectional"), ("5", "SA0", "input")],
            ),
            ("MPL3115A2", &[("5", "INT2/OD", "open_collector")]),
            ("MS5525DSO", &[("6", "SDI", "input")]),
            ("MS5611-01BA", &[("7", "SDA", "bidirectional")]),
        ],
    )
}
