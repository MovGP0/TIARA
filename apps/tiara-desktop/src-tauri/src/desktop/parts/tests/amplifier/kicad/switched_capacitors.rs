use tiara_parts::Component;

const LIB: &str = "Regulator_SwitchedCapacitor";

pub(super) fn bonds(name: &str) -> Option<&'static [&'static [&'static str]]> {
    Some(match name {
        "LM2775DSG" => &[&["8", "9"]],
        "LM7705" => &[&["2", "5"]],
        "LTC3221EDC" | "LTC3221EDC-3.3" | "LTC3221EDC-5" => &[&["4", "7"]],
        _ => return None,
    })
}

#[test]
fn kicad_switched_capacitors_place_both_styles_with_package_pad_numbers() -> Result<(), String> {
    super::check_libraries([(LIB, 40)], check)
}

#[test]
fn kicad_switched_capacitors_select_split_supply_and_status_outputs() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            (
                "LM2665M6",
                &[
                    ("1", "SPLIT_OUT", "power_out"),
                    ("5", "SPLIT_IN", "power_in"),
                ],
            ),
            ("LTC1751", &[("1", "PGOOD", "open_collector")]),
        ],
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
    let check_pin = |n: &str, label: &str, role: &str| {
        let p = pad(n);
        assert_eq!(p.name, label, "{name} pad {n}");
        assert_eq!(p.electrical, role, "{name} pad {n}");
    };

    let description = component.field("Description");
    match name {
        "CAT3200" => check_pin("7", "FB", "input"),
        "CAT3200-5" => check_pin("1", "VOUT", "power_out"),
        "LM2665M6" => {
            check_pin("1", "V+", "power_in");
            check_pin("5", "OUT", "power_out");
        }
        "LM2775DSG" => check_pin("4", "OUTDIS", "input"),
        "LM2776" => check_pin("4", "EN", "input"),
        "LM27761" => {
            check_pin("3", "CPOUT", "power_out");
            check_pin("9", "GND", "power_in");
        }
        "LM27762" => {
            check_pin("1", "~{PGOOD}", "open_collector");
            check_pin("5", "CP", "power_out");
            check_pin("13", "GND", "power_in");
        }
        "LM7705" => check_pin("2", "VSS", "power_in"),
        "MAX1044" | "LTC1044" | "LTC660" => {
            check_pin("1", "BOOST", "input");
            assert!(!pad("1").hidden);
        }
        "ICL7660" | "LMC7660" => {
            check_pin("1", "NC", "no_connect");
            assert!(pad("1").hidden);
        }
        "LT1054" | "LT1054L" | "LT1054xSW" => {
            check_lt1054(component, name, style);
        }
        _ if name.starts_with("LTC1502") => check_pin("3", "C1-/~{SHDN}", "passive"),
        _ if name.starts_with("LTC1503") => check_pin("5", "~{SHDN}/SS", "input"),
        "LTC1751" => check_pin("1", "FB", "input"),
        "LTC3221EDC" => check_pin("3", "FB", "input"),
        "LTC1754" | "LTC3221EDC-3.3" | "LTC3221EDC-5" => check_pin("3", "~{SHDN}", "input"),
        "LTC3260xDE" | "LTC3260xMSE" => {
            check_pin("6", "VOUT", "power_out");
            check_pin(
                if name.ends_with("MSE") { "17" } else { "15" },
                "GND",
                "power_in",
            );
        }
        "RT9361AxE" => assert!(description.starts_with("5 V")),
        "RT9361BxE" => assert!(description.starts_with("4.5 V")),
        "TPS60151DRV" => check_pin("7", "EP", "passive"),
        _ if name.starts_with("TPS6040") => check_pin("1", "OUT", "power_out"),
        _ if name.starts_with("TPS6050") => {
            check_pin("1", "~{EN}", "input");
            check_pin("2", "PG", "open_collector");
            check_pin("10", "FB", "input");
            assert!(description.ends_with(if name == "TPS60500DGS" {
                "voltage divider, VSSOP-10"
            } else {
                "OUT, VSSOP-10"
            }));
        }
        _ => panic!("unreviewed charge pump {name}"),
    }
}

fn check_lt1054(component: &Component, name: &str, style: u16) {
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

    let description = component.field("Description");
    let wide = name == "LT1054xSW";
    let numbers = if wide {
        ["3", "4", "5", "6", "11", "12", "13", "14"]
    } else {
        ["1", "2", "3", "4", "5", "6", "7", "8"]
    };
    assert_eq!(
        component.pins.iter().filter(|p| p.style == style).count(),
        if wide { 16 } else { 8 }
    );
    for (n, (label, role)) in numbers.into_iter().zip([
        ("FB/~{SHDN}", "input"),
        ("CAP+", "passive"),
        ("GND", "power_in"),
        ("CAP-", "passive"),
        ("VOUT", "power_out"),
        ("VREF", "output"),
        ("OSC", "input"),
        ("V+", "power_in"),
    ]) {
        check_pin(n, label, role);
    }
    if wide {
        for n in ["1", "2", "7", "8", "9", "10", "15", "16"] {
            check_pin(n, "NC", "no_connect");
            assert!(pad(n).hidden);
        }
    }
    if name == "LT1054L" {
        assert!(description.contains("7 V input, 125 mA"));
    }
}
