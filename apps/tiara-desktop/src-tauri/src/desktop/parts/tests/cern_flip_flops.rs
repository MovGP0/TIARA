use super::super::reference::iec_prefix;
use super::cern::{find, labels, library};
use super::{Asset, Fixture, placement};
use tiara_circuit::{library_symbol, schematic_document::Point};
use tiara_parts::drawing::{Drawing, Geometry};

// Package order, not drawing order. CERN assigns the high half of the HEF4027B to A.
fn channels(name: &str) -> [&'static str; 2] {
    match name {
        "4013" => ["5 3 6 4 1 2", "9 11 8 10 13 12"],
        "4027" => ["10 13 11 9 12 15 14", "6 3 5 7 4 1 2"],
        "74109" | "74109_a" => ["2 4 3 5 1 6 7", "14 12 13 11 15 10 9"],
        "74112" | "74112_a" => ["3 1 2 4 15 5 6", "11 13 12 10 14 9 7"],
        "7474" | "7474_a" => ["2 3 4 1 5 6", "12 11 10 13 9 8"],
        _ => unreachable!(),
    }
}

fn verify_channel(body: &Drawing, name: &str, pads: &str) -> Result<(), String> {
    let iec = body.style == 2;
    let jk = pads.split_whitespace().count() == 7;
    let low = name.starts_with("74");
    let mut signals = vec![("1D", -5080, -2540, false), ("C1", -5080, -7620, false)];
    if jk {
        signals[0].0 = "1J";
        signals.push(("1K", -5080, -12700, name.starts_with("74109")));
    }
    signals.extend([
        ("S", 7620, 5080, low),
        ("R", 7620, -20320, low),
        ("Q", 20320, -2540, false),
        ("Q", 20320, -12700, true),
    ]);
    assert_eq!(body.pins.len(), signals.len());
    assert_eq!(labels(body).len(), signals.len());
    assert_eq!(body.artwork.graphics.len(), signals.len() + 1);
    assert!(body.artwork.graphics.iter().any(|g| matches!(
        g.geometry,
        Geometry::Rectangle {
            start: [0, 0],
            end: [15_240_000, -15_240_000]
        }
    )));
    for ((number, (signal, x, y, negated)), text) in
        pads.split_whitespace().zip(signals).zip(labels(body))
    {
        let pin = body.terminal(number).ok_or("missing flip-flop pin")?;
        assert_eq!(pin.position_nm, [x * 1000, y * 1000]);
        assert_eq!(pin.length_nm, 5_080_000);
        assert_eq!(
            pin.electrical,
            if signal == "Q" { "output" } else { "input" }
        );
        assert_eq!(pin.name.starts_with("~{"), negated);
        assert_eq!(text, if iec { signal } else { pin.name.as_str() });
        let shape = match signal {
            "C1" if name.starts_with("74112") => "inverted_clock",
            "C1" => "clock",
            _ if iec && negated => "inverted",
            _ => "line",
        };
        assert_eq!(pin.shape, shape, "{name} pin {number}");
    }
    let rails = match name {
        "4013" => [("14", "VDD"), ("7", "VSS")],
        _ if jk => [("16", "VCC"), ("8", "GND")],
        _ => [("14", "VCC"), ("7", "GND")],
    };
    assert_eq!(body.supplies.len(), 2);
    for (number, net) in rails {
        assert!(body.supplies.iter().any(|p| p.number == number
            && p.hidden
            && p.name == net
            && p.electrical == "power_in"));
    }
    Ok(())
}

#[test]
fn cern_dual_flip_flops_keep_clocks_and_shared_supplies() -> Result<(), String> {
    let items = library("Standard Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("dual.tsm");
    for name in [
        "4013", "4027", "74109", "74109_a", "74112", "74112_a", "7474", "7474_a",
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert_eq!(iec_prefix(symbol), Some("CF"), "{name}");
        let mut unrelated = symbol.clone();
        unrelated.name = "Other".into();
        assert_eq!(iec_prefix(&unrelated), None);
        for (unit, pads) in (1..=2).zip(channels(name)) {
            let mut original = None;
            for (style, expected) in [(1, "IC1"), (2, "CF1")] {
                let mut editor = crate::Editor::default();
                let state =
                    editor.place_model(&placement(item, unit, style)?, Point::new(50, 50))?;
                editor.save(&saved)?;
                let restored = crate::Editor::default().open(&saved)?;
                assert_eq!(state.parts, restored.parts);
                let part = &restored.parts[0];
                assert_eq!(part.label, expected);
                let body = library_symbol::embedded(part).ok_or("lost flip-flop")?;
                assert_eq!(body.style, style);
                verify_channel(body, name, pads)?;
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
