use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture, placement};
use tiara_circuit::{library_symbol, schematic_document::Point};
use tiara_parts::drawing::Drawing;

// Ascending physical pad order, with ERC roles from the package pin tables.
fn package(name: &str) -> &'static str {
    match name {
        "744514" => {
            "LE INA INB o:S7 o:S6 o:S5 o:S4 o:S3 o:S1 o:S2 o:S0 p:VSS o:S13 o:S12 o:S15 o:S14 o:S9 o:S8 o:S11 o:S10 INC IND INH p:VDD"
        }
        "744514_a" => {
            "LE A0 A1 o:Q7 o:Q6 o:Q5 o:Q4 o:Q3 o:Q1 o:Q2 o:Q0 p:GND o:Q13 o:Q12 o:Q15 o:Q14 o:Q9 o:Q8 o:Q11 o:Q10 A2 A3 ~{E} p:VCC"
        }
        "74151" => "I3 I2 I1 I0 o:Y o:~{Y} ~{E} p:GND S2 S1 S0 I7 I6 I5 I4 p:VCC",
        "74251" => "I3 I2 I1 I0 t:Y t:~{Y} ~{E} p:GND S2 S1 S0 I7 I6 I5 I4 p:VCC",
        "74153" => "1~{E} S1 1I3 1I2 1I1 1I0 o:1Y p:GND o:2Y 2I0 2I1 2I2 2I3 S0 2~{E} p:VCC",
        "74253" => "1~{E} S1 1I3 1I2 1I1 1I0 t:1Y p:GND t:2Y 2I0 2I1 2I2 2I3 S0 2~{E} p:VCC",
        "74157" => "S 1I0 1I1 o:1Y 2I0 2I1 o:2Y p:GND o:3Y 3I1 3I0 o:4Y 4I1 4I0 ~{E} p:VCC",
        "74157_a" => "~{A}/B 1A 1B o:1Y 2A 2B o:2Y p:GND o:3Y 3B 3A o:4Y 4B 4A ~{G} p:VCC",
        "74158" => {
            "S 1I0 1I1 o:1~{Y} 2I0 2I1 o:2~{Y} p:GND o:3~{Y} 3I1 3I0 o:4~{Y} 4I1 4I0 ~{E} p:VCC"
        }
        "74257" => "S 1I0 1I1 t:1Y 2I0 2I1 t:2Y p:GND t:3Y 3I1 3I0 t:4Y 4I1 4I0 ~{E} p:VCC",
        "7411257" => {
            "~{A}/B t:1Y t:2Y p:GND p:GND p:GND p:GND t:3Y t:4Y ~{OE} 4B 4A 3B 3A p:VCC p:VCC 2B 2A 1B 1A"
        }
        "743257" => {
            "S b:1B1 b:1B2 b:1A b:2B1 b:2B2 b:2A p:GND b:3A b:3B2 b:3B1 b:4A b:4B2 b:4B1 ~{OE} p:VCC"
        }
        _ => unreachable!(),
    }
}

fn inverted(name: &str, pad: usize) -> bool {
    match name {
        "744514" | "744514_a" => pad == 23,
        "74151" | "74251" => matches!(pad, 6 | 7),
        "74153" | "74253" => matches!(pad, 1 | 15),
        "74158" => matches!(pad, 4 | 7 | 9 | 12 | 15),
        "7411257" => pad == 10,
        _ => pad == 15,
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
            "o" => "output",
            "t" => "tri_state",
            "b" => "bidirectional",
            "" => "input",
            _ => unreachable!(),
        };
        check(body, &number, signal, kind)?;
        let pin = body.terminal(&number).ok_or("lost lead")?;
        assert_eq!(pin.length_nm, 5_080_000);
        assert!(!pin.hidden);
        let shape = if body.style == 2 && inverted(name, index + 1) {
            "inverted"
        } else {
            "line"
        };
        assert_eq!(pin.shape, shape, "{name} {number}");
    }
    if body.style == 2 {
        let marks = labels(body);
        let expected: &[&str] = match name {
            "744514" | "744514_a" => &["BIN/HEX", "C1", "1D", "EN", "15"],
            "74151" | "74251" => &["MUX", "G0/7", "EN", "7"],
            "74153" | "74253" => &["MUX", "G0/3", "EN4", "EN5", "4", "5"],
            "743257" => &["MDX", "2X0/1", "G2", "0/1", "0", "1"],
            _ => &["MUX", "G0/1", "EN", "0", "1"],
        };
        for m in expected {
            assert!(marks.contains(m), "{name} {m}");
        }
    }
    Ok(())
}

#[test]
fn cern_multiplexers_preserve_drivers_switch_paths_and_latch_controls() -> Result<(), String> {
    let items = library("Standard Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("multiplexers.tsm");
    for name in [
        "744514", "744514_a", "74151", "74153", "74157", "74157_a", "74158", "74251", "74253",
        "74257", "7411257", "743257",
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        let code = if name == "743257" { "KFA" } else { "KE" };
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
