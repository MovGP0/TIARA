use tiara_parts::Component;

// PAC package tables require grounding the inactive channel pads. EP remains
// separate because it has no internal connection to the circuit ground.
pub(super) fn bonds(name: &str) -> Option<&'static [&'static [&'static str]]> {
    Some(match name {
        "ATM90E26-YU" => &[&["2", "9"], &["6", "14"]],
        "INA260" => &[&["1", "2", "3"], &["6", "11"], &["14", "15", "16"]],
        "MCP39F521" => &[&["24", "27", "29"]],
        "PAC1931x-xJ6CX" | "PAC1941x-1x-J6CX" | "PAC1951x-1x-J6CX" => {
            &[&["A1", "B1", "B4", "C1", "D1", "D2", "D3"]]
        }
        "PAC1932x-xJ6CX" | "PAC1941x-2x-J6CX" | "PAC1951x-2x-J6CX" | "PAC1942x-1x-J6CX"
        | "PAC1952x-1x-J6CX" => &[&["B4", "C1", "D1", "D2", "D3"]],
        "PAC1933x-xJ6CX" | "PAC1943x-xJ6CX" | "PAC1953x-xJ6CX" => &[&["B4", "D2", "D3"]],
        "PAC1941x-1x-4MX" | "PAC1951x-1x-4MX" => &[&["3", "7", "8", "9", "10", "13", "14"]],
        "PAC1932x-xJQ" | "PAC1941x-2x-4MX" | "PAC1951x-2x-4MX" | "PAC1942x-1x-4MX"
        | "PAC1952x-1x-4MX" => &[&["3", "7", "8", "9", "10"]],
        "PAC1933x-xJQ" | "PAC1943x-x4MX" | "PAC1953x-x4MX" => &[&["3", "9", "10"]],
        _ => return None,
    })
}

#[test]
fn kicad_energy_monitors_keep_sense_polarity_and_package_connections() -> Result<(), String> {
    super::check_libraries([("Sensor_Energy", 46)], check)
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
    let disputed = matches!(name, "PAC1942x-2x-J6CX" | "PAC1952x-2x-J6CX");
    assert_eq!(fp.is_empty(), disputed, "{name}");
    assert_eq!(desc.contains("CHECK CH2"), disputed, "{name}");
    match name {
        "INA219AxD" | "INA219BxD" => {
            check_pin("8", "IN+", "input");
            check_pin("7", "IN-", "input");
            check_pin("3", "SDA", "bidirectional");
        }
        "INA219AxDCN" | "INA219BxDCN" => {
            check_pin("1", "IN+", "input");
            check_pin("2", "IN-", "input");
            check_pin("6", "SDA", "bidirectional");
        }
        "INA226" | "INA228" | "INA229" | "INA233" | "INA237" | "INA238" => {
            check_pin("10", "IN+", "input");
            check_pin("9", "IN-", "input");
            check_pin("8", "VBUS", "input");
            check_pin("3", "~{ALERT}", "open_collector");
            assert_eq!(desc.contains("PMBus"), name == "INA233");
            if name == "INA229" {
                check_pin("4", "MISO", "tri_state");
            } else {
                check_pin("4", "SDA", "bidirectional");
            }
        }
        "INA234AxYBJ" => {
            check_pin("A2", "IN+", "input");
            check_pin("B2", "IN-", "input");
            check_pin("C2", "GND", "power_in");
        }
        "INA260" => {
            check_pin("12", "VBUS", "input");
            check_pin("13", "NC", "passive");
            assert!(!pad("13").hidden);
        }
        "MCP39F521" => {
            for n in ["2", "3", "8", "9", "28"] {
                assert!(pad(n).hidden);
                assert_eq!(pad(n).electrical, "no_connect");
            }
            check_pin("23", "REFIN+/OUT", "bidirectional");
            assert!(desc.contains("24-bit"));
        }
        "ATM90E26-YU" => {
            check_pin("26", "SDO", "tri_state");
            check_pin("27", "SDI", "input");
            check_pin("9", "DGND", "passive");
        }
        "LTC4151xMS" => {
            check_pin("7", "SDA", "bidirectional");
            check_pin("8", "~{SHDN}", "input");
        }
        _ if name.starts_with("PAC") => check_pac(name, desc, check_pin),
        _ => panic!("missing checks for {name}"),
    }
}

fn check_pac(name: &str, desc: &str, check_pin: impl Fn(&str, &str, &str)) {
    let channels = name.as_bytes()[6] - b'0';
    let ball = name.ends_with("J6CX");
    let id = |qfn, wl| if ball { wl } else { qfn };
    check_pin(id("11", "A3"), "SENSE1+", "input");
    check_pin(id("12", "A2"), "SENSE1-", "input");
    check_pin(
        id("15", "B2"),
        if name.starts_with("PAC193") {
            "VDDIO"
        } else {
            "GPIO"
        },
        "input",
    );
    if !ball {
        check_pin("17", "EP", "passive");
    }
    assert!(desc.contains(if name.starts_with("PAC194") {
        "0 to 9 V"
    } else {
        "0 to 32 V"
    }));
    if name.contains("-2x-") {
        check_pin(id("13", "A1"), "VBUS1+", "input");
        check_pin(id("14", "B1"), "VBUS1-", "input");
        if channels == 2 {
            check_pin(id("7", "C1"), "VBUS2-", "input");
            check_pin(id("8", "D1"), "VBUS2+", "input");
            check_pin(id("9", "D2"), "SENSE2-", "input");
            check_pin(id("10", "D3"), "SENSE2+", "input");
        }
    } else {
        if channels >= 2 {
            check_pin(id("13", "A1"), "SENSE2+", "input");
            check_pin(id("14", "B1"), "SENSE2-", "input");
        }
        if channels >= 3 {
            check_pin(id("7", "C1"), "SENSE3-", "input");
            check_pin(id("8", "D1"), "SENSE3+", "input");
        }
        if channels == 4 {
            check_pin(id("9", "D2"), "SENSE4-", "input");
            check_pin(id("10", "D3"), "SENSE4+", "input");
        }
    }
}

#[test]
fn kicad_energy_alert_uart_and_reference_choices_survive_placement() -> Result<(), String> {
    super::check_functions(
        "Sensor_Energy",
        &[
            (
                "ATM90E26-YU",
                &[("26", "UTX", "output"), ("27", "URX", "input")],
            ),
            ("INA229", &[("3", "ALERT", "open_collector")]),
            ("INA233", &[("3", "ALERT", "open_collector")]),
            ("INA260", &[("7", "ALERT", "open_collector")]),
            (
                "MCP39F521",
                &[("6", "CLKIN", "input"), ("23", "REFOUT", "output")],
            ),
            ("PAC1934x-xJQ", &[("1", "~{ALERT}", "open_collector")]),
            (
                "PAC1941x-1x-J6CX",
                &[
                    ("C3", "GPIO1_IN", "input"),
                    ("B2", "GPIO2_OD", "open_collector"),
                ],
            ),
            (
                "PAC1954x-x4MX",
                &[
                    ("1", "GPIO1_OD", "open_collector"),
                    ("15", "~{ALERT2}", "open_collector"),
                ],
            ),
        ],
    )
}
