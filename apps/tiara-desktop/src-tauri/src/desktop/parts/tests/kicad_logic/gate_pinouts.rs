use super::{Drawing, Geometry};

// Pads are listed in package order within each channel, with the output first.
pub(super) fn check(body: &Drawing, name: &str, unit: u16) {
    let (channels, mark): (&[&str], &str) = match name {
        "40106" | "4584" | "7414" | "74LS19" => {
            (&["2 1", "4 3", "6 5", "8 9", "10 11", "12 13"], "1")
        }
        "4093" => (&["3 1 2", "4 5 6", "10 8 9", "11 12 13"], "&"),
        "4507" | "74LS266" | "74LS386" => (&["3 1 2", "4 5 6", "10 8 9", "11 12 13"], "=1"),
        "7413" | "74LS18" | "7440" | "74S140" => (&["6 1 2 4 5", "8 9 10 12 13"], "&"),
        "74126" | "74426" => (&["3 1 2", "6 4 5", "8 9 10", "11 12 13"], "EN"),
        "74128" | "7428" => (&["1 2 3", "4 5 6", "10 8 9", "13 11 12"], "≥1"),
        "74132" | "74LS24" | "7426" | "7437" | "7438" => {
            (&["3 1 2", "6 4 5", "8 9 10", "11 12 13"], "&")
        }
        "74136" => (&["3 1 2", "6 4 5", "8 9 10", "11 12 13"], "=1"),
        "7425" => (&["6 1 2 3 4 5", "8 9 10 11 12 13"], "≥1"),
        "74LS15" => (&["12 1 2 13", "6 3 4 5", "8 9 10 11"], "&"),
        "74LS133" => (&["9 1 2 3 4 5 6 7 10 11 12 13 14 15"], "&"),
        _ => {
            check_controls(body, name, unit);
            return;
        }
    };
    let pin = |n: &str| {
        body.terminal(n)
            .unwrap_or_else(|| panic!("{name} unit {unit} pin {n}"))
    };
    if usize::from(unit) > channels.len() {
        // The non-IEEE library exposes a separate power unit.
        assert_eq!(body.pins.len(), 2);
        assert!(body.pins.iter().all(|p| p.electrical == "power_in"));
        return;
    }
    let de_morgan = body.style_name == "De Morgan";
    let (out, inputs) = channels[usize::from(unit - 1)]
        .split_once(' ')
        .unwrap_or_else(|| panic!("{name} channel"));
    for n in inputs.split_whitespace() {
        assert_eq!(pin(n).electrical, "input");
        assert_eq!(
            pin(n).shape,
            if de_morgan { "inverted" } else { "line" },
            "{name} unit {unit} input {n}"
        );
    }
    let kind = match name {
        "74126" | "74426" => "tri_state",
        "74136" | "7426" | "7438" | "74LS15" | "74LS266" => "open_collector",
        _ => "output",
    };
    assert_eq!(pin(out).electrical, kind, "{name} unit {unit}");
    let inverted = !matches!(
        name,
        "4507" | "74126" | "74426" | "74136" | "74LS15" | "74LS386"
    );
    assert_eq!(
        pin(out).shape == "inverted",
        inverted != de_morgan,
        "{name} unit {unit}"
    );
    if body.style_name == "IEC 60617" {
        assert!(has_mark(body, mark), "{name} missing {mark}");
    }
}

fn has_mark(body: &Drawing, mark: &str) -> bool {
    body.artwork
        .graphics
        .iter()
        .any(|g| matches!(&g.geometry,Geometry::Text{label} if label.value==mark))
}

fn check_controls(body: &Drawing, name: &str, unit: u16) {
    let pin = |n: &str| {
        body.terminal(n)
            .unwrap_or_else(|| panic!("{name} unit {unit} pin {n}"))
    };
    match name {
        "4041" => {
            let (a, y, z) = [
                ("3", "1", "2"),
                ("6", "4", "5"),
                ("10", "8", "9"),
                ("13", "11", "12"),
            ][usize::from(unit - 1)];
            assert_eq!(pin(a).electrical, "input");
            for n in [y, z] {
                assert_eq!(pin(n).electrical, "output");
                assert_eq!(pin(n).shape == "inverted", n == z);
            }
        }
        "4048" => {
            assert_eq!(pin("1").electrical, "tri_state");
            assert_eq!(pin("2").name, "KD");
        }
        "4095" | "4096" => {
            assert_eq!(pin("12").shape, "clock");
            for n in ["5", "9"] {
                assert_eq!(pin(n).shape == "inverted", name == "4096");
            }
            assert_eq!(pin("6").shape, "inverted");
        }
        "4104" => {
            for (n, title) in [("1", "VDDO"), ("8", "VSS"), ("16", "VDDI")] {
                assert_eq!(pin(n).name, title);
                assert_eq!(pin(n).electrical, "power_in");
            }
            for n in ["2", "3", "6", "7", "9", "10", "13", "14"] {
                assert_eq!(pin(n).electrical, "tri_state");
                assert_eq!(
                    pin(n).shape == "inverted",
                    matches!(n, "2" | "7" | "9" | "14")
                );
            }
        }
        "74LS56" | "74LS57" => {
            for n in ["1", "5"] {
                assert_eq!(pin(n).shape, "inverted_clock");
            }
            assert_eq!(pin("6").shape, "line");
            if body.style_name == "IEC 60617" {
                assert!(has_mark(
                    body,
                    if name == "74LS57" {
                        "CTR DIV6"
                    } else {
                        "CTR DIV5"
                    }
                ));
                assert!(has_mark(body, "CTR DIV10"));
            }
        }
        "74LS181" => {
            assert_eq!(pin("14").electrical, "open_collector");
            for n in ["7", "16"] {
                assert_eq!(pin(n).shape, "inverted");
            }
        }
        "74LS182" => {
            for n in ["1", "2", "3", "4", "5", "6", "7", "10", "14", "15"] {
                assert_eq!(pin(n).shape, "inverted");
            }
            for n in ["9", "11", "12", "13"] {
                assert_eq!(pin(n).shape, "line");
            }
        }
        "74LS385" => {
            assert_eq!(pin("1").shape, "clock");
            assert_eq!(pin("11").shape, "inverted");
            for n in 1..=20 {
                let kind = match n {
                    2 | 9 | 12 | 19 => "output",
                    10 | 20 => "power_in",
                    _ => "input",
                };
                assert_eq!(pin(&n.to_string()).electrical, kind, "{name} pin {n}");
            }
        }
        _ => {}
    }
}
