use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture, placement};
use tiara_circuit::{library_symbol, schematic_document::Point};
use tiara_parts::drawing::Drawing;

// Ascending physical pad order, with ERC roles from the package pin tables.
fn package(name: &str) -> &'static str {
    match name {
        "6425244" | "7425244" | "6425244_a" => {
            "1Y1 GND 1Y2 1Y3 GND 1Y4 2Y1 GND 2Y2 2Y3 GND 2Y4 ~{2OE} 2A4 2A3 VCC 2A2 2A1 1A4 1A3 VCC 1A2 1A1 ~{1OE}"
        }
        "7416244" | "7416244_a" => {
            "1~{OE} 1Y1 1Y2 GND 1Y3 1Y4 VCC 2Y1 2Y2 GND 2Y3 2Y4 3Y1 3Y2 GND 3Y3 3Y4 VCC 4Y1 4Y2 GND 4Y3 4Y4 4~{OE} 3~{OE} 4A4 4A3 GND 4A2 4A1 VCC 3A4 3A3 GND 3A2 3A1 2A4 2A3 GND 2A2 2A1 VCC 1A4 1A3 GND 1A2 1A1 2~{OE}"
        }
        "74162245" => {
            "T/~{R}1 B0 B1 GND B2 B3 VCC B4 B5 GND B6 B7 B8 B9 GND B10 B11 VCC B12 B13 GND B14 B15 T/~{R}2 2~{OE} A15 A14 GND A13 A12 VCC A11 A10 GND A9 A8 A7 A6 GND A5 A4 VCC A3 A2 GND A1 A0 1~{OE}"
        }
        "7416245" | "7416245_a" => {
            "1DIR 1B1 1B2 GND 1B3 1B4 VCC 1B5 1B6 GND 1B7 1B8 2B1 2B2 GND 2B3 2B4 VCC 2B5 2B6 GND 2B7 2B8 2DIR 2~{OE} 2A8 2A7 GND 2A6 2A5 VCC 2A4 2A3 GND 2A2 2A1 1A8 1A7 GND 1A6 1A5 VCC 1A4 1A3 GND 1A2 1A1 1~{OE}"
        }
        "74164245" | "74164245_a" => {
            "1DIR 1B1 1B2 GND 1B3 1B4 VCCB 1B5 1B6 GND 1B7 1B8 2B1 2B2 GND 2B3 2B4 VCCB 2B5 2B6 GND 2B7 2B8 2DIR 2~{OE} 2A8 2A7 GND 2A6 2A5 VCCA 2A4 2A3 GND 2A2 2A1 1A8 1A7 GND 1A6 1A5 VCCA 1A4 1A3 GND 1A2 1A1 1~{OE}"
        }
        "74162373" | "7416373" => {
            "1~{OE} 1Q1 1Q2 GND 1Q3 1Q4 VCC 1Q5 1Q6 GND 1Q7 1Q8 2Q1 2Q2 GND 2Q3 2Q4 VCC 2Q5 2Q6 GND 2Q7 2Q8 2~{OE} 2LE 2D8 2D7 GND 2D6 2D5 VCC 2D4 2D3 GND 2D2 2D1 1D8 1D7 GND 1D6 1D5 VCC 1D4 1D3 GND 1D2 1D1 1LE"
        }
        "7416374" => {
            "1~{OE} 1Q1 1Q2 GND 1Q3 1Q4 VCC 1Q5 1Q6 GND 1Q7 1Q8 2Q1 2Q2 GND 2Q3 2Q4 VCC 2Q5 2Q6 GND 2Q7 2Q8 2~{OE} 2CLK 2D8 2D7 GND 2D6 2D5 VCC 2D4 2D3 GND 2D2 2D1 1D8 1D7 GND 1D6 1D5 VCC 1D4 1D3 GND 1D2 1D1 1CLK"
        }
        "7416646DL" => {
            "1DIR 1CLKAB 1SAB GND 1A1 1A2 VCC 1A3 1A4 1A5 GND 1A6 1A7 1A8 2A1 2A2 2A3 GND 2A4 2A5 2A6 VCC 2A7 2A8 GND 2SAB 2CLKAB 2DIR 2~{OE} 2CLKBA 2SBA GND 2B8 2B7 VCC 2B6 2B5 2B4 GND 2B3 2B2 2B1 1B8 1B7 1B6 GND 1B5 1B4 1B3 VCC 1B2 1B1 GND 1SBA 1CLKBA 1~{OE}"
        }
        _ => unreachable!(),
    }
}
fn units(name: &str) -> u16 {
    match name {
        "6425244" | "7425244" | "7416245_a" | "74164245_a" => 2,
        "7416244_a" => 4,
        _ => 1,
    }
}
fn contacts(body: &Drawing, name: &str, unit: u16) -> Result<(), String> {
    let split = units(name) > 1;
    let driver = matches!(
        name,
        "6425244" | "7425244" | "6425244_a" | "7416244" | "7416244_a"
    );
    let mut count = 0;
    for (index, entry) in package(name).split_ascii_whitespace().enumerate() {
        let rail = matches!(entry, "GND" | "VCC" | "VCCA" | "VCCB");
        let enable = entry.contains("OE");
        let signal = if split && !rail {
            let bank = entry.trim_start_matches("~{").as_bytes()[0] - b'0';
            if u16::from(bank) != unit {
                continue;
            }
            if enable { "~{OE}" } else { &entry[1..] }
        } else {
            entry
        };
        count += 1;
        let number = (index + 1).to_string();
        let kind = if rail {
            "power_in"
        } else if entry.contains(['Y', 'Q']) {
            "tri_state"
        } else if !driver
            && signal
                .trim_start_matches(|c: char| c.is_ascii_digit())
                .starts_with(['A', 'B'])
        {
            "bidirectional"
        } else {
            "input"
        };
        check(body, &number, signal, kind)?;
        let pin = body.terminal(&number).ok_or("lost lead")?;
        assert_eq!(pin.length_nm, 5_080_000);
        assert_eq!(pin.hidden, split && rail);
        let shape = if signal.contains("CLK") {
            "clock"
        } else if body.style == 2 && enable {
            "inverted"
        } else {
            "line"
        };
        assert_eq!(pin.shape, shape, "{name} {number}");
    }
    assert_eq!(body.pins.len() + body.supplies.len(), count);
    if body.style == 2 {
        let marks = labels(body);
        let expected: &[&str] = match name {
            "6425244" | "7425244" | "7416244_a" => &["EN"],
            "6425244_a" => &["EN1", "EN2", "1", "2"],
            "7416244" => &["EN1", "EN2", "EN3", "EN4"],
            "74162373" | "7416373" | "7416374" => &["EN1", "C2", "2D", "EN3", "C4", "4D"],
            "7416646DL" => &[
                "EN1", "EN2", "C3", "G4", "C5", "G6", "EN7", "EN8", "C9", "G10", "C11", "G12",
                "3D", "5D", "9D", "11D", "~{4}", "~{6}", "~{10}", "~{12}",
            ],
            _ if split => &["EN1", "EN2", "1,~{2}", "1,2"],
            _ => &["EN1", "EN2", "1,~{2}", "1,2", "EN3", "EN4", "3,~{4}", "3,4"],
        };
        for m in expected {
            assert!(marks.contains(m), "{name} {m}");
        }
        assert_eq!(marks.contains(&"X/Y"), name.starts_with("74164245"));
    }
    Ok(())
}

#[test]
fn cern_wide_bus_keeps_supply_domains_and_level_sensitive_controls() -> Result<(), String> {
    let items = library("Standard Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("wide_bus.tsm");
    for name in [
        "6425244",
        "6425244_a",
        "7425244",
        "7416244",
        "7416244_a",
        "74162245",
        "7416245",
        "7416245_a",
        "74164245",
        "74164245_a",
        "74162373",
        "7416373",
        "7416374",
        "7416646DL",
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        let code = match name {
            "74162373" | "7416373" | "7416374" => "CF",
            "74164245" | "74164245_a" => "TFC",
            _ => "KFC",
        };
        assert_eq!(iec_prefix(symbol), Some(code), "{name}");
        for unit in 1..=units(name) {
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
