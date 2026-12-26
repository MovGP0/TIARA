use tiara_parts::Component;

#[test]
fn kicad_analog_converters_keep_pin_roles_in_both_styles() -> Result<(), String> {
    super::check_libraries([("Analog", 22)], check)
}

#[test]
fn kicad_analog_configurable_channels_keep_selected_functions() -> Result<(), String> {
    super::check_functions(
        "Analog",
        &[
            (
                "AD5593R",
                &[
                    ("4", "ADC0", "input"),
                    ("5", "DAC1", "output"),
                    ("6", "DIN2", "input"),
                    ("7", "DOUT3", "output"),
                    ("8", "REFIN", "input"),
                    ("10", "OD4", "open_collector"),
                    ("11", "ADC5", "input"),
                    ("12", "DAC6", "output"),
                    ("13", "OD7", "open_collector"),
                ],
            ),
            ("AD5593R", &[("8", "REFOUT", "output")]),
            ("PGA112", &[("3", "VCAL", "input")]),
            ("PGA113", &[("3", "CH0", "input")]),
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
        "AD5593R" => {
            check_pin("8", "VREF", "bidirectional");
            check_pin("15", "SDA", "bidirectional");
            check_ad5593r_channels(component, style);
        }
        "AD630ARZ" => {
            for n in ["1", "14", "15", "16", "17"] {
                assert_eq!(pad(n).electrical, "passive", "{name} resistor tap {n}");
            }
            check_pin("7", "B/~{A}", "open_collector");
        }
        "AD637xQ" | "AD637xRZ" => {
            check_pin("5", "CS", "input");
            check_pin("7", "dB_OUT", "output");
            check_pin(
                if name.ends_with('Q') { "9" } else { "11" },
                "RMS_OUT",
                "tri_state",
            );
        }
        "AD654JN" | "AD654JR" => {
            check_pin("1", "FOUT", "open_collector");
            check_pin("2", "LCOM", "power_in");
            check_pin("3", "RT", "passive");
        }
        "LF398H" | "LF398_DIP8" | "LF398_SOIC8" | "LF398_SOIC14" => {
            let [plus, minus, out, reference, logic] = if name.ends_with("14") {
                ["12", "3", "7", "10", "11"]
            } else {
                ["1", "4", "5", "7", "8"]
            };
            check_pin(plus, "V+", "power_in");
            check_pin(minus, "V-", "power_in");
            check_pin(out, "OUT", "output");
            check_pin(reference, "LREF", "input");
            check_pin(logic, "S/~{H}", "input");
        }
        "LM231N" | "LM331N" => {
            check_pin("2", "IREF", "input");
            check_pin("3", "FOUT", "open_collector");
        }
        "LTC1966" | "LTC1967" | "LTC1968" => {
            if name == "LTC1966" {
                check_pin("4", "VSS", "power_in");
            } else {
                check_pin("4", "NC", "no_connect");
            }
            check_pin("8", "~{ENABLE}", "input");
        }
        "MLX90314xDF" => check_pin("14", "CMN", "passive"),
        "MLX90320xFR" => {
            check_pin("8", "TESTOUT", "output");
            check_pin("10", "TESTIN2", "input");
            check_pin("12", "OUT", "bidirectional");
        }
        "MPY634KP" | "MPY634KU" => check_pin(
            if name.ends_with('P') { "12" } else { "14" },
            "VO",
            "output",
        ),
        "PGA112" | "PGA113" => {
            check_pin("2", "CH1", "input");
            check_pin("3", "VCAL/CH0", "input");
            assert!(description.contains(if name == "PGA112" {
                "128 V/V"
            } else {
                "200 V/V"
            }));
        }
        "PGA281AxPW" => {
            check_pin("2", "EF", "output");
            assert!(description.contains("active-high"));
            assert!(description.contains("1.375"));
        }
        _ => panic!("unreviewed Analog symbol {name}"),
    }
}

fn check_ad5593r_channels(component: &Component, style: u16) {
    for (index, n) in ["4", "5", "6", "7", "10", "11", "12", "13"]
        .into_iter()
        .enumerate()
    {
        let pin = component
            .pins
            .iter()
            .find(|p| p.number == n && p.style == style)
            .unwrap_or_else(|| panic!("AD5593R pad {n}"));
        assert_eq!(pin.functions.len(), 6);
        assert_eq!(pin.functions[0].name, format!("IO{index}"));
        for (prefix, role) in [
            ("ADC", "input"),
            ("DAC", "output"),
            ("DIN", "input"),
            ("DOUT", "output"),
            ("OD", "open_collector"),
        ] {
            let label = format!("{prefix}{index}");
            assert!(
                pin.functions
                    .iter()
                    .any(|f| f.name == label && f.electrical == role),
                "AD5593R pad {n} missing {label}"
            );
        }
    }
}
