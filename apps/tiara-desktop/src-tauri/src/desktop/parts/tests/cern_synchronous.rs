use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture, placement};
use tiara_circuit::{library_symbol, schematic_document::Point};
use tiara_parts::drawing::Drawing;

fn contact(
    body: &Drawing,
    number: &str,
    name: &str,
    role: &str,
    shape: &str,
) -> Result<(), String> {
    check(body, number, name, role)?;
    let pin = body.terminal(number).ok_or("lost contact")?;
    assert_eq!(pin.length_nm, 5_080_000);
    assert!(!pin.hidden);
    let standard = if matches!(name, "CLK" | "CP") && matches!(number, "2" | "14") {
        "clock"
    } else {
        "line"
    };
    assert_eq!(
        pin.shape,
        if body.style == 2 { shape } else { standard },
        "pad {number}"
    );
    Ok(())
}

fn fixed(body: &Drawing, asynchronous: bool) -> Result<(), String> {
    let [reset, load, ent, enp, clk, tc] = if asynchronous {
        ["~{CLR}", "~{LOAD}", "ENT", "ENP", "CLK", "RCO"]
    } else {
        ["~{SR}", "~{PE}", "CET", "CEP", "CP", "TC"]
    };
    contact(body, "1", reset, "input", "inverted")?;
    contact(body, "9", load, "input", "inverted")?;
    contact(body, "10", ent, "input", "line")?;
    contact(body, "7", enp, "input", "line")?;
    contact(body, "2", clk, "input", "clock")?;
    contact(body, "15", tc, "output", "line")?;
    if body.style == 2 {
        let marks = labels(body);
        assert_eq!(marks.contains(&"CT = 0"), asynchronous);
        assert_eq!(marks.contains(&"4CT = 0"), !asynchronous);
        assert!(marks.contains(&"2CT = 15") && marks.contains(&"C4 / ~{1},2,3+"));
    }
    Ok(())
}

fn reversible(body: &Drawing, bcd: bool) -> Result<(), String> {
    contact(body, "11", "~{LOAD}", "input", "inverted")?;
    if bcd {
        contact(body, "14", "CLK", "input", "clock")?;
        contact(body, "5", "D/~{U}", "input", "line")?;
        contact(body, "4", "~{CTEN}", "input", "inverted")?;
        contact(body, "13", "~{RCO}", "output", "inverted")?;
        contact(body, "12", "MAX/MIN", "output", "line")?;
    } else {
        contact(body, "14", "CLR", "input", "line")?;
        contact(body, "5", "UP", "input", "clock")?;
        contact(body, "4", "DOWN", "input", "clock")?;
        contact(body, "13", "~{BO}", "output", "inverted")?;
        contact(body, "12", "~{CO}", "output", "inverted")?;
    }
    if body.style == 2 {
        let marks = labels(body);
        let expected = if bcd {
            ["CTRDIV10", "G3", "4,1,~{3}", "~{2}(CT=9)Z4", "2(CT=0)Z4"]
        } else {
            ["CTR4", "G1", "G2", "~{1}CT = 15", "~{2}CT = 0"]
        };
        for t in expected {
            assert!(marks.contains(&t), "{t}");
        }
    }
    Ok(())
}

fn byte_counter(body: &Drawing) -> Result<(), String> {
    for (pad, signal) in [("12", "~{CEP}"), ("13", "~{CET}"), ("24", "~{PE}")] {
        contact(body, pad, signal, "input", "inverted")?;
    }
    contact(body, "11", "CP", "input", "clock")?;
    contact(body, "1", "U/~{D}", "input", "line")?;
    contact(body, "14", "~{TC}", "output", "inverted")?;
    if body.style == 2 {
        let marks = labels(body);
        assert!(marks.contains(&"2,3CT = 255") && marks.contains(&"~{2},3CT = 0"));
    }
    Ok(())
}

fn ecl(body: &Drawing, qfn: bool) -> Result<(), String> {
    for pad in ["1", "8", "13", "32"] {
        contact(body, pad, "VCC", "power_in", "line")?;
    }
    for pad in ["9", "28"] {
        contact(body, pad, "VEE", "power_in", "line")?;
    }
    if qfn {
        contact(body, "33", "EP", "power_in", "line")?;
        assert_eq!(body.bonds, [["9", "28", "33"]]);
    } else {
        assert!(body.terminal("33").is_none() && body.bonds.is_empty());
    }
    for (pad, signal) in [("22", "CLK"), ("23", "~{CLK}"), ("27", "MR"), ("7", "TCLD")] {
        contact(body, pad, signal, "input", "line")?;
    }
    contact(body, "26", "~{CE}", "input", "inverted")?;
    contact(body, "25", "~{PE}", "input", "inverted")?;
    // Table 3 gives COUT low and its complement high on an enabled count of 255.
    contact(body, "10", "COUT", "output", "inverted")?;
    contact(body, "11", "~{COUT}", "output", "line")?;
    contact(body, "12", "~{TC}", "output", "inverted")?;
    contact(body, "24", "VBB", "output", "non_logic")?;
    if body.style == 2 {
        let marks = labels(body);
        assert_eq!(marks.iter().filter(|&&s| s == "4,3").count(), 3);
        for text in [
            "CTR8",
            "(CT=255)Z4",
            "G3",
            "M1",
            "CT = 0",
            "&",
            "≥1",
            "[TCLD]",
            "C2 / ~{1},3+",
        ] {
            assert!(marks.contains(&text), "{text}");
        }
        assert_eq!(marks.contains(&"EP [VEE]"), qfn);
    }
    Ok(())
}

fn data(body: &Drawing, name: &str) -> Result<(), String> {
    let (inputs, outputs): (&[&str], &[&str]) = match name {
        "74161" | "74163" => (&["3", "4", "5", "6"], &["14", "13", "12", "11"]),
        "74190" | "74193" => (&["15", "1", "10", "9"], &["3", "2", "6", "7"]),
        "74269" => (
            &["23", "22", "21", "20", "18", "17", "16", "15"],
            &["2", "3", "4", "5", "6", "8", "9", "10"],
        ),
        _ => (
            &["21", "20", "19", "18", "17", "16", "15", "14"],
            &["29", "30", "31", "2", "3", "4", "5", "6"],
        ),
    };
    let marks = labels(body);
    for (bit, (&p, &q)) in inputs.iter().zip(outputs).enumerate() {
        let (signal, out) = if matches!(name, "74161" | "74190" | "74193") {
            let letter = ["A", "B", "C", "D"][bit];
            (letter.to_owned(), format!("Q{letter}"))
        } else {
            (format!("P{bit}"), format!("Q{bit}"))
        };
        contact(body, p, &signal, "input", "line")?;
        contact(body, q, &out, "output", "line")?;
        if body.style == 2 {
            assert!(marks.contains(&format!("[{}]", 1 << bit).as_str()));
            assert!(marks.contains(&bit.to_string().as_str()));
        }
    }
    Ok(())
}

#[test]
fn cern_synchronous_counters_keep_modes_contacts_and_internal_returns() -> Result<(), String> {
    let items = library("Standard Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("synchronous.tsm");
    for name in [
        "74161",
        "74163",
        "74190",
        "74193",
        "74269",
        "MC100EP016AFA",
        "MC100EP016AMN",
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        let qfn = name.ends_with("AMN");
        assert_eq!(iec_prefix(symbol), Some("KE"));
        let mut original = None;
        for (style, reference) in [(1, "IC1"), (2, "KE1")] {
            let mut editor = crate::Editor::default();
            let state = editor.place_model(&placement(item, 1, style)?, Point::new(50, 50))?;
            editor.save(&saved)?;
            let restored = crate::Editor::default().open(&saved)?;
            assert_eq!(state.parts, restored.parts);
            let part = &restored.parts[0];
            assert_eq!(part.label, reference);
            let body = library_symbol::embedded(part).ok_or("lost counter")?;
            assert_eq!(body.style, style);
            if name.starts_with("74") {
                let (vcc, gnd) = if name == "74269" {
                    ("19", "7")
                } else {
                    ("16", "8")
                };
                contact(body, vcc, "VCC", "power_in", "line")?;
                contact(body, gnd, "GND", "power_in", "line")?;
                assert!(body.bonds.is_empty());
            }
            match name {
                "74161" | "74163" => fixed(body, name == "74161")?,
                "74190" | "74193" => reversible(body, name == "74190")?,
                "74269" => byte_counter(body)?,
                _ => ecl(body, qfn)?,
            }
            data(body, name)?;
            if let Some(contacts) = &original {
                assert_eq!(contacts, &part.pins);
            } else {
                original = Some(part.pins.clone());
            }
            let groups: &[&[&str]] = if qfn { &[&["28", "33", "9"]] } else { &[] };
            probe_groups(item, 1, style, &[], &saved, groups)?;
        }
    }
    Ok(())
}
