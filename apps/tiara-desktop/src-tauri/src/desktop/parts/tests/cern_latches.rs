use super::super::reference::iec_prefix;
use super::cern::{find, labels, library};
use super::{Asset, Fixture, placement};
use tiara_circuit::{library_symbol, schematic_document::Point};
use tiara_parts::drawing::{Drawing, Geometry};

// Each row lists the inputs from top to bottom, followed by Q.
fn channels(name: &str) -> [&'static str; 4] {
    match name {
        "4043" | "4043_under test" => ["4 3 2", "6 7 9", "12 11 10", "14 15 1"],
        "4044" => ["4 3 13", "6 7 9", "12 11 10", "14 15 1"],
        "74279" => ["2 3 1 4", "6 5 7", "11 12 10 9", "15 14 13"],
        _ => unreachable!(),
    }
}

fn verify_latch(body: &Drawing, name: &str, pads: &str) -> Result<(), String> {
    let ttl = name == "74279";
    let iec = body.style == 2;
    let mut inputs = pads.split_whitespace();
    let q = body
        .terminal(inputs.next_back().ok_or("missing Q")?)
        .ok_or("missing output")?;
    assert_eq!(q.position_nm, [20_320_000, -2_540_000]);
    assert_eq!(q.electrical, if ttl { "output" } else { "tri_state" });
    assert_eq!(q.shape, "line");
    let mut signals = Vec::new();
    for (number, y) in inputs.zip([-2_540_000, -5_080_000, -7_620_000]) {
        let pin = body.terminal(number).ok_or("missing S/R")?;
        assert_eq!(pin.position_nm, [-5_080_000, y]);
        assert_eq!(pin.electrical, "input");
        assert_eq!(
            pin.shape,
            if iec && (ttl || name == "4044") {
                "inverted"
            } else {
                "line"
            }
        );
        signals.push(if pin.name.contains('S') { "S" } else { "R" });
    }
    let expected = match (name, pads) {
        ("4044", _) => &["R", "S"][..],
        ("74279", "2 3 1 4" | "11 12 10 9") => &["S", "S", "R"][..],
        _ => &["S", "R"][..],
    };
    assert_eq!(signals, expected);
    assert_eq!(body.pins.len(), expected.len() + if ttl { 1 } else { 2 });
    if !ttl {
        let enable = body.terminal("5").ok_or("missing common enable")?;
        assert_eq!(enable.position_nm, [-5_080_000, -7_620_000]);
        assert_eq!(enable.electrical, "input");
        assert_eq!(enable.shape, "line");
        assert_eq!(enable.unit, 0);
        assert!(
            body.terminal(if name == "4044" { "2" } else { "13" })
                .is_none()
        );
    }
    if iec {
        let mut legend = Vec::new();
        if !ttl {
            legend.push("EN");
        }
        legend.extend_from_slice(expected);
        legend.push("Q");
        assert_eq!(labels(body), legend);
    }
    let markers = body
        .artwork
        .graphics
        .iter()
        .filter(|g| matches!(g.geometry, Geometry::Polyline { .. }))
        .count();
    assert_eq!(markers, usize::from(iec && !ttl));
    assert_eq!(body.supplies.len(), 2);
    for (number, net) in if ttl {
        [("8", "GND"), ("16", "VCC")]
    } else {
        [("8", "VSS"), ("16", "VDD")]
    } {
        let pin = body.terminal(number).ok_or("missing supply")?;
        assert!(pin.hidden && pin.electrical == "power_in" && pin.name == net);
    }
    Ok(())
}

#[test]
fn cern_quad_latches_distinguish_output_enable_and_unused_pads() -> Result<(), String> {
    let items = library("Standard Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("latch.tsm");
    for name in ["4043", "4043_under test", "4044", "74279"] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert_eq!(iec_prefix(symbol), Some("CF"));
        for style in 1..=2 {
            let mut pads: Vec<_> = symbol
                .pins
                .iter()
                .filter(|p| p.style == 0 || p.style == style)
                .map(|p| p.number.parse::<u8>())
                .collect::<Result<_, _>>()
                .map_err(|e| e.to_string())?;
            pads.sort_unstable();
            assert_eq!(pads, (1..=16).collect::<Vec<_>>());
        }
        for (unit, pads) in (1..=4).zip(channels(name)) {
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
                verify_latch(
                    library_symbol::embedded(part).ok_or("lost latch")?,
                    name,
                    pads,
                )?;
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
