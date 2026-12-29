use super::{Drawing, Geometry};

// Physical pad order for the leaded packages. Each digit identifies the
// existing KiCad unit, including the reversed channel order of the LS73.
fn package(name: &str) -> Option<(&'static str, &'static str)> {
    Some(match name {
        "4013" => ("Q ~Q C R D S VSS S D R C ~Q Q VDD", "11111132222223"),
        "4027" => ("Q ~Q C R K J S VSS S J K R C ~Q Q VDD", "1111111322222223"),
        "74LS73" => ("C ~R K VCC C ~R J ~Q Q K GND Q ~Q J", "22231111113222"),
        "74LS74" | "74HC74" | "74HCT74" => {
            ("~R D C ~S Q ~Q GND ~Q Q ~S C D ~R VCC", "11111132222223")
        }
        "74LS76" => (
            "C ~S ~R J VCC C ~S ~R J ~Q Q K GND ~Q Q K",
            "1111322222223111",
        ),
        "74LS78" => ("C ~S J VCC ~R ~S K Q ~Q J GND ~Q Q K", "11131222223111"),
        "74LS107" => ("J ~Q Q K Q ~Q GND J C ~R K C ~R VCC", "11112232222113"),
        "74LS109" => (
            "~R J ~K C ~S Q ~Q GND ~Q Q ~S C ~K J ~R VCC",
            "1111111322222223",
        ),
        "74LS112" => (
            "C K J ~S Q ~Q ~Q GND Q ~S J K C ~R ~R VCC",
            "1111112322222213",
        ),
        "74LS113" => ("C K J ~S Q ~Q GND ~Q Q ~S J K C VCC", "11111132222223"),
        "74LS114" => ("~R K J ~S Q ~Q GND ~Q Q ~S J K C VCC", "11111132222213"),
        "74AUC1G74" | "74AUP1G74" | "74LVC2G74" => ("C D ~Q GND Q ~CLR ~PRE VCC", "11111111"),
        "74LVC1G175" => ("C GND D Q VCC ~CLR", "111111"),
        "74AUC1G79" | "74AUP1G79" | "74LVC1G79" => ("D C GND Q VCC", "11111"),
        "74AUC1G80" | "74AUP1G80" | "74LVC1G80" => ("D C GND ~Q VCC", "11111"),
        "74AUC2G79" | "74LVC2G79" => ("C D Q GND C D Q VCC", "11232213"),
        "74AUC2G80" | "74LVC2G80" => ("C D ~Q GND C D ~Q VCC", "11232213"),
        _ => return None,
    })
}

pub(super) fn check(body: &Drawing, name: &str, unit: u16) {
    let Some((pads, units)) = package(name) else {
        return;
    };
    assert_eq!(pads.split_whitespace().count(), units.len());
    let falling = matches!(
        name,
        "74LS73" | "74LS76" | "74LS78" | "74LS107" | "74LS112" | "74LS113" | "74LS114"
    );
    let iec = body.style_name == "IEC 60617";
    let mut count = 0;
    for (index, (expected, channel)) in pads.split_whitespace().zip(units.bytes()).enumerate() {
        if u16::from(channel - b'0') != unit {
            continue;
        }
        count += 1;
        let number = index + 1;
        let pin = body
            .terminal(&number.to_string())
            .unwrap_or_else(|| panic!("{name} unit {unit} pad {number}"));
        let label = expected.trim_start_matches('~');
        let negated = expected.starts_with('~');
        if negated {
            assert_eq!(pin.name, format!("~{{{label}}}"));
        } else {
            assert_eq!(pin.name, label);
        }
        let role = match label {
            "Q" => "output",
            "GND" | "VCC" | "VSS" | "VDD" => "power_in",
            _ => "input",
        };
        assert_eq!(pin.electrical, role, "{name} pad {number}");
        let shape = match label {
            "C" if falling => "inverted_clock",
            "C" => "clock",
            _ if iec && negated => "inverted",
            _ => "line",
        };
        assert_eq!(pin.shape, shape, "{name} pad {number}");
        if matches!(name, "74LS78" | "74LS114") {
            let at = match expected {
                "C" => [-3, 0],
                "J" => [-3, 1],
                "K" => [-3, -1],
                "~S" => [0, 3],
                "~R" => [0, -3],
                "Q" => [3, 1],
                "~Q" => [3, -1],
                "GND" => [0, -4],
                "VCC" => [0, 4],
                _ => panic!("unexpected JK terminal {expected}"),
            };
            assert_eq!(
                pin.position_nm,
                at.map(|v| v * 2_540_000),
                "{name} pad {number}"
            );
            if shape.starts_with("inverted") {
                assert!(
                    pin.length_nm >= 4_064_000,
                    "{name} pad {number} number clearance"
                );
            }
        }
        if iec && role == "input" {
            let mark = match label {
                "D" => "1D",
                "C" => "C1",
                "J" => "1J",
                "K" => "1K",
                "R" | "CLR" => "R",
                "S" | "PRE" => "S",
                _ => panic!("unexpected input {expected}"),
            };
            assert!(has_mark(body, mark), "{name} unit {unit} missing {mark}");
        }
    }
    assert_eq!(body.pins.len(), count);
    if unit == 2 {
        let (clock, clear) = match (name, iec) {
            ("74LS78", false) => ("C (1)", "~{R} (5)"),
            ("74LS78", true) => ("C1 (1)", "R (5)"),
            ("74LS114", false) => ("C (13)", "~{R} (1)"),
            ("74LS114", true) => ("C1 (13)", "R (1)"),
            _ => return,
        };
        assert!(has_mark(body, clock), "{name} missing {clock}");
        assert!(has_mark(body, clear), "{name} missing {clear}");
    }
}

fn has_mark(body: &Drawing, mark: &str) -> bool {
    body.artwork
        .graphics
        .iter()
        .any(|g| matches!(&g.geometry,Geometry::Text{label} if label.value==mark))
}
