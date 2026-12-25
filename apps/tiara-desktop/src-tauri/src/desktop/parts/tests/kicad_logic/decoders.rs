use super::{Drawing, Geometry};

pub(super) fn check(body: &Drawing, name: &str, unit: u16) {
    let iec = body.style_name == "IEC 60617";
    let pin = |n: &str| {
        body.terminal(n)
            .unwrap_or_else(|| panic!("{name} unit {unit} pin {n}"))
    };
    let label = |v: &str| {
        body.artwork
            .graphics
            .iter()
            .any(|g| matches!(&g.geometry,Geometry::Text{label} if label.value==v))
    };
    match name {
        "4056" | "4543" => {
            assert_eq!(pin("1").name, if name == "4056" { "STROBE" } else { "LD" });
            assert_eq!(pin("1").shape, "line");
            assert_eq!(pin("6").name, if name == "4056" { "DF" } else { "PH" });
            assert_eq!(pin("7").name, if name == "4056" { "VEE" } else { "BI" });
            if iec {
                assert!(label("C1") && label("BCD/7-SEG"));
            }
        }
        "CD4033B" => {
            assert_eq!(pin("1").shape, "clock");
            assert_eq!(pin("3").name, "RBI");
            assert_eq!(pin("4").name, "RBO");
            assert_eq!(pin("4").electrical, "output");
            for n in ["2", "3", "4"] {
                assert_eq!(pin(n).shape == "inverted", iec);
            }
            if iec {
                assert!(label("CTR DIV10"));
            }
        }
        "74LVC1G18" if unit == 1 => {
            assert_eq!(pin("1").name, "S");
            assert_eq!(pin("3").name, "A");
            for (n, title) in [("6", "Y0"), ("4", "Y1")] {
                assert_eq!(pin(n).name, title);
                assert_eq!(pin(n).electrical, "tri_state");
                assert_eq!(pin(n).shape, "line");
            }
        }
        "74LVC1G29" => {
            assert_eq!(pin("3").name, "A0");
            assert_eq!(pin("6").name, "A1");
            assert_eq!(pin("1").shape == "inverted", iec);
            if iec {
                assert!(label("0X") && label("10") && label("11"));
            }
        }
        "74LS47" | "74LS48" | "74LS49" => check_display(body, name),
        "74LS145" | "74LS42" => {
            for n in ["1", "2", "3", "4", "5", "6", "7", "9", "10", "11"] {
                assert_eq!(
                    pin(n).electrical,
                    if name == "74LS145" {
                        "open_collector"
                    } else {
                        "output"
                    }
                );
                assert_eq!(pin(n).shape, "inverted");
            }
        }
        "74HC137" | "74HC237" | "74HCT137" | "74HCT237" | "74HC138" | "74HC238" | "74HCT138"
        | "74HCT238" | "74LS137" | "74LS138" | "CD74AC238"
            if iec =>
        {
            assert!(label("BIN/OCT"));
            assert_eq!(label("C1"), name.ends_with('7'));
            assert_eq!(pin("4").shape, "inverted");
            assert_eq!(pin("5").shape, "inverted");
            assert_eq!(pin("6").shape, "line");
            let inverted = name.ends_with("137") || name.ends_with("138");
            for n in ["7", "9", "10", "11", "12", "13", "14", "15"] {
                assert_eq!(pin(n).shape == "inverted", inverted, "{name} output {n}");
            }
        }
        _ => {}
    }
    if matches!(
        name,
        "74LVC1G19" | "74AUC1G19" | "74LVC1G29" | "74LVC1G139" | "74LS139"
    ) {
        for p in body.pins.iter().filter(|p| p.electrical == "output") {
            assert_eq!(p.shape, "inverted", "{name} pad {}", p.number);
        }
    }
}

fn check_display(body: &Drawing, name: &str) {
    let blank = if name == "74LS49" { "3" } else { "4" };
    let mut segments = 0;
    for p in &body.pins {
        if p.number == blank {
            if name == "74LS49" {
                assert_eq!(p.electrical, "input");
                assert_eq!(p.name, "~{BI}");
            } else {
                assert_eq!(p.electrical, "bidirectional");
                assert_eq!(p.name, "BI/RBO");
            }
        } else if matches!(p.name.as_str(), "a" | "b" | "c" | "d" | "e" | "f" | "g") {
            segments += 1;
            assert_eq!(
                p.electrical,
                if name == "74LS48" {
                    "output"
                } else {
                    "open_collector"
                }
            );
            assert_eq!(p.shape == "inverted", name == "74LS47");
        }
    }
    assert_eq!(segments, 7);
}
