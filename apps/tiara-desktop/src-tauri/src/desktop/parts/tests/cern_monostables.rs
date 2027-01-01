use super::super::reference::iec_prefix;
use super::cern::{find, labels, library};
use super::{Asset, Fixture, placement};
use tiara_circuit::{library_symbol, schematic_document::Point};
use tiara_parts::drawing::{Drawing, Geometry};

fn check_channel(body: &Drawing, name: &str, unit: u16) -> Result<(), String> {
    let single = name == "74121";
    let iec = body.style == 2;
    let pins = if single {
        vec![
            ("3", "A1"),
            ("4", "A2"),
            ("5", "B"),
            ("9", "RIN"),
            ("10", "CX"),
            ("11", "RX/CX"),
            ("6", "Q"),
            ("1", "~{Q}"),
            ("14", "VCC"),
            ("7", "GND"),
        ]
    } else {
        let [a, b, clear, cap, rc, output, complement] = if unit == 1 {
            ["1", "2", "3", "14", "15", "13", "4"]
        } else {
            ["9", "10", "11", "6", "7", "5", "12"]
        };
        let reset = match name {
            "74123_a" => "~{RD}",
            "74221_a" => "~{R}",
            _ => "~{CLR}",
        };
        let timing = if matches!(name, "74123" | "74221_a" | "74423") {
            "CX/RX"
        } else {
            "RX/CX"
        };
        vec![
            (a, "~{A}"),
            (b, "B"),
            (clear, reset),
            (cap, "CX"),
            (rc, timing),
            (output, "Q"),
            (complement, "~{Q}"),
            ("16", "VCC"),
            ("8", "GND"),
        ]
    };
    assert_eq!(body.pins.len() + body.supplies.len(), pins.len());
    assert_eq!(body.supplies.len(), if single { 0 } else { 2 });
    for (number, signal) in pins {
        let pin = body.terminal(number).ok_or("missing monostable pad")?;
        assert_eq!(pin.name, signal, "{name} pad {number}");
        let role = match signal {
            "CX" | "RIN" | "RX/CX" | "CX/RX" => "passive",
            "Q" | "~{Q}" => "output",
            "VCC" | "GND" => "power_in",
            _ => "input",
        };
        assert_eq!(pin.electrical, role);
        let style = if iec && role == "passive" {
            "non_logic"
        } else if iec && (signal.starts_with('~') || matches!(signal, "A1" | "A2")) {
            "inverted"
        } else {
            "line"
        };
        assert_eq!(pin.shape, style, "{name} pad {number}");
        assert_eq!(pin.length_nm, 5_080_000);
        assert_eq!(pin.hidden, !single && role == "power_in");
    }
    if single {
        for number in ["2", "8", "12", "13"] {
            assert!(body.terminal(number).is_none());
        }
    }
    Ok(())
}

fn check_trigger(body: &Drawing, name: &str) {
    let text = labels(body);
    let iec = body.style == 2;
    let fixed = name.starts_with("74221");
    let single = name == "74121";
    assert_eq!(text.contains(&"1"), iec && (single || fixed));
    assert_eq!(text.contains(&"≥1"), iec && single);
    assert_eq!(text.contains(&"&"), iec);
    if !iec {
        return;
    }
    assert_eq!(text.contains(&"R"), !single);
    let graphics = &body.artwork.graphics;
    // A shared symbol only promises the hysteresis common to its catalogue entries.
    let mut steps = Vec::new();
    let mut edge = false;
    let mut pulse = false;
    let mut branch = false;
    let mut junction = false;
    let mut wire = false;
    let y = if fixed { -7_620_000 } else { -15_240_000 };
    for graphic in graphics {
        match &graphic.geometry {
            Geometry::Polyline { points } => match points.as_slice() {
                [_, [x, low], [other, high], _] if x == other && high > low => {
                    steps.push(i32::midpoint(*low, *high));
                }
                // Only the combined trigger gate drives a dynamic input.
                [[x, _], [tip, _], [end, _]] if x == end && tip > x && *x > 7_000_000 => {
                    edge = true;
                }
                [_, [_, base], [_, rise], [_, high], [_, fall], _]
                    if base < rise && high > fall =>
                {
                    pulse = true;
                }
                [[2_000_000, from], [2_000_000, to]]
                    if *from == y - 2_540_000 && *to == y - 880_000 =>
                {
                    wire = true;
                }
                _ => {}
            },
            Geometry::Circle {
                center: [2_000_000, cy],
                radius_nm: 440_000,
            } if *cy == y - 440_000 => branch = true,
            Geometry::Circle {
                center: [2_000_000, cy],
                radius_nm: 145_000,
            } if *cy == y - 2_540_000 => junction = true,
            _ => {}
        }
    }
    let expected: &[i32] = match name {
        "74123_a" => &[-10_160_000, -12_700_000],
        "74121" => &[-7_620_000],
        "74221" | "74221_a" => &[-5_080_000],
        _ => &[],
    };
    assert_eq!(steps, expected);
    assert!(edge && pulse);
    // The clear release feeds the trigger gate on 123 and 221, never on 423.
    assert_eq!([branch, junction, wire], [!single && name != "74423"; 3]);
}

#[test]
fn cern_monostables_distinguish_retriggering_and_clear_release() -> Result<(), String> {
    let items = library("Standard Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("monostable.tsm");
    for name in ["74121", "74123", "74123_a", "74221", "74221_a", "74423"] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert_eq!(iec_prefix(symbol), Some("GFB"));
        if name == "74121" {
            for nc in ["2", "8", "12", "13"] {
                assert!(
                    symbol.pins.iter().any(|pin| pin.number == nc
                        && pin.hidden
                        && pin.electrical == "no_connect")
                );
            }
        }
        let last = if name == "74121" { 14 } else { 16 };
        for style in 1..=2 {
            let mut pads: Vec<_> = symbol
                .pins
                .iter()
                .filter(|p| p.style == 0 || p.style == style)
                .map(|p| p.number.parse::<u8>())
                .collect::<Result<_, _>>()
                .map_err(|e| e.to_string())?;
            pads.sort_unstable();
            assert_eq!(pads, (1..=last).collect::<Vec<_>>());
        }
        for unit in 1..=if name == "74121" { 1 } else { 2 } {
            let mut original = None;
            for (style, expected) in [(1, "IC1"), (2, "GFB1")] {
                let mut editor = crate::Editor::default();
                let state =
                    editor.place_model(&placement(item, unit, style)?, Point::new(50, 50))?;
                editor.save(&saved)?;
                let restored = crate::Editor::default().open(&saved)?;
                assert_eq!(state.parts, restored.parts);
                let part = &restored.parts[0];
                assert_eq!(part.label, expected);
                let body = library_symbol::embedded(part).ok_or("lost one-shot")?;
                check_channel(body, name, unit)?;
                check_trigger(body, name);
                if let Some(contacts) = &original {
                    assert_eq!(contacts, &part.pins);
                } else {
                    original = Some(part.pins.clone());
                }
            }
        }
    }
    Ok(())
}
