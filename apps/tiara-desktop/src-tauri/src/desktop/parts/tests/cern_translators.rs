use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture, placement};
use tiara_circuit::{library_symbol, schematic_document::Point};
use tiara_parts::drawing::Drawing;

// Ascending physical pad order, with ERC roles from the package pin tables.
fn package(name: &str) -> &'static str {
    match name {
        "742T245" => "DIR2 ~{OE} GND B2 B1 VCCB VCCA A1 A2 DIR1",
        "742T45" => "VCCA A1 A2 GND DIR B2 B1 VCCB",
        "744T245" => "VCCA 1DIR 2DIR 1A1 1A2 2A1 2A2 GND GND 2B2 2B1 1B2 1B1 2~{OE} 1~{OE} VCCB",
        "744T245_a" => "1~{OE} VCCB VCCA 1DIR 2DIR 1A1 1A2 2A1 2A2 GND GND 2B2 2B1 1B2 1B1 2~{OE}",
        "748T245" | "748T245_Schmitt" => {
            "VCCA DIR A1 A2 A3 A4 A5 A6 A7 A8 GND GND GND B8 B7 B6 B5 B4 B3 B2 B1 ~{OE} VCCB VCCB"
        }
        "74AXC8T245" => {
            "VCCA DIR1 A1 A2 A3 A4 A5 A6 A7 A8 DIR2 GND GND B8 B7 B6 B5 B4 B3 B2 B1 ~{OE} VCCB VCCB"
        }
        "7416T245" => {
            "1DIR 1B1 1B2 GND 1B3 1B4 VCCB 1B5 1B6 GND 1B7 1B8 2B1 2B2 GND 2B3 2B4 VCCB 2B5 2B6 GND 2B7 2B8 2DIR 2~{OE} 2A8 2A7 GND 2A6 2A5 VCCA 2A4 2A3 GND 2A2 2A1 1A8 1A7 GND 1A6 1A5 VCCA 1A4 1A3 GND 1A2 1A1 1~{OE}"
        }
        // ZQL rows A through K skip I. The central E3, E4, F3 and F4 sites are vacant.
        "7420T245ZQL" => {
            "1B1 1B2 1DIR 1~{OE} 1A2 1A1 1B3 1B4 GND GND 1A4 1A3 1B5 1B6 VCCB VCCA 1A6 1A5 1B7 1B8 GND GND 1A8 1A7 1B9 1B10 1A10 1A9 2B1 2B2 2A2 2A1 2B3 2B4 GND GND 2A4 2A3 2B5 2B6 VCCB VCCA 2A6 2A5 2B7 2B8 GND GND 2A8 2A7 2B9 2B10 2DIR 2~{OE} 2A10 2A9"
        }
        _ => unreachable!(),
    }
}
fn contacts(body: &Drawing, name: &str) -> Result<(), String> {
    assert_eq!(
        body.pins.len(),
        package(name).split_ascii_whitespace().count()
    );
    let mut balls = "ABCDEFGHJK".chars().flat_map(|row| {
        (1..=6)
            .filter(move |col| !matches!((row, *col), ('E' | 'F', 3 | 4)))
            .map(move |col| format!("{row}{col}"))
    });
    for (index, signal) in package(name).split_ascii_whitespace().enumerate() {
        let number = if name == "7420T245ZQL" {
            balls.next().ok_or("missing ball")?
        } else {
            (index + 1).to_string()
        };
        let kind = if matches!(signal, "GND" | "VCCA" | "VCCB") {
            "power_in"
        } else if signal.contains("DIR") || signal.contains("OE") {
            "input"
        } else {
            "bidirectional"
        };
        check(body, &number, signal, kind)?;
        let pin = body.terminal(&number).ok_or("lost lead")?;
        assert_eq!(pin.length_nm, 5_080_000);
        assert!(!pin.hidden);
        assert_eq!(
            pin.shape,
            if body.style == 2 && signal.contains("OE") {
                "inverted"
            } else {
                "line"
            },
            "{name} {number}"
        );
    }
    if body.style == 2 {
        let marks = labels(body);
        let expected: &[&str] = match name {
            "742T45" => &["EN1", "~{1}", "1"],
            "742T245" => &["EN1", "EN2", "EN3", "1,~{2}", "1,2", "1,~{3}", "1,3"],
            "74AXC8T245" => &["EN1", "EN2/3EN4", "N3", "1,~{2}", "1,2", "1,~{4}", "1,4"],
            "748T245" | "748T245_Schmitt" => &["EN1", "EN2", "1,~{2}", "1,2"],
            _ => &["EN1", "EN2", "EN3", "EN4", "1,~{2}", "1,2", "3,~{4}", "3,4"],
        };
        for m in expected {
            assert!(marks.contains(m), "{name} {m}");
        }
        assert!(marks.contains(&"X/Y"));
    }
    Ok(())
}

#[test]
fn cern_translators_keep_bank_controls_and_package_contacts() -> Result<(), String> {
    let items = library("Standard Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("translators.tsm");
    for name in [
        "742T245",
        "742T45",
        "744T245",
        "744T245_a",
        "748T245",
        "748T245_Schmitt",
        "74AXC8T245",
        "7416T245",
        "7420T245ZQL",
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        let code = "TFC";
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
