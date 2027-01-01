use super::super::reference::iec_prefix;
use super::cern::{find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture, placement};
use tiara_circuit::{library_symbol, schematic_document::Point};
use tiara_parts::drawing::{Drawing, Geometry};

fn pad(body: &Drawing, number: &str, role: &str, mark: &str) -> Result<(), String> {
    let terminal = body
        .terminal(number)
        .ok_or_else(|| format!("missing {number}"))?;
    assert_eq!(terminal.electrical, role, "pad {number}");
    assert_eq!(
        terminal.shape,
        if body.style == 2 { mark } else { "line" },
        "pad {number}"
    );
    assert_eq!(terminal.length_nm, 5_080_000);
    Ok(())
}

fn check_4047(body: &Drawing) -> Result<(), String> {
    assert_eq!(body.pins.len(), 14);
    assert!(body.supplies.is_empty());
    for number in ["1", "2", "3"] {
        pad(body, number, "passive", "non_logic")?;
    }
    for number in ["4", "6"] {
        pad(body, number, "input", "inverted")?;
    }
    for number in ["5", "8", "9", "12"] {
        pad(body, number, "input", "line")?;
    }
    for number in ["7", "14"] {
        pad(body, number, "power_in", "line")?;
    }
    for number in ["10", "13"] {
        pad(body, number, "output", "line")?;
    }
    pad(body, "11", "output", "inverted")?;
    for (number, signal) in [
        ("6", "-TRIG"),
        ("8", "+TRIG"),
        ("9", "MR"),
        ("12", "RETRIG"),
        ("13", "OSC_OUT"),
    ] {
        assert_eq!(
            body.terminal(number).ok_or("lost 4047 signal")?.name,
            signal
        );
    }
    if body.style == 2 {
        let text = labels(body);
        for mark in ["≥1", "G", "&", "1", "RETRIG", "MR", "OSC"] {
            assert!(text.contains(&mark), "{mark}");
        }
    }
    Ok(())
}

fn check_pair(body: &Drawing, name: &str, unit: u16) -> Result<(), String> {
    let [cap, rc, clear, rising, falling, output, complement] = if unit == 1 {
        ["1", "2", "3", "4", "5", "6", "7"]
    } else {
        ["15", "14", "13", "12", "11", "10", "9"]
    };
    if name == "4098" {
        let pin = body.terminal(cap).ok_or("lost capacitor return")?;
        assert_eq!(pin.electrical, "passive");
        assert_eq!(pin.shape, "non_logic");
        assert_eq!(body.bonds, [["8", cap]]);
    } else {
        pad(body, cap, "passive", "non_logic")?;
        assert!(body.bonds.is_empty());
    }
    pad(body, rc, "passive", "non_logic")?;
    pad(body, clear, "input", "inverted")?;
    pad(body, rising, "input", "line")?;
    pad(body, falling, "input", "inverted")?;
    pad(body, output, "output", "line")?;
    pad(body, complement, "output", "inverted")?;
    let implicit = name == "4528";
    let nets = match name {
        "4098" | "4528" | "4538_b" => ["VDD", "VSS"],
        "4538" => ["VDD", "GND"],
        _ => ["VCC", "GND"],
    };
    let text = labels(body);
    for (number, net) in ["16", "8"].into_iter().zip(nets) {
        pad(body, number, "power_in", "line")?;
        let pin = body.terminal(number).ok_or("lost supply")?;
        assert_eq!(pin.hidden, implicit);
        assert_eq!(pin.name, net);
        assert_eq!(
            text.iter().filter(|&&s| s == net).count(),
            usize::from(!implicit)
        );
    }
    assert_eq!(body.pins.len() + body.supplies.len(), 9);
    if body.style == 2 {
        // A falling edge requires the rising input low. A rising edge requires
        // the falling input high. The gate is OR after negative input inversion.
        assert!(text.contains(&"≥1") && text.contains(&"R"));
        assert!(!text.contains(&"&") && !text.contains(&"1"));
        let mut steps = Vec::new();
        for graphic in &body.artwork.graphics {
            if let Geometry::Polyline { points } = &graphic.geometry
                && let [_, [x, low], [other, high], _] = points.as_slice()
                && x == other
                && high > low
            {
                steps.push(i32::midpoint(*low, *high));
            }
        }
        let expected: &[i32] = if name.contains("4538") {
            &[-2_540_000, -5_080_000]
        } else {
            &[]
        };
        assert_eq!(steps, expected);
    }
    Ok(())
}

#[test]
fn cern_cmos_timing_keeps_gating_and_external_timing_contacts() -> Result<(), String> {
    let items = library("Standard Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("cmos.tsm");
    for name in [
        "4047", "4098", "4528", "4538", "4538_a", "4538_b", "744538", "744538_a",
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert_eq!(iec_prefix(symbol), Some("GFB"));
        for unit in 1..=if name == "4047" { 1 } else { 2 } {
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
                let body = library_symbol::embedded(part).ok_or("lost timing circuit")?;
                assert_eq!(body.style, style);
                if name == "4047" {
                    check_4047(body)?;
                } else {
                    check_pair(body, name, unit)?;
                }
                if name == "4098" {
                    let returns = if unit == 1 { ["1", "8"] } else { ["15", "8"] };
                    probe_groups(item, unit, style, &[], &saved, &[&returns])?;
                }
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
