use super::Drawing;

// TI SDLS144D tables 1-3 and the HEF40240B / HEF40244B function tables.
// The 241 alone enables its second bank with a high level on pin 19.
pub(super) fn check(body: &Drawing, lib: &str, name: &str, unit: u16) {
    let model = name.trim_end_matches("_Split");
    let inverting = match model {
        "74AHC240" | "74AHCT240" | "74HC240" | "74HCT240" | "74LS240" | "40240" => true,
        "74AHC244" | "74AHCT244" | "74HC244" | "74HCT244" | "74LS244" | "74LS241" | "40244" => {
            false
        }
        "40245" => return check_transceiver(body),
        _ => return,
    };
    let split = model != name;
    let pin = |pad: &str| {
        body.terminal(pad)
            .unwrap_or_else(|| panic!("{name} unit {unit} pin {pad}"))
    };
    if !split || unit == 9 {
        check_supply(body, model.starts_with('4'));
        if split {
            assert_eq!(body.pins.len(), 2);
            return;
        }
    }
    let channels = [
        ("2", "18"),
        ("4", "16"),
        ("6", "14"),
        ("8", "12"),
        ("11", "9"),
        ("13", "7"),
        ("15", "5"),
        ("17", "3"),
    ];
    let mut count = if split { 0 } else { 2 };
    for (i, (a, y)) in channels.into_iter().enumerate() {
        let bank = i / 4 + 1;
        if split && usize::from(unit) != i + 1
            || !split && lib.ends_with("_IEEE") && usize::from(unit) != bank
        {
            continue;
        }
        if i % 4 == 0 {
            let enable = pin(if bank == 1 { "1" } else { "19" });
            assert_eq!(enable.electrical, "input");
            assert_eq!(
                enable.shape == "inverted",
                bank == 1 || model != "74LS241",
                "{name}"
            );
            count += 1;
        }
        assert_eq!(pin(a).position_nm[1], pin(y).position_nm[1]);
        assert_eq!(pin(a).electrical, "input");
        assert_eq!(pin(y).electrical, "tri_state");
        assert_eq!(pin(y).shape == "inverted", inverting, "{name} output {y}");
        let channel = i % 4 + usize::from(model != "40240");
        if model == "40244" {
            let group = if bank == 1 { 'A' } else { 'B' };
            assert_eq!(pin(a).name, format!("I{group}{channel}"));
            assert_eq!(pin(y).name, format!("O{group}{channel}"));
        } else {
            assert_eq!(pin(a).name, format!("{bank}A{channel}"));
            assert_eq!(pin(y).name, format!("{bank}Y{channel}"));
        }
        count += 2;
    }
    assert_eq!(body.pins.len(), count, "{name} unit {unit}");
}

fn check_supply(body: &Drawing, hef: bool) {
    for (pad, rail) in if hef {
        [("10", "VSS"), ("20", "VDD")]
    } else {
        [("10", "GND"), ("20", "VCC")]
    } {
        assert!(
            body.terminal(pad)
                .is_some_and(|p| p.electrical == "power_in" && p.name == rail)
        );
    }
}

// HEF40245B, pinning and function table. DR and EO are both inputs.
fn check_transceiver(body: &Drawing) {
    check_supply(body, true);
    let pin = |pad: &str| {
        body.terminal(pad)
            .unwrap_or_else(|| panic!("40245 pin {pad}"))
    };
    for (pad, label, shape) in [("1", "DR", "line"), ("19", "EO", "inverted")] {
        assert_eq!(pin(pad).electrical, "input");
        assert_eq!(pin(pad).name, label);
        assert_eq!(pin(pad).shape, shape);
    }
    for i in 0..8 {
        for (port, pad) in [("A", 2 + i), ("B", 18 - i)] {
            let data = pin(&pad.to_string());
            assert_eq!(data.electrical, "bidirectional");
            assert_eq!(data.name, format!("{port}{i}"));
            assert_eq!(data.shape, "line");
        }
    }
}
