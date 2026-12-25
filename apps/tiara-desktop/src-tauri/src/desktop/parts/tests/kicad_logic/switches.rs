use super::{Drawing, Geometry};

pub(super) fn check(body: &Drawing, name: &str, unit: u16) {
    let iec = body.style_name == "IEC 60617";
    let pin = |number: &str| {
        body.terminal(number)
            .unwrap_or_else(|| panic!("{name} unit {unit} pin {number}"))
    };
    let passive = |numbers: &[&str]| {
        for &n in numbers {
            assert_eq!(pin(n).electrical, "passive", "{name} pin {n}");
        }
    };
    let enable = |n: &str| {
        assert_eq!(pin(n).electrical, "input");
        assert_eq!(pin(n).shape == "inverted", iec);
    };
    match name {
        "14529" => {
            passive(&["2", "3", "4", "5", "9", "10", "11", "12", "13", "14"]);
            for pad in ["1", "15"] {
                assert_eq!(pin(pad).electrical, "input");
                assert_eq!(pin(pad).shape, "line");
            }
        }
        "74LS20" | "74LS22" | "74LS40" if unit < 3 => {
            let output = pin(if unit == 1 { "6" } else { "8" });
            assert_eq!(
                output.electrical,
                if name == "74LS22" {
                    "open_collector"
                } else {
                    "output"
                }
            );
            assert_eq!(output.shape == "inverted", body.style_name != "De Morgan");
        }
        "74LS157" | "74LS158" => {
            for (pad, label) in [("4", "Za"), ("7", "Zb"), ("9", "Zc"), ("12", "Zd")] {
                assert_eq!(pin(pad).name, label);
                assert_eq!(pin(pad).shape == "inverted", name == "74LS158");
            }
            assert_eq!(pin("15").shape, "inverted");
        }
        "74LVC2G157" => {
            enable("7");
            assert_eq!(pin("3").shape == "inverted", iec);
            assert_eq!(pin("5").shape, "line");
        }
        "74HC4051" | "74HCT4051" => enable("6"),
        "CD74HC4067M" | "CD74HC4067SM" => enable("15"),
        "74CBTLV3257" if unit == 5 => enable("15"),
        "74CBTLV3257" => {
            let pads = [
                ["4", "2", "3"],
                ["7", "5", "6"],
                ["9", "11", "10"],
                ["12", "14", "13"],
            ][usize::from(unit - 1)];
            passive(&pads);
            for (n, suffix) in pads.into_iter().zip(["A", "B1", "B2"]) {
                assert_eq!(pin(n).name, format!("{unit}{suffix}"));
            }
        }
        "74LVC1G3157" if unit == 1 => {
            passive(&["1", "3", "4"]);
            assert_eq!(pin("1").name, "B2");
            assert_eq!(pin("3").name, "B1");
            assert_eq!(pin("6").name, "S");
        }
        "74LVC2G53" | "74AUC2G53" if unit == 1 => {
            passive(&["1", "6", "7"]);
            enable("2");
            assert_eq!(pin("6").name, "Y2");
            assert_eq!(pin("7").name, "Y1");
        }
        "74LVC2G53" | "74AUC2G53" => {
            assert_eq!(pin("3").position_nm, pin("4").position_nm);
            assert!(body.is_stack_companion("4"));
        }
        "74LVC1G66" | "74AUC1G66" if unit == 1 => passive(&["1", "2"]),
        "74LVC2G66" | "74AUC2G66" if unit < 3 => {
            passive(if unit == 1 { &["1", "2"] } else { &["5", "6"] });
        }
        _ if name.starts_with("74CB") && name.ends_with("1G125") => {
            enable("1");
            passive(&["2", "4"]);
        }
        _ if name.starts_with("74CB") && name.ends_with("1G384") => {
            enable("4");
            passive(&["1", "2"]);
        }
        _ if name.starts_with("74CB") && name.ends_with("3861") => enable("23"),
        _ => {}
    }
    if iec {
        check_labels(body, name, unit);
    }
}

fn check_labels(body: &Drawing, name: &str, unit: u16) {
    let labels: Vec<_> = body
        .artwork
        .graphics
        .iter()
        .filter_map(|g| match &g.geometry {
            Geometry::Text { label } => Some(label.value.as_str()),
            _ => None,
        })
        .collect();
    match name {
        "74LVC1G0832" => assert_eq!(labels, ["&", "\u{2265}1"]),
        "74LVC1G3208" => assert_eq!(labels, ["\u{2265}1", "&"]),
        "74LVC1G3157" if unit == 1 => assert_eq!(labels, ["MDX", "1", "0", "X0/1"]),
        "74LVC2G53" | "74AUC2G53" if unit == 1 => {
            assert_eq!(labels, ["MDX", "0", "1", "X0/1", "EN"]);
        }
        "14529" => assert!(labels.contains(&"8X0/3") && labels.contains(&"9X4/7")),
        "4028" => assert_eq!(&labels[..5], ["BCD/DEC", "1", "2", "4", "8"]),
        "74HC4051" | "74HCT4051" => assert!(labels.contains(&"X0/7")),
        "CD74HC4067M" | "CD74HC4067SM" => assert!(labels.contains(&"X0/15")),
        _ => {}
    }
}
