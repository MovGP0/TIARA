use super::{Drawing, Geometry};

// Pad order within each row follows the manufacturer's truth table, least significant
// address bit first. Check the actual IEC labels next to the saved terminals.
fn row(body: &Drawing, pads: &[&str]) {
    for (index, pad) in pads.iter().enumerate() {
        let pin = body
            .terminal(pad)
            .unwrap_or_else(|| panic!("missing input {pad}"));
        assert_eq!(pin.electrical, "input");
        assert_eq!(pin.shape, "line");
        if body.style_name == "IEC 60617" {
            let number = index.to_string();
            assert!(
                body.artwork.graphics.iter().any(|g| match &g.geometry {
                    Geometry::Text { label } =>
                        label.value == number
                            && label.at[1] == pin.position_nm[1]
                            && label.at[0] < 0,
                    _ => false,
                }),
                "pad {pad} missing {number}"
            );
        }
    }
}

pub(super) fn check(body: &Drawing, name: &str, unit: u16) {
    let pin = |pad: &str| {
        body.terminal(pad)
            .unwrap_or_else(|| panic!("{name} pin {pad}"))
    };
    let enable = |pad: &str| {
        assert_eq!(pin(pad).electrical, "input");
        assert_eq!(pin(pad).shape, "inverted");
    };
    let output = |pad: &str, inverted: bool, three_state: bool| {
        assert_eq!(
            pin(pad).electrical,
            if three_state { "tri_state" } else { "output" }
        );
        assert_eq!(pin(pad).shape, if inverted { "inverted" } else { "line" });
    };
    match name {
        "4019" => {
            for (pad, gate) in [("9", "Ka"), ("14", "Kb")] {
                assert_eq!(pin(pad).name, gate);
                assert_eq!(pin(pad).shape, "line");
            }
            for (i, (a, b, y)) in [
                ("6", "7", "10"),
                ("4", "5", "11"),
                ("2", "3", "12"),
                ("15", "1", "13"),
            ]
            .into_iter()
            .enumerate()
            {
                let channel = i + 1;
                assert_eq!(pin(a).name, format!("A{channel}"));
                assert_eq!(pin(b).name, format!("B{channel}"));
                assert_eq!(pin(y).name, format!("D{channel}"));
                output(y, false, false);
            }
        }
        "4512" => {
            assert_eq!(pin("10").name, "INH");
            assert_eq!(pin("10").shape, "line");
            assert_eq!(pin("15").name, "DIS");
            // High disables the driver. The IEC drawing shows the equivalent low enable.
            assert_eq!(
                pin("15").shape == "inverted",
                body.style_name == "IEC 60617"
            );
            row(body, &["11", "12", "13"]);
            row(body, &["1", "2", "3", "4", "5", "6", "7", "9"]);
            output("14", false, true);
        }
        "74LS152" => {
            row(body, &["10", "9", "8"]);
            row(body, &["5", "4", "3", "2", "1", "13", "12", "11"]);
            output("6", true, false);
        }
        "74151" | "74LS151" | "74251" | "74LS251" => {
            enable("7");
            row(body, &["11", "10", "9"]);
            row(body, &["4", "3", "2", "1", "15", "14", "13", "12"]);
            output("5", false, name.ends_with("251"));
            output("6", true, name.ends_with("251"));
        }
        "4539" | "74153" | "74LS153" | "74253" | "74LS253" | "74LS352" | "74LS353" => {
            row(body, &["14", "2"]);
            let inverted = matches!(name, "74LS352" | "74LS353");
            let three_state = name.ends_with("253") || name == "74LS353";
            if name != "4539" || unit == 1 {
                enable("1");
                row(body, &["6", "5", "4", "3"]);
                output("7", inverted, three_state);
            }
            if name != "4539" || unit == 2 {
                enable("15");
                row(body, &["10", "11", "12", "13"]);
                output("9", inverted, three_state);
            }
        }
        "74157" | "74158" | "74LS257" | "74LS258" => {
            assert_eq!(pin("1").name, "S");
            enable("15");
            let three_state = name.starts_with("74LS");
            for (a, b, y) in [
                ("2", "3", "4"),
                ("5", "6", "7"),
                ("11", "10", "9"),
                ("14", "13", "12"),
            ] {
                row(body, &[a, b]);
                output(y, name.ends_with('8'), three_state);
            }
            // TI numbers the last two channels in the opposite order to Fairchild.
            assert_eq!(pin("9").name, if three_state { "Zd" } else { "3Y" });
            assert_eq!(pin("12").name, if three_state { "Zc" } else { "4Y" });
        }
        _ => {}
    }
}
