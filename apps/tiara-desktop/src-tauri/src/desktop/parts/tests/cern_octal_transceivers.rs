use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture, placement};
use tiara_circuit::{library_symbol, schematic_document::Point};
use tiara_parts::drawing::Drawing;

// Ascending physical pad order, with ERC roles from the package pin tables.
fn package(name: &str) -> &'static str {
    match name {
        "74245" | "742245A" => {
            "DIR b:A0 b:A1 b:A2 b:A3 b:A4 b:A5 b:A6 b:A7 p:GND b:B7 b:B6 b:B5 b:B4 b:B3 b:B2 b:B1 b:B0 ~{OE} p:VCC"
        }
        "74245_a" => {
            "T/~{R} b:A0 b:A1 b:A2 b:A3 b:A4 b:A5 b:A6 b:A7 p:GND b:B7 b:B6 b:B5 b:B4 b:B3 b:B2 b:B1 b:B0 ~{OE} p:VCC"
        }
        "742245ABQ" => {
            "DIR b:A0 b:A1 b:A2 b:A3 b:A4 b:A5 b:A6 b:A7 p:GND b:B7 b:B6 b:B5 b:B4 b:B3 b:B2 b:B1 b:B0 ~{OE} p:VCC e:EP"
        }
        "74245_b" => {
            "DIR b:A1 b:A2 b:A3 b:A4 b:A5 b:A6 b:A7 b:A8 p:GND b:B8 b:B7 b:B6 b:B5 b:B4 b:B3 b:B2 b:B1 ~{OE} p:VCC"
        }
        "74245_c" => {
            "DIR b:A1 b:A2 b:A3 b:A4 b:A5 b:A6 b:A7 b:A8 p:GND b:B8 b:B7 b:B6 b:B5 b:B4 b:B3 b:B2 b:B1 ~{OE} p:VCC e:EP"
        }
        "74640" | "74642" => {
            "DIR b:A1 b:A2 b:A3 b:A4 b:A5 b:A6 b:A7 b:A8 p:GND b:B8 b:B7 b:B6 b:B5 b:B4 b:B3 b:B2 b:B1 ~{G} p:VCC"
        }
        "743245" => {
            "p:VCCA DIR b:A1 b:A2 b:A3 b:A4 b:A5 b:A6 b:A7 b:A8 p:GND p:GND p:GND b:B8 b:B7 b:B6 b:B5 b:B4 b:B3 b:B2 b:B1 ~{OE} n:NC p:VCCB"
        }
        "744245" => {
            "p:VCCA DIR b:A1 b:A2 b:A3 b:A4 b:A5 b:A6 b:A7 b:A8 p:GND p:GND p:GND b:B8 b:B7 b:B6 b:B5 b:B4 b:B3 b:B2 b:B1 ~{OE} p:VCCB p:VCCB"
        }
        "7425245" => {
            "b:A1 p:GND b:A2 b:A3 p:GND b:A4 b:A5 p:GND b:A6 b:A7 p:GND b:A8 ~{OE} b:B8 b:B7 p:VCC b:B6 b:B5 b:B4 b:B3 p:VCC b:B2 b:B1 DIR"
        }
        _ => unreachable!(),
    }
}
fn contacts(body: &Drawing, name: &str) -> Result<(), String> {
    assert_eq!(
        body.pins.len(),
        package(name).split_ascii_whitespace().count()
    );
    for (index, entry) in package(name).split_ascii_whitespace().enumerate() {
        let number = (index + 1).to_string();
        let (code, signal) = entry.split_once(':').unwrap_or(("", entry));
        let kind = match code {
            "p" => "power_in",
            "e" => "passive",
            "n" => "no_connect",
            "b" => "bidirectional",
            "" => "input",
            _ => unreachable!(),
        };
        check(body, &number, signal, kind)?;
        let pin = body.terminal(&number).ok_or("lost lead")?;
        assert_eq!(pin.length_nm, 5_080_000);
        assert!(!pin.hidden);
        let inv = signal.starts_with("~{")
            || signal.starts_with('B') && matches!(name, "74640" | "74642");
        assert_eq!(
            pin.shape,
            if body.style == 2 && inv {
                "inverted"
            } else {
                "line"
            },
            "{name} {number}"
        );
    }
    if body.style == 2 {
        let marks = labels(body);
        for m in ["EN1", "EN2", "1,~{2}", "1,2"] {
            assert!(marks.contains(&m), "{name} {m}");
        }
        assert_eq!(marks.contains(&"X/Y"), matches!(name, "743245" | "744245"));
        assert_eq!(marks.contains(&"30 Ω"), name.starts_with("742245"));
    }
    Ok(())
}

#[test]
fn cern_octal_transceivers_preserve_port_roles_and_enable_dependencies() -> Result<(), String> {
    let items = library("Standard Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("transceivers.tsm");
    for name in [
        "74245",
        "74245_a",
        "74245_b",
        "74245_c",
        "742245A",
        "742245ABQ",
        "74640",
        "74642",
        "743245",
        "744245",
        "7425245",
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        let code = if matches!(name, "743245" | "744245") {
            "TFC"
        } else {
            "KFC"
        };
        assert_eq!(iec_prefix(symbol), Some(code), "{name}");
        let mut original = None;
        for style in [1, 2] {
            let mut editor = crate::Editor::default();
            let state = editor.place_model(&placement(item, 1, style)?, Point::new(50, 50))?;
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
            contacts(body, name)?;
            if let Some(contacts) = &original {
                assert_eq!(contacts, &part.pins);
            } else {
                original = Some(part.pins.clone());
            }
            probe_groups(item, 1, style, &[], &saved, &[])?;
        }
    }
    Ok(())
}
