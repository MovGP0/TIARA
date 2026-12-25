use super::{Drawing, Geometry};

// The LS62x parts can enable both directions. The LS64x parts that used
// to inherit their drawings instead have DIR and a single active-low gate.
pub(super) fn check(body: &Drawing, name: &str) {
    let (control, gate, active_low) = match name {
        "74LS242" | "74LS243" => ("GAB", "GBA", "1"),
        "74LS620" | "74LS621" | "74LS622" | "74LS623" => ("GAB", "GBA", "19"),
        "74LS245" | "74HC245" => ("DIR", "OE", "19"),
        "74LS638" | "74LS639" | "74LS640" | "74LS641" | "74LS642" | "74LS645" => ("DIR", "G", "19"),
        _ => return,
    };
    let quad = matches!(name, "74LS242" | "74LS243");
    let pin = |pad: &str| {
        body.terminal(pad)
            .unwrap_or_else(|| panic!("{name} pin {pad}"))
    };
    for (pad, label) in [("1", control), (if quad { "13" } else { "19" }, gate)] {
        assert_eq!(pin(pad).name, label, "{name}");
        assert_eq!(pin(pad).electrical, "input");
        assert_eq!(pin(pad).shape == "inverted", pad == active_low, "{name}");
    }
    for (pad, rail) in if quad {
        [("7", "GND"), ("14", "VCC")]
    } else {
        [("10", "GND"), ("20", "VCC")]
    } {
        assert_eq!(pin(pad).name, rail);
        assert_eq!(pin(pad).electrical, "power_in");
    }
    let pairs: &[(&str, &str)] = if quad {
        &[("3", "11"), ("4", "10"), ("5", "9"), ("6", "8")]
    } else {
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
    };
    let invert = matches!(
        name,
        "74LS242" | "74LS620" | "74LS622" | "74LS638" | "74LS640" | "74LS642"
    );
    for (index, &(a, b)) in pairs.iter().enumerate() {
        assert_eq!(pin(a).position_nm[1], pin(b).position_nm[1]);
        for (port, pad) in [("A", a), ("B", b)] {
            assert_eq!(pin(pad).name, format!("{port}{}", index + 1));
            assert_eq!(pin(pad).electrical, "bidirectional");
            assert_eq!(
                pin(pad).shape == "inverted",
                port == "B" && invert,
                "{name} {pad}"
            );
        }
    }
    if body.style_name == "IEC 60617" {
        check_marks(body, name, control);
    }
}

fn check_marks(body: &Drawing, name: &str, control: &str) {
    let graphics = &body.artwork.graphics;
    let labels: Vec<_> = graphics
        .iter()
        .filter_map(|g| match &g.geometry {
            Geometry::Text { label } => Some(label.value.as_str()),
            _ => None,
        })
        .collect();
    for label in if control == "DIR" {
        &["G3", "3EN1 [BA]", "3EN2 [AB]"][..]
    } else {
        &["EN1", "EN2"][..]
    } {
        assert!(labels.contains(label), "{name} {label}");
    }
    // A diamond with a bar marks each open-collector driver. On the
    // mixed-output 638 and 639 only the A side has these drivers.
    let mut collectors = [0, 0];
    for g in graphics {
        if let Geometry::Polyline { points } = &g.geometry
            && points.len() == 5
            && points.first() == points.last()
        {
            collectors[usize::from(points[0][0] > 0)] += 1;
        }
    }
    let expected = match name {
        "74LS621" | "74LS622" | "74LS641" | "74LS642" => [8, 8],
        "74LS638" | "74LS639" => [8, 0],
        _ => [0, 0],
    };
    assert_eq!(collectors, expected, "{name}");
}
