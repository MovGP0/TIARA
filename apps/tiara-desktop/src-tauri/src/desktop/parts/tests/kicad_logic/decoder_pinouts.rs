use super::Drawing;

pub(super) fn check(body: &Drawing, lib: &str, name: &str, unit: u16) {
    let pin = |n: &str| {
        body.terminal(n)
            .unwrap_or_else(|| panic!("{lib}:{name} pad {n}"))
    };
    let outputs = |pads: &[&str], kind: &str, low: bool| {
        for &n in pads {
            assert_eq!(pin(n).electrical, kind, "{name} pad {n}");
            assert_eq!(pin(n).shape == "inverted", low, "{name} pad {n}");
        }
    };
    if lib == "74xx" {
        if name == "MM74C923" {
            outputs(&["8", "9", "11", "12"], "open_collector", true);
            outputs(&["15", "16", "17", "18", "19"], "tri_state", false);
            assert_eq!(pin("19").name, "A");
            assert_eq!(pin("13").electrical, "output");
            assert_eq!(pin("14").shape, "inverted");
        }
        return;
    }
    match name {
        "40110" | "4514" | "4515" | "4530" => check_cmos(body, name, unit),
        "4555" | "4556" | "74LS139" | "74LS239" => {
            let (a, b, y) = if unit == 1 {
                ("2", "3", ["4", "5", "6", "7"])
            } else {
                ("14", "13", ["12", "11", "10", "9"])
            };
            assert_eq!(pin(a).name, "A0");
            assert_eq!(pin(b).name, "A1");
            outputs(&y, "output", matches!(name, "4556" | "74LS139"));
        }
        "74147" => {
            assert_eq!(pin("10").name, "I9");
            outputs(&["9", "7", "6", "14"], "output", true);
        }
        "74148" | "74LS348" => {
            assert_eq!(pin("10").name, "I0");
            outputs(
                &["6", "7", "9"],
                if name == "74148" {
                    "output"
                } else {
                    "tri_state"
                },
                true,
            );
            outputs(&["14", "15"], "output", true);
        }
        "74155" | "74156" => {
            assert_eq!(pin("14").name, "2G");
            assert_eq!(pin("15").name, "2C");
            outputs(
                &["4", "5", "6", "7", "9", "10", "11", "12"],
                if name == "74155" {
                    "output"
                } else {
                    "open_collector"
                },
                true,
            );
        }
        "74154" | "74159" => {
            assert_eq!(pin("23").name, "A0");
            outputs(
                &[
                    "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "13", "14", "15",
                    "16", "17",
                ],
                if name == "74154" {
                    "output"
                } else {
                    "open_collector"
                },
                true,
            );
        }
        "4028" | "74141" | "7442" | "7443" | "7444" | "7445" | "74145" | "74LS445" => {
            let (lsb, z, kind) = match name {
                "4028" => ("10", "3", "output"),
                "74141" => ("3", "16", "open_collector"),
                "7442" | "7443" | "7444" => ("15", "1", "output"),
                _ => ("15", "1", "open_collector"),
            };
            assert_eq!(pin(lsb).name, "A");
            outputs(&[z], kind, name != "4028");
        }
        "4511" | "4543" | "7446" | "7447" | "7448" | "74246" | "74247" | "74248" | "74249"
        | "74LS347" | "74LS447" | "74LS49" => check_segments(body, name),
        _ => {}
    }
}

fn check_segments(body: &Drawing, name: &str) {
    let pins = match name {
        "4543" => ["9", "10", "11", "12", "13", "15", "14"],
        "74LS49" => {
            assert_eq!(body.pins.len(), 14);
            assert_eq!(body.terminal("4").map(|p| p.name.as_str()), Some("D"));
            ["11", "10", "9", "8", "6", "13", "12"]
        }
        _ => ["13", "12", "11", "10", "9", "15", "14"],
    };
    let driven = matches!(name, "4511" | "4543" | "7448" | "74248");
    if name.starts_with("74") && name != "74LS49" {
        assert_eq!(
            body.terminal("4")
                .map(|p| (p.name.as_str(), p.electrical.as_str())),
            Some(("BI/RBO", "bidirectional"))
        );
    }
    for (n, title) in pins.into_iter().zip(["a", "b", "c", "d", "e", "f", "g"]) {
        let p = body
            .terminal(n)
            .unwrap_or_else(|| panic!("{name} segment {title}"));
        assert_eq!(p.name, title);
        assert_eq!(
            p.electrical,
            if driven { "output" } else { "open_collector" }
        );
        assert_eq!(p.shape == "inverted", !driven && !name.ends_with('9'));
    }
}

fn check_cmos(body: &Drawing, name: &str, unit: u16) {
    let pin = |n: &str| {
        body.terminal(n)
            .unwrap_or_else(|| panic!("4xxx_IEEE:{name} pad {n}"))
    };
    match name {
        "40110" => {
            assert_eq!(pin("7").shape, "clock");
            assert_eq!(pin("9").shape, "clock");
            assert_eq!(
                [pin("10").name.as_str(), pin("11").name.as_str()],
                ["CO", "BO"]
            );
        }
        "4514" | "4515" => {
            for (i, n) in [
                "11", "9", "10", "8", "7", "6", "5", "4", "18", "17", "20", "19", "14", "13", "16",
                "15",
            ]
            .iter()
            .enumerate()
            {
                assert_eq!(pin(n).name, format!("S{i}"));
                assert_eq!(pin(n).shape == "inverted", name == "4515");
            }
            assert_eq!(
                pin("23").shape == "inverted",
                body.style_name == "IEC 60617"
            );
        }
        "4530" => {
            let (w, z) = if unit == 1 { ("6", "7") } else { ("14", "15") };
            assert_eq!(pin(w).name, "W");
            assert_eq!(pin(z).name, "Z");
        }
        _ => unreachable!(),
    }
}
