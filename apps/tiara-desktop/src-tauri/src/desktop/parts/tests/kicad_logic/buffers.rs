use super::Drawing;

// TI SDLS179, logic diagrams on page 2. In the split parts pin 19 enables
// only the second bank. The input/output order reverses across the package.
pub(super) fn check(body: &Drawing, name: &str, unit: u16) {
    let split = match name {
        "4009" | "4010" | "4049" | "4050" => return check_converter(body, name, unit),
        "4502" => return check_strobed_inverter(body),
        "74LS365" | "74LS366" | "74LS367" | "74LS368" | "74LS540" | "74LS541" | "74AHC541"
        | "74AHCT541" | "74HCT541" => return check_bus(body, name),
        "74LS465" | "74LS466" => false,
        "74LS467" | "74LS468" => true,
        _ => return,
    };
    let pin = |pad: &str| {
        body.terminal(pad)
            .unwrap_or_else(|| panic!("{name} unit {unit} pin {pad}"))
    };
    let inverted = matches!(name, "74LS466" | "74LS468");
    assert_eq!(body.pins.len(), if split { 11 } else { 20 });
    for (pad, rail) in [("10", "GND"), ("20", "VCC")] {
        assert_eq!(pin(pad).name, rail);
        assert_eq!(pin(pad).electrical, "power_in");
    }
    let mut channel = 0;
    for (bank, enable, pairs) in [
        (1, "1", [("2", "3"), ("4", "5"), ("6", "7"), ("8", "9")]),
        (
            2,
            "19",
            [("12", "11"), ("14", "13"), ("16", "15"), ("18", "17")],
        ),
    ] {
        if split && unit != bank {
            assert!(body.terminal(enable).is_none());
            continue;
        }
        assert_eq!(pin(enable).shape, "inverted");
        assert_eq!(pin(enable).electrical, "input");
        for (input, output) in pairs {
            channel += 1;
            let a = pin(input);
            let y = pin(output);
            let prefix = if split {
                bank.to_string()
            } else {
                String::new()
            };
            assert_eq!(a.name, format!("{prefix}A{channel}"));
            assert_eq!(y.name, format!("{prefix}Y{channel}"));
            assert_eq!(a.electrical, "input");
            assert_eq!(a.shape, "line");
            assert_eq!(y.electrical, "tri_state");
            assert_eq!(y.shape, if inverted { "inverted" } else { "line" });
            assert_eq!(a.position_nm[1], y.position_nm[1]);
            assert!(a.position_nm[0] < y.position_nm[0]);
        }
    }
}

fn check_converter(body: &Drawing, name: &str, unit: u16) {
    let pin = |pad: &str| {
        body.terminal(pad)
            .unwrap_or_else(|| panic!("{name} unit {unit} pin {pad}"))
    };
    for (pad, supply) in [("1", "VCC"), ("8", "VSS")] {
        assert_eq!(pin(pad).name, supply);
        assert_eq!(pin(pad).electrical, "power_in");
    }
    if matches!(name, "4009" | "4010") {
        assert_eq!(pin("16").name, "VDD");
        assert_eq!(pin("16").electrical, "power_in");
    } else {
        assert!(body.terminal("16").is_none());
    }
    let (a, y) = [
        ("3", "2"),
        ("5", "4"),
        ("7", "6"),
        ("9", "10"),
        ("11", "12"),
        ("14", "15"),
    ][usize::from(unit - 1)];
    assert_eq!(pin(a).electrical, "input");
    assert_eq!(pin(y).electrical, "output");
    assert_eq!(pin(y).shape == "inverted", matches!(name, "4009" | "4049"));
}

fn check_strobed_inverter(body: &Drawing) {
    let pin = |pad: &str| {
        body.terminal(pad)
            .unwrap_or_else(|| panic!("4502 pin {pad}"))
    };
    // DIS high overrides INH. With DIS low, INH high forces low instead of releasing the bus.
    assert_eq!(pin("4").name, "DIS");
    assert_eq!(pin("4").shape == "inverted", body.style_name == "IEC 60617");
    assert_eq!(pin("12").name, "INH");
    assert_eq!(pin("12").shape, "line");
    for (idx, (a, y)) in [
        ("3", "5"),
        ("6", "7"),
        ("1", "2"),
        ("10", "9"),
        ("13", "11"),
        ("15", "14"),
    ]
    .into_iter()
    .enumerate()
    {
        let n = idx + 1;
        assert_eq!(pin(a).name, format!("D{n}"));
        assert_eq!(pin(a).electrical, "input");
        assert_eq!(pin(y).name, format!("Q{n}"));
        assert_eq!(pin(y).shape, "inverted");
        assert_eq!(pin(y).electrical, "tri_state");
        assert_eq!(pin(a).position_nm[1], pin(y).position_nm[1]);
    }
}

fn check_bus(body: &Drawing, name: &str) {
    let pin = |pad: &str| {
        body.terminal(pad)
            .unwrap_or_else(|| panic!("{name} pin {pad}"))
    };
    let octal = name.ends_with("540") || name.ends_with("541");
    let split = matches!(name, "74LS367" | "74LS368");
    let inverted = matches!(name, "74LS366" | "74LS368" | "74LS540");
    let enables = if split {
        ["1G", "2G"]
    } else if name.starts_with("74LS") {
        ["G1", "G2"]
    } else {
        ["OE1", "OE2"]
    };
    for (pad, signal) in ["1", if octal { "19" } else { "15" }]
        .into_iter()
        .zip(enables)
    {
        assert_eq!(pin(pad).name, signal);
        assert_eq!(pin(pad).electrical, "input");
        assert_eq!(pin(pad).shape, "inverted");
    }
    let pairs: &[(&str, &str)] = if octal {
        &[
            ("2", "18"),
            ("3", "17"),
            ("4", "16"),
            ("5", "15"),
            ("6", "14"),
            ("7", "13"),
            ("8", "12"),
            ("9", "11"),
        ]
    } else {
        &[
            ("2", "3"),
            ("4", "5"),
            ("6", "7"),
            ("10", "9"),
            ("12", "11"),
            ("14", "13"),
        ]
    };
    for (idx, &(a, y)) in pairs.iter().enumerate() {
        let (prefix, n) = if !split {
            ("", idx + 1)
        } else if idx < 4 {
            ("1", idx + 1)
        } else {
            ("2", idx - 3)
        };
        assert_eq!(pin(a).name, format!("{prefix}A{n}"));
        assert_eq!(pin(a).electrical, "input");
        assert_eq!(pin(y).name, format!("{prefix}Y{n}"));
        assert_eq!(pin(y).electrical, "tri_state");
        assert_eq!(pin(y).shape == "inverted", inverted);
        assert_eq!(pin(a).position_nm[1], pin(y).position_nm[1]);
    }
}
