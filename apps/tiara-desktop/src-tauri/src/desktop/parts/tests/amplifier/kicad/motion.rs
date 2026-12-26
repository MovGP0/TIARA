use tiara_parts::Component;

pub(super) fn bonds(name: &str) -> Option<&'static [&'static [&'static str]]> {
    Some(match name {
        "ADXL343" => &[&["2", "4", "5"]],
        "ADXL363" => &[&["12", "13", "16"]],
        "BMI088" => &[&["2", "4"]],
        "ICM-20602" => &[&["9", "10", "11", "12", "13", "15"]],
        "ICM-20948" => &[&["18", "20"]],
        "IIM-42652" | "IIS3DWB" | "ISM330DHCX" | "LSM6DS3" | "LSM6DSL" | "LSM6DSM" => {
            &[&["6", "7"]]
        }
        "KX022-1020" | "KX122-1042" | "KX222-1054" => &[&["8", "9"]],
        "KXTJ3-1057" => &[&["3", "11"], &["6", "8", "9"], &["7", "10"]],
        "LIS2HH12" | "LIS2DE12" => &[&["6", "7", "8"]],
        "LIS2DH" => &[&["9", "10", "11", "12", "13", "14"]],
        "LIS331HH" => &[&["5", "10", "12", "13", "16"], &["14", "15"]],
        "LIS3DH" => &[&["5", "10", "12"]],
        "LSM303C" => &[&["6", "8"]],
        "LSM303D" => &[&["5", "10", "12", "13", "16"]],
        "LSM303DLHC" => &[&["7", "10", "11"]],
        "LSM9DS1" => &[&["1", "3"], &["19", "20"], &["22", "23"]],
        "MMA8653FCR1" => &[&["6", "7", "9"]],
        "MPU-9150" => &[&["15", "17", "18"]],
        _ => return None,
    })
}

#[test]
fn kicad_motion_sensors_preserve_package_contacts_and_straps() -> Result<(), String> {
    super::check_libraries([("Sensor_Motion", 35)], check)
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
    let count = match name {
        "MMA8653FCR1" => 10,
        "KX022-1020" | "KX122-1042" | "KX222-1054" | "KXTJ3-1057" | "LIS2DE12" | "LIS2HH12"
        | "LSM303C" | "SC7A20" => 12,
        "ADXL343" | "BMI160" | "IIM-42652" | "IIS3DWB" | "ISM330DHCX" | "LIS2DH" | "LSM303DLHC"
        | "LSM6DS3" | "LSM6DSL" | "LSM6DSM" => 14,
        "ADXL363" | "BMI088" | "ICM-20602" | "IPS2200" | "L3GD20" | "LIS331HH" | "LIS3DH"
        | "LSM303D" => 16,
        "ICM-20948" | "LSM9DS1" | "MPU-6000" | "MPU-6050" | "MPU-9150" | "MPU-9250" => 24,
        "BMF055" | "BNO055" => 28,
        _ => panic!("missing package for {name}"),
    };
    assert_eq!(
        component.pins.iter().filter(|p| p.style == style).count(),
        count,
        "{name}"
    );
    for n in 1..=count {
        let p = pad(&n.to_string());
        if p.electrical == "no_connect" {
            assert!(p.hidden, "{name} pad {n}");
        }
    }
    let fp = component.field("Footprint");
    assert_eq!(
        fp.is_empty(),
        matches!(name, "KX122-1042" | "MPU-9150"),
        "{name}"
    );
    match name {
        "KX122-1042" => assert!(component.field("Description").contains("CHECK PART NUMBER")),
        "LSM303D" => assert!(fp.ends_with("LayoutBorder3x5y")),
        "BNO055" => {
            check_pin("7", "SWDIO", "bidirectional");
            check_pin("8", "SWCLK", "input");
            assert!(!pad("7").hidden && !pad("8").hidden);
        }
        "ICM-20602" => {
            check_pin("13", "GND", "power_in");
            assert!(!pad("13").hidden);
        }
        "IIM-42652" => {
            for n in ["2", "3", "10", "11"] {
                check_pin(n, "RES_GND", "passive");
                assert!(!pad(n).hidden);
            }
        }
        "IIS3DWB" => {
            for n in ["2", "3", "10", "11"] {
                check_pin(n, "RES", "passive");
                assert!(!pad(n).hidden);
            }
        }
        "LIS2DE12" => assert!(pad("12").functions.is_empty()),
        "MPU-6000" | "MPU-6050" | "MPU-9150" => {
            for n in ["19", "21", "22"] {
                check_pin(n, "RESV", "no_connect");
            }
        }
        "MPU-9250" => {
            check_pin("1", "RES_VDDIO", "power_in");
            check_pin("20", "RES_GND", "power_in");
        }
        "SC7A20" => {
            check_pin("4", "RES_GND", "passive");
            check_pin("11", "NC", "no_connect");
        }
        _ => {}
    }
}

#[test]
fn kicad_motion_bus_and_interrupt_choices_survive_placement() -> Result<(), String> {
    super::check_functions(
        "Sensor_Motion",
        &[
            (
                "ADXL363",
                &[("9", "SYNC", "input"), ("11", "EXT_CLK", "input")],
            ),
            (
                "BMF055",
                &[("7", "SWDIO", "bidirectional"), ("8", "SWCLK", "input")],
            ),
            ("BNO055", &[("19", "RX", "input"), ("20", "TX", "output")]),
            (
                "BMI088",
                &[
                    ("10", "SDO2", "output"),
                    ("15", "SDO1", "output"),
                    ("13", "INT4_OD", "open_collector"),
                ],
            ),
            (
                "IIM-42652",
                &[("9", "CLKIN", "input"), ("14", "AP_SDIO", "bidirectional")],
            ),
            (
                "ISM330DHCX",
                &[("2", "SDI_Aux", "input"), ("11", "SDO_Aux", "output")],
            ),
            ("IPS2200", &[("12", "B", "output"), ("14", "A", "output")]),
            ("LIS2DH", &[("3", "SA0", "input")]),
            ("LIS2HH12", &[("12", "INT1_OD", "open_collector")]),
            (
                "LSM6DSL",
                &[
                    ("2", "MSDA", "bidirectional"),
                    ("3", "MSCL", "output"),
                    ("9", "DEN", "input"),
                ],
            ),
            (
                "LSM9DS1",
                &[("5", "SDO_AG", "output"), ("6", "SDO_M", "output")],
            ),
            (
                "MPU-6000",
                &[
                    ("9", "SDO", "output"),
                    ("23", "SCLK", "input"),
                    ("24", "SDI", "input"),
                ],
            ),
        ],
    )
}
