use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture, placement};
use tiara_circuit::{library_symbol, schematic_document::Point};
use tiara_parts::drawing::Drawing;

// Ascending package order. For the dual packages B runs in reverse.
fn package(name: &str) -> &'static str {
    match name {
        "4555" => "1~{E} 1A0 1A1 1Y0 1Y1 1Y2 1Y3 GND 2Y3 2Y2 2Y1 2Y0 2A1 2A0 2~{E} VCC",
        "4556" => "~{E} A B ~{Q}0 ~{Q}1 ~{Q}2 ~{Q}3 GND ~{Q}3 ~{Q}2 ~{Q}1 ~{Q}0 B A ~{E} VCC",
        "74139" | "74139_a" => {
            "1~{E} 1A0 1A1 1~{Y0} 1~{Y1} 1~{Y2} 1~{Y3} GND 2~{Y3} 2~{Y2} 2~{Y1} 2~{Y0} 2A1 2A0 2~{E} VCC"
        }
        "74138" => "A B C ~{G}2A ~{G}2B G1 ~{Y}7 GND ~{Y}6 ~{Y}5 ~{Y}4 ~{Y}3 ~{Y}2 ~{Y}1 ~{Y}0 VCC",
        "74138ARSV" => {
            "A B C ~{G2A} ~{G2B} G1 ~{Y7} GND ~{Y6} ~{Y5} ~{Y4} ~{Y3} ~{Y2} ~{Y1} ~{Y0} VCC"
        }
        "74138_a" | "74138_a_Schmitt" => {
            "A0 A1 A2 ~{E}1 ~{E}2 E3 ~{Y}7 GND ~{Y}6 ~{Y}5 ~{Y}4 ~{Y}3 ~{Y}2 ~{Y}1 ~{Y}0 VCC"
        }
        "74138_b" => {
            "A0 A1 A2 ~{E}1 ~{E}2 E3 ~{O}7 GND ~{O}6 ~{O}5 ~{O}4 ~{O}3 ~{O}2 ~{O}1 ~{O}0 VCC"
        }
        "74238" => "A0 A1 A2 ~{E}1 ~{E}2 E3 Y7 GND Y6 Y5 Y4 Y3 Y2 Y1 Y0 VCC",
        "74154" => {
            "~{Y0} ~{Y1} ~{Y2} ~{Y3} ~{Y4} ~{Y5} ~{Y6} ~{Y7} ~{Y8} ~{Y9} ~{Y10} GND ~{Y11} ~{Y12} ~{Y13} ~{Y14} ~{Y15} ~{E0} ~{E1} A3 A2 A1 A0 VCC"
        }
        _ => unreachable!(),
    }
}

fn contacts(body: &Drawing, name: &str, unit: u16, dual: bool) -> Result<(), String> {
    for (index, signal) in package(name).split_ascii_whitespace().enumerate() {
        let pad = index + 1;
        let number = pad.to_string();
        if dual && (unit == 2) != (9..=15).contains(&pad) {
            assert!(body.terminal(&number).is_none());
            continue;
        }
        let output = if dual {
            matches!(pad,4..=7|9..=12)
        } else if name == "74154" {
            matches!(pad,1..=11|13..=17)
        } else {
            matches!(pad, 7 | 9..=15)
        };
        let rail = matches!(signal, "VCC" | "GND");
        let kind = if rail {
            "power_in"
        } else if output {
            "output"
        } else {
            "input"
        };
        check(body, &number, signal, kind)?;
        let pin = body.terminal(&number).ok_or("lost lead")?;
        assert_eq!(pin.length_nm, 5_080_000);
        assert_eq!(pin.hidden, dual && rail);
        let shape = if body.style == 2 && signal.contains('~') {
            "inverted"
        } else {
            "line"
        };
        assert_eq!(pin.shape, shape, "{name} {number}");
    }
    if body.style == 2 {
        let marks = labels(body);
        let (code, width) = if dual {
            ("BIN/4", 4)
        } else if name == "74154" {
            ("BIN/HEX", 16)
        } else {
            ("BIN/OCT", 8)
        };
        assert!(marks.contains(&code) && marks.contains(&"EN"));
        assert_eq!(marks.contains(&"&"), !dual);
        for i in 0..width {
            assert!(marks.contains(&i.to_string().as_str()));
        }
    }
    Ok(())
}

#[test]
fn cern_decoders_keep_enables_and_one_of_n_outputs() -> Result<(), String> {
    let items = library("Standard Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("decoders.tsm");
    for name in [
        "4555",
        "4556",
        "74138",
        "74138ARSV",
        "74138_a",
        "74138_a_Schmitt",
        "74138_b",
        "74139",
        "74139_a",
        "74154",
        "74238",
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert_eq!(iec_prefix(symbol), Some("KE"), "{name}");
        let dual = matches!(name, "4555" | "4556" | "74139" | "74139_a");
        for unit in 1..=if dual { 2 } else { 1 } {
            let mut original = None;
            for (style, reference) in [(1, "IC1"), (2, "KE1")] {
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
                contacts(body, name, unit, dual)?;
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
