use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture, placement};
use tiara_circuit::{library_symbol, schematic_document::Point};
use tiara_parts::drawing::Drawing;

// Package pin order. A letter distinguishes the ERC role independently of the name.
fn package(name: &str) -> &'static str {
    match name {
        "4585" => {
            "B2 A2 o:A=B_OUT A>B_IN A<B_IN A=B_IN A1 p:VSS B1 A0 B0 o:A<B_OUT o:A>B_OUT B3 A3 p:VDD"
        }
        "74682" | "74684" => {
            "o:~{P>Q} P0 Q0 P1 Q1 P2 Q2 P3 Q3 p:GND P4 Q4 P5 Q5 P6 Q6 P7 Q7 o:~{P=Q} p:VCC"
        }
        "74688" => "~{OE} P0 Q0 P1 Q1 P2 Q2 P3 Q3 p:GND P4 Q4 P5 Q5 P6 Q6 P7 Q7 o:~{P=Q} p:VCC",
        "74283" => "o:S1 B1 A1 o:S0 A0 B0 CIN p:GND o:COUT o:S3 B3 A3 o:S2 A2 B2 p:VCC",
        "74148" => "4 5 6 7 EI o:A2 o:A1 p:GND o:A0 0 1 2 3 o:GS o:EO p:VCC",
        "74348" => "4 5 6 7 EI t:A2 t:A1 p:GND t:A0 0 1 2 3 o:GS o:EO p:VCC",
        "744511" => "B C ~{LT} ~{BI} ~{LE} D A p:GND o:e o:d o:c o:b o:a o:g o:f p:VCC",
        "7447" => {
            "B C ~{LT} b:~{BI}/~{RBO} ~{RBI} D A p:GND d:~{e} d:~{d} d:~{c} d:~{b} d:~{a} d:~{g} d:~{f} p:VCC"
        }
        "4543" => "~{LE} D2 D1 D3 D0 PH BL p:VSS o:Qa o:Qb o:Qc o:Qd o:Qe o:Qg o:Qf p:VDD",
        _ => unreachable!(),
    }
}

fn inverted(name: &str, number: usize) -> bool {
    match name {
        "74682" | "74684" | "74688" => matches!(number, 1 | 19),
        "74148" | "74348" => !matches!(number, 8 | 16),
        "744511" => matches!(number, 3 | 5),
        "7447" => matches!(number, 3 | 5 | 9..=15),
        "4543" => number == 7,
        _ => false,
    }
}

fn contacts(body: &Drawing, name: &str) -> Result<(), String> {
    for (index, entry) in package(name).split_ascii_whitespace().enumerate() {
        let number = (index + 1).to_string();
        let (code, signal) = entry.split_once(':').unwrap_or(("", entry));
        let kind = match code {
            "p" => "power_in",
            "o" => "output",
            "t" => "tri_state",
            "d" => "open_collector",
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
            "4585" => &["COMP", "P [A]", "Q [B]", ">", "=", "<", "P>Q", "P=Q", "P<Q"],
            "74682" | "74684" => &["COMP", "P", "Q", "P>Q", "P=Q"],
            "74688" => &["COMP", "G1", "1P=Q"],
            "74283" => &["Σ", "CI", "CO", "P0", "P3", "Q0", "Q3"],
            "74148" => &["HPRI/BIN", "Gα", "Z18", "18,α", "~{18},α", "0α", "2α"],
            "74348" => &["HPRI/BIN", "Gα", "Z18", "18,αENβ", "~{18},α", "0β", "2β"],
            "744511" => &["BCD/7SEG", "C1", "G21 [BI]", "V20", "a21,20"],
            "7447" => &[
                "BIN/7SEG", "G21", "Z22", "V20/Z23", "22", "~{23}", "CT = 0", "a20,21",
            ],
            "4543" => &["BCD/7SEG", "C1 [LE]", "G21", "N22", "a21,22"],
            _ => unreachable!(),
        };
        for m in expected {
            assert!(marks.contains(m), "{name} {m}");
        }
        assert_eq!(marks.contains(&"[100 kΩ]"), name == "74682");
    }
    Ok(())
}

#[test]
fn cern_arithmetic_keeps_cascade_enable_and_segment_roles() -> Result<(), String> {
    let items = library("Standard Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("arithmetic.tsm");
    for name in [
        "4585", "74682", "74684", "74688", "74283", "74148", "74348", "744511", "7447", "4543",
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert_eq!(iec_prefix(symbol), Some("KE"), "{name}");
        let mut original = None;
        for (style, reference) in [(1, "IC1"), (2, "KE1")] {
            let mut editor = crate::Editor::default();
            let state = editor.place_model(&placement(item, 1, style)?, Point::new(50, 50))?;
            editor.save(&saved)?;
            let restored = crate::Editor::default().open(&saved)?;
            assert_eq!(state.parts, restored.parts);
            let part = &restored.parts[0];
            assert_eq!(part.label, reference);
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
