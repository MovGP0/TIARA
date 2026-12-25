use super::Drawing;

// TI SDLS179, logic diagrams on page 2. In the split parts pin 19 enables
// only the second bank. The input/output order reverses across the package.
pub(super) fn check(body: &Drawing, name: &str, unit: u16) {
    let split = match name {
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
