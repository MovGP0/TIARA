use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture, placement};
use tiara_circuit::{library_symbol, schematic_document::Point};
use tiara_parts::drawing::Drawing;

fn controls(body: &Drawing, name: &str) -> Result<(), String> {
    let clear = matches!(name, "74174" | "74175" | "74273");
    let small = matches!(name, "74174" | "74175");
    let edge = clear || name.starts_with("74374");
    let clock = if small { "9" } else { "11" };
    let (control, gate) = match name {
        "74174" | "74175" => ("~{CLR}", "CLK"),
        "74273" => ("~{MR}", "CP"),
        "74373_a" => ("~{OC}", "C"),
        "74374_a" => ("~{OC}", "CLK"),
        "74374" => ("~{OE}", "CLK"),
        _ => ("~{OE}", "LE"),
    };
    check(body, "1", control, "input")?;
    check(body, clock, gate, "input")?;
    check(body, if small { "16" } else { "20" }, "VCC", "power_in")?;
    check(body, if small { "8" } else { "10" }, "GND", "power_in")?;
    if name == "74573_b" {
        check(body, "21", "EP", "passive")?;
    } else {
        assert!(body.terminal("21").is_none());
    }
    assert!(body.bonds.is_empty());
    let iec = body.style == 2;
    assert_eq!(
        body.terminal("1").ok_or("lost clear or enable")?.shape,
        if iec { "inverted" } else { "line" }
    );
    assert_eq!(
        body.terminal(clock)
            .ok_or("lost clock or latch gate")?
            .shape,
        if edge && (iec || name == "74273") {
            "clock"
        } else {
            "line"
        }
    );
    if iec {
        let marks = labels(body);
        assert!(marks.contains(&"C1"));
        assert!(marks.contains(&if clear { "R" } else { "EN2" }));
    }
    Ok(())
}

fn channels(body: &Drawing, name: &str) -> Result<(), String> {
    let (data, out): (&[&str], &[&str]) = match name {
        "74174" => (
            &["3", "4", "6", "11", "13", "14"],
            &["2", "5", "7", "10", "12", "15"],
        ),
        "74175" => (&["4", "5", "12", "13"], &["2", "7", "10", "15"]),
        "74573" | "74573_a" | "74573_b" => (
            &["2", "3", "4", "5", "6", "7", "8", "9"],
            &["19", "18", "17", "16", "15", "14", "13", "12"],
        ),
        _ => (
            &["3", "4", "7", "8", "13", "14", "17", "18"],
            &["2", "5", "6", "9", "12", "15", "16", "19"],
        ),
    };
    let plain = matches!(name, "74174" | "74175" | "74273");
    let before = matches!(name, "74174" | "74175" | "74373_a" | "74374" | "74374_a");
    let zero = matches!(name, "74273" | "74573_a");
    let nets = if plain { "output" } else { "tri_state" };
    for (i, (input, q)) in data.iter().zip(out).enumerate() {
        let channel = i + usize::from(!zero);
        let signal = |letter| {
            if before {
                format!("{channel}{letter}")
            } else {
                format!("{letter}{channel}")
            }
        };
        check(body, input, &signal('D'), "input")?;
        check(body, q, &signal('Q'), nets)?;
        assert_eq!(body.terminal(q).ok_or("lost true output")?.shape, "line");
        if name == "74175" {
            let inv = ["3", "6", "11", "14"][i];
            check(body, inv, &format!("{channel}~{{Q}}"), "output")?;
            assert_eq!(
                body.terminal(inv).ok_or("lost complement")?.shape,
                if body.style == 2 { "inverted" } else { "line" }
            );
        }
    }
    if body.style == 2 {
        let marks = labels(body);
        assert_eq!(marks.iter().filter(|t| **t == "1D").count(), data.len());
        assert_eq!(
            marks.iter().filter(|t| **t == "2").count(),
            if plain { 0 } else { data.len() }
        );
    }
    Ok(())
}
#[test]
fn cern_parallel_registers_keep_storage_mode_and_output_polarity() -> Result<(), String> {
    let items = library("Standard Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("register.tsm");
    for name in [
        "74174", "74175", "74273", "74373", "74373_a", "74374", "74374_a", "74573", "74573_a",
        "74573_b",
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert_eq!(iec_prefix(symbol), Some("CF"), "{name}");
        let mut original = None;
        for (style, reference) in [(1, "IC1"), (2, "CF1")] {
            let mut editor = crate::Editor::default();
            let state = editor.place_model(&placement(item, 1, style)?, Point::new(50, 50))?;
            editor.save(&saved)?;
            let restored = crate::Editor::default().open(&saved)?;
            assert_eq!(state.parts, restored.parts);
            let part = &restored.parts[0];
            assert_eq!(part.label, reference);
            let body = library_symbol::embedded(part).ok_or("lost register")?;
            assert_eq!(body.style, style);
            controls(body, name)?;
            channels(body, name)?;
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
