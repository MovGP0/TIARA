use tiara_parts::Component;

#[test]
fn kicad_drivers_fiber_optics_and_gas_sensors_keep_package_wiring() -> Result<(), String> {
    super::check_libraries(
        [("Driver", 10), ("Sensor_Gas", 15), ("Fiber_Optic", 2)],
        check,
    )
}

fn unused_pads(name: &str) -> &'static [&'static str] {
    match name {
        "AFBR-1624Z" => &["2"],
        "MAX4820xUP" | "CCS811" => &["8"],
        "3SP-H2S-50_110-304" => &["2", "3", "4", "7", "8", "9"],
        "GM-402B" => &["2", "4", "6", "8"],
        "MiCS-5524" => &["A", "B", "E", "H", "J", "K"],
        "SCD40-D-R2" | "SCD41-D-R2" => &[
            "1", "2", "3", "4", "5", "8", "11", "12", "13", "14", "15", "16", "17", "18",
        ],
        _ => &[],
    }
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
    for n in unused_pads(name) {
        role(n, "no_connect");
    }
    if matches!(name, "DRV8860_PWPR" | "TPL9201_TSSOP") {
        assert!(component.field("Footprint").is_empty());
    }
    match name {
        "DRV2510-Q1" => {
            role("14", "open_collector");
            assert_eq!(pad("14").shape, "inverted");
        }
        "DRV2605LDGS" => {
            role("6", "passive");
            assert_eq!(pad("6").name, "VDD/NC");
        }
        "DRV8860" | "DRV8860_PWPR" => {
            assert_eq!(pad("4").shape, "clock");
            for n in ["6", "7", "9", "10", "11", "12", "13", "14", "15", "16"] {
                role(n, "open_collector");
            }
            if name == "DRV8860_PWPR" {
                role("17", "power_in");
                assert_eq!(pad("17").shape, "line");
            }
        }
        "MAX1968xUI" | "MAX1969xUI" => {
            assert_eq!(pad("6").name, "LX2");
            assert_eq!(pad("19").name, "LX1");
            assert_eq!(pad("17").shape, "inverted");
        }
        "MAX4820xUP" => {
            role("7", "output");
        }
        "MAX4821xUP" => {
            role("8", "input");
            assert_eq!(pad("8").name, "A2");
        }
        "TPL9201_TSSOP" => {
            role("14", "bidirectional");
            assert_eq!(pad("14").shape, "inverted");
            role("18", "power_out");
        }
        "TUSS4470" => {
            role("6", "tri_state");
            role("18", "bidirectional");
        }
        "AFBR-1624Z" => {
            role("4", "input");
        }
        "AFBR-2624Z" => {
            role("4", "passive");
            assert_eq!(pad("4").name, "GND");
            assert!(!pad("4").hidden);
        }
        "CCS811" => {
            role("10", "bidirectional");
            assert_ne!(pad("4").position_nm, pad("5").position_nm);
        }
        "LuminOX_LOX-O2" => {
            role("3", "output");
            role("4", "input");
        }
        "MQ-6" => {
            for n in ["2", "5"] {
                role(n, "passive");
                assert_eq!(pad(n).name, "H");
            }
        }
        "SCD40-D-R2" | "SCD41-D-R2" => {
            assert_eq!(pad("19").name, "VDD");
        }
        "TGS-5141" => assert_eq!(["1", "2"].map(|n| pad(n).name.as_str()), ["WE", "CE"]),
        _ if name.starts_with("004-0-") => {
            role("3", "open_collector");
            role("9", "power_out");
        }
        _ => (),
    }
}
