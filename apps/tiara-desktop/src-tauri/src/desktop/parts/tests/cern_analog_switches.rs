use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture, placement};
use tiara_circuit::{library_symbol, schematic_document::Point};
use tiara_parts::drawing::Drawing;

// Contact order follows package numbering even when the channel order is reversed.
fn package(name: &str) -> &'static str {
    match name {
        "4051" => "X4 X6 X X7 X5 ~{EN} VEE GND C B A X3 X0 X1 X2 VCC",
        "4051_a" => "4 6 COM 7 5 INH VEE GND C B A 3 0 1 2 VCC",
        "4051_b" => "Y4 Y6 COM Y7 Y5 INH GND GND C B A Y3 Y0 Y1 Y2 VCC",
        "4067" => {
            "Z Y7 Y6 Y5 Y4 Y3 Y2 Y1 Y0 A0 A1 VSS A3 A2 ~{E} Y15 Y14 Y13 Y12 Y11 Y10 Y9 Y8 VDD"
        }
        "4067_a" => {
            "COM I7 I6 I5 I4 I3 I2 I1 I0 S0 S1 GND S3 S2 ~{E} I15 I14 I13 I12 I11 I10 I9 I8 VCC"
        }
        "4067_b" => {
            "Z Y7 Y6 Y5 Y4 Y3 Y2 Y1 Y0 S0 S1 GND S3 S2 ~{E} Y15 Y14 Y13 Y12 Y11 Y10 Y9 Y8 VCC"
        }
        "MC14052B" => "Y0 Y2 Y Y3 Y1 INH VEE VSS B A X3 X0 X X1 X2 VDD",
        "744052" => "2Y0 2Y2 2Z 2Y3 2Y1 ~{EN} VEE GND S1 S0 1Y3 1Y0 1Z 1Y1 1Y2 VCC",
        "744053" => "2Y1 2Y0 3Y1 3Z 3Y0 ~{E} VEE GND S3 S2 S1 1Y0 1Y1 1Z 2Z VCC",
        "744053_a" => "Y1 Y0 Z1 Z Z0 ~{ENABLE} VEE GND C B A X0 X1 X Y VCC",
        "2G3157" => "S Y1 GND Y1 S Z Y0 VCC Y0 Z",
        "2G66" => "Y Z E GND Y Z E VCC",
        "743384" => {
            "1~{OE} 1B1 1A1 1A2 1B2 1B3 1A3 1A4 1B4 1B5 1A5 GND 2~{OE} 2A1 2B1 2B2 2A2 2A3 2B3 2B4 2A4 2A5 2B5 VCC"
        }
        _ => unreachable!(),
    }
}

fn controls(name: &str) -> (&'static [usize], &'static [usize], &'static [&'static str]) {
    match name {
        "2G3157" => (&[1, 5], &[], &["MDX", "X0/1", "0", "1"]),
        "2G66" => (&[3, 7], &[], &["X1", "1"]),
        "743384" => (&[], &[1, 13], &["X1", "X2", "1", "2"]),
        "744052" | "MC14052B" => (&[9, 10], &[6], &["MDX", "G4", "4X0/3"]),
        "744053" | "744053_a" => (
            &[9, 10, 11],
            &[6],
            &["MDX", "G6", "6X0/1", "6X2/3", "6X4/5"],
        ),
        "4051" | "4051_a" | "4051_b" => (&[9, 10, 11], &[6], &["MDX", "G8", "8X0/7", "COM", "7"]),
        "4067" | "4067_a" | "4067_b" => (
            &[10, 11, 13, 14],
            &[15],
            &["MDX", "G16", "16X0/15", "COM", "15"],
        ),
        _ => unreachable!(),
    }
}
fn contacts(body: &Drawing, name: &str, unit: u16) -> Result<(), String> {
    let (select, enable, marks) = controls(name);
    for (index, signal) in package(name).split_ascii_whitespace().enumerate() {
        let pad = index + 1;
        let number = pad.to_string();
        let rail = matches!(signal, "VCC" | "VDD" | "GND" | "VSS" | "VEE");
        let first = match name {
            "2G3157" => matches!(pad, 1 | 2 | 9 | 10),
            "2G66" => matches!(pad, 1 | 2 | 7),
            _ => true,
        };
        if !rail && first != (unit == 1) {
            assert!(body.terminal(&number).is_none());
            continue;
        }
        let role = if rail {
            "power_in"
        } else if select.contains(&pad) || enable.contains(&pad) {
            "input"
        } else {
            "bidirectional"
        };
        check(body, &number, signal, role)?;
        let pin = body.terminal(&number).ok_or("lost contact")?;
        assert_eq!(pin.hidden, rail && name.starts_with("2G"));
        assert_eq!(pin.length_nm, 5_080_000);
        let shape = if body.style == 2 && enable.contains(&pad) {
            "inverted"
        } else {
            "line"
        };
        assert_eq!(pin.shape, shape, "{name} {number}");
    }
    if body.style == 2 {
        let visible = labels(body);
        for m in marks {
            assert!(visible.contains(m), "{name} {m}");
        }
    }
    Ok(())
}

#[test]
fn cern_analog_switches_keep_bilateral_paths_separate() -> Result<(), String> {
    let items = library("Standard Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("switches.tsm");
    for name in [
        "4051",
        "4051 [alt]",
        "4051_a",
        "4051_a [alt]",
        "4051_b",
        "4051_b [alt]",
        "4067",
        "4067_a",
        "4067_b",
        "4067_b [alt]",
        "MC14052B",
        "744052",
        "744053",
        "744053_a",
        "2G3157",
        "2G66",
        "743384",
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert_eq!(iec_prefix(symbol), Some("KFA"), "{name}");
        for unit in 1..=if name.starts_with("2G") { 2 } else { 1 } {
            let mut original = None;
            for (style, reference) in [(1, "IC1"), (2, "KFA1")] {
                let mut editor = crate::Editor::default();
                let state =
                    editor.place_model(&placement(item, unit, style)?, Point::new(50, 50))?;
                editor.save(&saved)?;
                let restored = crate::Editor::default().open(&saved)?;
                assert_eq!(state.parts, restored.parts);
                let part = &restored.parts[0];
                assert_eq!(part.label, reference);
                let body = library_symbol::embedded(part).ok_or("lost symbol")?;
                assert_eq!(body.style, style);
                contacts(body, name.trim_end_matches(" [alt]"), unit)?;
                if let Some(contacts) = &original {
                    assert_eq!(contacts, &part.pins);
                } else {
                    original = Some(part.pins.clone());
                }
                probe_groups(item, unit, style, &[], &saved, &[])?;
            }
        }
    }
    Ok(())
}
