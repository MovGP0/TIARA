use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture, placement};
use tiara_circuit::{library_symbol, schematic_document::Point};
use tiara_parts::drawing::Drawing;

// Ascending physical pad order, with ERC roles from the package pin tables.
fn package(name: &str) -> &'static str {
    match name {
        "7416210" => {
            "n:NC b:1A1 b:1A2 b:1A3 b:1A4 b:1A5 b:1A6 p:GND b:1A7 b:1A8 b:1A9 b:1A10 b:2A1 b:2A2 p:VCC b:2A3 p:GND b:2A4 b:2A5 b:2A6 b:2A7 b:2A8 b:2A9 b:2A10 b:2B10 b:2B9 b:2B8 b:2B7 b:2B6 b:2B5 b:2B4 p:GND b:2B3 b:2B2 b:2B1 b:1B10 b:1B9 b:1B8 b:1B7 b:1B6 p:GND b:1B5 b:1B4 b:1B3 b:1B2 b:1B1 2~{OE} 1~{OE}"
        }
        "7416233" | "7416233_a" => {
            "b:1A b:2B1 b:2B2 b:3A b:4B1 b:4B2 b:5A b:6B1 b:6B2 b:7A b:8B1 b:8B2 p:GND p:VCC b:9A b:10B1 b:10B2 b:11A b:12B1 b:12B2 b:13A b:14B1 b:14B2 b:15A b:16B1 b:16B2 TEST1 TEST2 SEL2 SEL1 b:16A b:15B2 b:15B1 b:14A b:13B2 b:13B1 b:12A b:11B2 b:11B1 b:10A b:9B2 b:9B1 p:VCC p:GND b:8A b:7B2 b:7B1 b:6A b:5B2 b:5B1 b:4A b:3B2 b:3B1 b:2A b:1B2 b:1B1"
        }
        "74126" | "74126_Schmitt" => "1OE 1A t:1Y 2OE 2A t:2Y p:GND t:3Y 3A 3OE t:4Y 4A 4OE p:VCC",
        "74126_a" => "OE A t:Y OE A t:Y p:GND t:Y A OE t:Y A OE p:VCC",
        "744T125" => "~{1OE} 1A t:1Y ~{2OE} 2A t:2Y p:GND t:3Y 3A ~{3OE} t:4Y 4A ~{4OE} p:VCC",
        "749125" => "CONT A1 A2 A3 A4 A5 p:GND ~{G} o:~{Y5} t:Y4 t:Y3 t:Y2 t:Y1 p:VCC",
        "74827" | "74827_a" => {
            "~{OE1} A1 A2 A3 A4 A5 A6 A7 A8 A9 A10 p:GND ~{OE2} t:Y10 t:Y9 t:Y8 t:Y7 t:Y6 t:Y5 t:Y4 t:Y3 t:Y2 t:Y1 p:VCC"
        }
        "74828" | "74828_a" => {
            "~{OE1} A1 A2 A3 A4 A5 A6 A7 A8 A9 A10 p:GND ~{OE2} t:~{Y10} t:~{Y9} t:~{Y8} t:~{Y7} t:~{Y6} t:~{Y5} t:~{Y4} t:~{Y3} t:~{Y2} t:~{Y1} p:VCC"
        }
        "74854" => {
            "~{1OE} 1A 2A 3A 4A 5A 6A 7A 8A p:GND t:8Y t:7Y t:6Y t:5Y t:4Y t:3Y t:2Y t:1Y ~{2OE} p:VCC"
        }
        "74854_a" => {
            "~{1OE} 1A 2A 3A 4A 5A 6A 7A 8A p:GND t:8Y t:7Y t:6Y t:5Y t:4Y t:3Y t:2Y t:1Y ~{2OE} p:VCC e:EP"
        }
        _ => unreachable!(),
    }
}
fn section(name: &str, pad: usize) -> u16 {
    match name {
        "74126_a" => match pad {
            4..=6 => 2,
            8..=10 => 3,
            11..=13 => 4,
            _ => 1,
        },
        "7416233_a" if matches!(pad,15..=26|28|29|31..=44) => 2,
        _ => 1,
    }
}
fn contacts(body: &Drawing, name: &str, unit: u16) -> Result<(), String> {
    let mut count = 0;
    for (index, entry) in package(name).split_ascii_whitespace().enumerate() {
        if section(name, index + 1) != unit {
            continue;
        }
        count += 1;
        let number = (index + 1).to_string();
        let (code, signal) = entry.split_once(':').unwrap_or(("", entry));
        let kind = match code {
            "n" => "no_connect",
            "e" => "passive",
            "p" => "power_in",
            "o" => "output",
            "t" => "tri_state",
            "b" => "bidirectional",
            "" => "input",
            _ => unreachable!(),
        };
        check(body, &number, signal, kind)?;
        let pin = body.terminal(&number).ok_or("lost lead")?;
        assert_eq!(pin.length_nm, 5_080_000);
        assert_eq!(pin.hidden, name == "74126_a" && code == "p");
        let inverted =
            signal.starts_with("~{") || signal.ends_with("~{OE}") || name == "749125" && index == 0;
        assert_eq!(
            pin.shape,
            if body.style == 2 && inverted {
                "inverted"
            } else {
                "line"
            },
            "{name} {number}"
        );
    }
    assert_eq!(
        body.supplies.len(),
        if name == "74126_a" && unit == 1 { 2 } else { 0 }
    );
    assert_eq!(body.pins.len() + body.supplies.len(), count);
    if body.style == 2 {
        let marks = labels(body);
        let expected: &[&str] = match (name, unit) {
            ("7416210", _) => &["X1", "X2", "NC"],
            ("7416233", _) => &["MDX", "X0/1", "X0/X1", "X2/3", "X2/X3"],
            ("7416233_a", 1) => &["MDX", "X0/1", "X0/X1"],
            ("7416233_a", _) => &["MDX", "X2/3", "X2/X3"],
            ("74126_a", _) => &["EN"],
            ("74126" | "74126_Schmitt", _) => &["EN1", "EN2", "EN3", "EN4"],
            ("744T125", _) => &["EN", "X/Y"],
            ("749125", _) => &["N1", "EN2"],
            ("74854_a", _) => &["&", "EN", "EP [GND/open]"],
            _ => &["&", "EN"],
        };
        for m in expected {
            assert!(marks.contains(m), "{name} {m}");
        }
    }
    Ok(())
}

#[test]
fn cern_bus_buffers_preserve_enable_polarity_and_switch_banks() -> Result<(), String> {
    let items = library("Standard Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("buffers.tsm");
    for name in [
        "7416210",
        "7416233",
        "7416233_a",
        "74126",
        "74126_a",
        "74126_Schmitt",
        "744T125",
        "749125",
        "74827",
        "74827_a",
        "74828",
        "74828_a",
        "74854",
        "74854_a",
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        let code = match name {
            "7416210" | "7416233" | "7416233_a" => "KFA",
            "744T125" => "TFC",
            _ => "KFC",
        };
        assert_eq!(iec_prefix(symbol), Some(code), "{name}");
        for unit in 1..=match name {
            "74126_a" => 4,
            "7416233_a" => 2,
            _ => 1,
        } {
            let mut original = None;
            for style in [1, 2] {
                let mut editor = crate::Editor::default();
                let state =
                    editor.place_model(&placement(item, unit, style)?, Point::new(50, 50))?;
                editor.save(&saved)?;
                let restored = crate::Editor::default().open(&saved)?;
                assert_eq!(state.parts, restored.parts);
                let part = &restored.parts[0];
                assert_eq!(
                    part.label,
                    format!("{}1", if style == 1 { "IC" } else { code })
                );
                let body = library_symbol::embedded(part).ok_or("lost symbol")?;
                assert_eq!(body.style, style);
                contacts(body, name, unit)?;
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
