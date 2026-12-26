use tiara_parts::Component;

pub(super) fn bonds(name: &str) -> Option<&'static [&'static [&'static str]]> {
    Some(match name {
        "BMM150" => &[&["C5", "E1", "E3"]],
        "IST8308" | "IST8310" | "MMC5883MA" => &[&["9", "11"]],
        "LIS2MDL" => &[&["6", "8"]],
        "LIS3MDL" => &[&["2", "3", "12"]],
        "MLX90395xLW" => &[&["4", "8", "9", "10", "13", "14", "16", "17"]],
        _ => return None,
    })
}

#[test]
fn kicad_magnetic_sensors_keep_outputs_and_package_connections() -> Result<(), String> {
    super::check_libraries([("Sensor_Magnetic", 76)], check)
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
    let fp = component.field("Footprint");
    let desc = component.field("Description");
    assert_eq!(
        fp.is_empty(),
        matches!(name, "AH1806-P" | "AH1806-W"),
        "{name}"
    );
    assert_eq!(desc.contains("CHECK PINS"), name == "AH1806-W", "{name}");
    match name {
        "AH1806-P" => check_pin("3", "OUT", "open_collector"),
        "AH1806-Z" => {
            check_pin("5", "OUT", "open_collector");
            check_pin("2", "GND", "power_in");
        }
        "SM351LT" | "SM353LT" => check_pin("2", "OUT", "output"),
        "AS5048A" | "AS5048B" => {
            check_pin("5", "TEST", "passive");
            for n in ["6", "7", "8", "9", "10"] {
                assert!(pad(n).hidden);
                check_pin(n, "NC", "no_connect");
            }
            if name == "AS5048B" {
                check_pin("3", "A2", "input");
                check_pin("4", "A1", "input");
            } else {
                check_pin("3", "MISO", "tri_state");
            }
        }
        "AS5050A" | "AS5055A" => check_pin("17", "EP", "no_connect"),
        "Si7210-B-xx-IM2" => {
            for n in ["3", "7"] {
                assert!(pad(n).hidden);
                check_pin(n, "NC", "no_connect");
            }
            for n in ["1", "5"] {
                check_pin(n, "GND", "power_in");
            }
        }
        "MMC5633NJL" => check_pin("A1", "VSA", "power_in"),
        "MT6701QT" => {
            check_pin("17", "EP", "passive");
            assert!(!pad("17").hidden);
        }
        "MT6816CT" => check_pin("3", "PWM", "output"),
        _ if name.starts_with("DRV50") => {
            let (out, gnd) = if name.contains("DBZ") {
                ("2", "3")
            } else {
                ("3", "2")
            };
            let switch = name.starts_with("DRV5033");
            check_pin(out, "OUT", if switch { "open_collector" } else { "output" });
            check_pin(gnd, "GND", "power_in");
            assert_eq!(desc.contains("pull-up"), switch);
        }
        _ if name.starts_with("TMAG511") => {
            let (a, b) = match &name[..9] {
                "TMAG5110A" => ("X", "Y"),
                "TMAG5110B" => ("Z", "X"),
                "TMAG5110C" => ("Z", "Y"),
                _ => ("SPEED", "DIR"),
            };
            check_pin("4", a, "open_collector");
            check_pin("5", b, "open_collector");
        }
        _ => {}
    }
}

#[test]
fn kicad_magnetic_serial_and_output_choices_survive_placement() -> Result<(), String> {
    super::check_functions(
        "Sensor_Magnetic",
        &[
            (
                "MT6816CT",
                &[
                    ("6", "MISO", "output"),
                    ("5", "U", "output"),
                    ("7", "W", "output"),
                ],
            ),
            (
                "MT6701CT",
                &[("3", "PWM", "output"), ("6", "SDA", "bidirectional")],
            ),
            ("AS5047D", &[("8", "PWM", "output")]),
            (
                "BMM150",
                &[
                    ("A5", "ADDR1", "input"),
                    ("B4", "SDA", "bidirectional"),
                    ("C1", "ADDR0", "input"),
                ],
            ),
            (
                "LIS3MDL",
                &[("9", "SDO", "output"), ("11", "SDIO", "bidirectional")],
            ),
            ("TMAG5170-Q1", &[("8", "TRIGGER", "input")]),
            (
                "TMAG5111C4xxDBV",
                &[
                    ("4", "OUT1", "open_collector"),
                    ("5", "OUT2", "open_collector"),
                ],
            ),
        ],
    )
}
