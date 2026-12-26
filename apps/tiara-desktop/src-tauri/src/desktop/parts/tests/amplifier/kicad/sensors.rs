use tiara_parts::Component;

#[test]
fn kicad_sensors_keep_bus_roles_and_exposed_pad_wiring() -> Result<(), String> {
    super::check_libraries(
        [
            ("Sensor_Audio", 8),
            ("Sensor_Distance", 5),
            ("Sensor_Humidity", 15),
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
    let role = |number: &str, expected: &str| {
        let p = pad(number);
        assert_eq!(p.electrical, expected, "{name} pad {number}");
        if expected == "no_connect" {
            assert!(p.hidden, "{name} pad {number}");
        }
    };
    match name {
        // Digital microphones release the shared wire on the other channel.
        "ICS-43434" | "SPH0645LM4H" => role("6", "tri_state"),
        "IM69D120" | "IM69D130" | "SPH0641LU4H-1" => role("1", "tri_state"),
        "MP45DT02" => role("5", "tri_state"),
        "IM73A135V01" | "SPM0687LR5H-1" => {
            let negative = if name == "IM73A135V01" { "3" } else { "6" };
            role("1", "output");
            role(negative, "output");
            assert_eq!(pad("1").name, "OUT+");
            assert_eq!(pad(negative).name, "OUT-");
        }
        "TMF8820" | "TMF8821" | "TMF8828" => {
            for number in ["3", "10"] {
                role(number, "bidirectional");
            }
            role("4", "open_collector");
            assert_eq!(pad("4").shape, "inverted");
            assert_eq!(pad("9").shape, "line");
            assert_eq!(["1", "7", "12"].map(|n| pad(n).name.as_str()), ["VDD"; 3]);
            assert_eq!(["2", "8", "11"].map(|n| pad(n).name.as_str()), ["GND"; 3]);
        }
        "VL53L0CXV0DH1" | "VL53L1CXV0FY1" => {
            let footprint = if name == "VL53L0CXV0DH1" {
                "OptoDevice:ST_VL53L0X"
            } else {
                "Sensor_Distance:ST_VL53L1x"
            };
            assert_eq!(component.field("Footprint"), footprint);
            assert_eq!(pad("5").shape, "inverted");
            role("7", "open_collector");
            role("8", "no_connect");
        }
        "ENS210" => {
            role("2", "input");
            assert_eq!(pad("5").name, "VSS");
        }
        "GXHTC3" => {
            role("3", "bidirectional");
            role("7", "power_in");
            assert!(!pad("7").hidden);
            assert_ne!(pad("6").position_nm, pad("7").position_nm);
        }
        "HDC1080" | "HDC2080" => {
            role("6", "input");
            role("7", "no_connect");
            assert_eq!(pad("5").name, "VDD");
            if name == "HDC2080" {
                role("4", "output");
                assert_eq!(pad("4").name, "DRDY/INT");
            }
        }
        "SHTC1" | "SHTC3" => {
            role("2", "bidirectional");
            role("5", "passive");
            assert_eq!(pad("5").name, "VSS");
        }
        "SHT4x" => role("2", "input"),
        "Si7020-A20" | "Si7021-A20" => {
            role("6", "bidirectional");
            for n in ["3", "4", "7"] {
                role(n, "no_connect");
            }
            assert_eq!(pad("7").name, "TGND");
        }
        _ if name.starts_with("SHT3") => {
            role("4", "bidirectional");
            assert_eq!(pad("6").shape, "inverted");
            assert_eq!(pad("7").name, "R/VSS");
            assert_eq!(pad("9").name, "VSS");
        }
        _ => (),
    }
}
