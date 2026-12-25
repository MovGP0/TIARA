use super::{Drawing, Geometry};

pub(super) fn check(body: &Drawing, name: &str) {
    let check_pin = pin_check(body, name);
    match name {
        "4008" | "7483" | "74LS83" | "74LS283" => {
            // The 83A and 283 add the same operands but put power and carry on different pads.
            let (cin, cout, positive, negative, sums) = match name {
                "4008" => ("9", "14", "16", "8", ["10", "11", "12", "13"]),
                "74LS283" => ("7", "9", "16", "8", ["4", "1", "13", "10"]),
                _ => ("13", "14", "5", "12", ["9", "6", "2", "15"]),
            };
            let cmos = name == "4008";
            check_pin(
                positive,
                if cmos { "VDD" } else { "VCC" },
                "power_in",
                false,
                "",
            );
            check_pin(
                negative,
                if cmos { "VSS" } else { "GND" },
                "power_in",
                false,
                "",
            );
            check_pin(cin, if cmos { "Cin" } else { "C0" }, "input", false, "CI");
            check_pin(
                cout,
                if cmos { "Cout" } else { "C4" },
                "output",
                false,
                "CO",
            );
            for (bit, pad) in sums.into_iter().enumerate() {
                check_pin(
                    pad,
                    &format!("S{}", bit + 1),
                    "output",
                    false,
                    &bit.to_string(),
                );
            }
        }
        "74LS280" => {
            for (pad, signal) in [("5", "EVEN"), ("6", "ODD")] {
                check_pin(pad, signal, "output", false, signal);
            }
        }
        "4585" | "7485" | "74LS85" | "74HC85" | "74HCT85" => {
            let (inputs, outputs) = if name == "4585" {
                (["5", "6", "4"], ["12", "3", "13"])
            } else {
                (["2", "3", "4"], ["7", "6", "5"])
            };
            let right = name.starts_with("74L") || name.starts_with("74H");
            for ((input, output), relation) in inputs.into_iter().zip(outputs).zip(["<", "=", ">"])
            {
                let (from, to) = if right { ("IN ", "OUT ") } else { ("", "") };
                check_pin(
                    input,
                    &format!("IA{relation}B"),
                    "input",
                    false,
                    &format!("{from}P{relation}Q"),
                );
                check_pin(
                    output,
                    &format!("A{relation}B"),
                    "output",
                    false,
                    &format!("{to}P{relation}Q"),
                );
            }
        }
        "74LS682" | "74LS683" | "74LS684" | "74LS685" | "74LS686" | "74LS687" | "74LS688"
        | "74LS689" | "74HC688" | "74HCT688" => {
            let drive = if matches!(name, "74LS683" | "74LS685" | "74LS687" | "74LS689") {
                "open_collector"
            } else {
                "output"
            };
            match name {
                "74LS686" | "74LS687" => {
                    check_pin("2", "G1", "input", true, "G1");
                    check_pin("23", "G2", "input", true, "G2");
                    check_pin("22", "P=Q", drive, true, "1P=Q");
                    check_pin("1", "P>Q", drive, true, "2P>Q");
                }
                "74LS688" | "74LS689" | "74HC688" | "74HCT688" => {
                    let hc = name.starts_with("74H");
                    check_pin("1", if hc { "E" } else { "G" }, "input", true, "G1");
                    check_pin("19", if hc { "Y" } else { "P=Q" }, drive, true, "1P=Q");
                }
                _ => {
                    check_pin("1", "P>Q", drive, true, "P>Q");
                    check_pin("19", "P=Q", drive, true, "P=Q");
                }
            }
        }
        _ => {}
    }
}

fn pin_check<'a>(body: &'a Drawing, name: &'a str) -> impl Fn(&str, &str, &str, bool, &str) + 'a {
    move |pad: &str, signal: &str, role: &str, inverted: bool, label: &str| {
        let pin = body
            .terminal(pad)
            .unwrap_or_else(|| panic!("{name} pin {pad}"));
        assert_eq!(pin.name, signal, "{name} pad {pad}");
        assert_eq!(pin.electrical, role, "{name} pad {pad}");
        assert_eq!(pin.shape, if inverted { "inverted" } else { "line" });
        if body.style_name == "IEC 60617" && !label.is_empty() {
            assert!(
                body.artwork.graphics.iter().any(|g| match &g.geometry {
                    Geometry::Text { label: text } =>
                        text.value == label
                            && text.at[1] == pin.position_nm[1]
                            && text.at[0].signum() == pin.position_nm[0].signum(),
                    _ => false,
                }),
                "{name} pad {pad} missing {label}"
            );
        }
    }
}
