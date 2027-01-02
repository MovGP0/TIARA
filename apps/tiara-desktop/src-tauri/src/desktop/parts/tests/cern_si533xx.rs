use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_unit;
use super::{Asset, Fixture, placement};
use tiara_circuit::schematic_document::Point;
use tiara_parts::drawing::Drawing;

// Si5330x Rev. 1.0 sections 5.1, 5.2 and 5.8 and Si5334x Rev. 1.2 section 5.1.
fn pairs(body: &Drawing, contacts: &[(&str, &str)], single: bool) -> Result<(), String> {
    for (index, &(p, n)) in contacts.iter().enumerate() {
        let a = format!("Q{index}{}", if single { "_SE1" } else { "" });
        let b = format!("Q{index}{}", if single { "_SE2" } else { "b" });
        check(body, p, &a, "output")?;
        check(body, n, &b, "output")?;
        assert_eq!(body.terminal(p).ok_or(p)?.shape, "line");
        assert_eq!(
            body.terminal(n).ok_or(n)?.shape,
            if single { "line" } else { "inverted" }
        );
    }
    Ok(())
}

fn controls(body: &Drawing, part: &str) -> Result<(), String> {
    let large = part == "Si53302";
    let small = part == "Si53340";
    let (vdd, ep) = if large {
        ("12", "45")
    } else if small {
        ("5", "17")
    } else {
        ("7", "33")
    };
    check(body, vdd, "VDD", "power_in")?;
    check(body, ep, "GND_EP", "power_in")?;
    if small {
        check(body, "2", "CLK_SEL", "input")?;
        check(body, "8", "NC", "no_connect")?;
        assert!(!body.pins.iter().any(|p| p.name.starts_with("OE")));
    } else {
        check(body, if large { "16" } else { "12" }, "OEA", "input")?;
        check(body, if large { "18" } else { "13" }, "OEB", "input")?;
        check(body, "17", "VREF", "output")?;
        check(body, if large { "13" } else { "9" }, "LOS0", "output")?;
        check(body, if large { "21" } else { "16" }, "LOS1", "output")?;
        if part == "SI53308" {
            check(body, "8", "NC", "no_connect")?;
        } else {
            check(body, if large { "23" } else { "8" }, "CLK_SEL", "input")?;
        }
        if large {
            check(body, "11", "NC", "no_connect")?;
            check(body, "28", "NC", "no_connect")?;
        }
    }
    Ok(())
}

#[test]
fn cern_si533xx_buffers_preserve_all_contacts_in_both_signal_formats() -> Result<(), String> {
    let items = library("Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("si533xx.tsm");
    let six = [
        ("5", "4"),
        ("32", "31"),
        ("30", "29"),
        ("28", "27"),
        ("26", "25"),
        ("21", "20"),
    ];
    let ten = [
        ("10", "9"),
        ("8", "7"),
        ("5", "4"),
        ("43", "42"),
        ("41", "40"),
        ("38", "37"),
        ("36", "35"),
        ("30", "29"),
        ("27", "26"),
        ("25", "24"),
    ];
    let four = [("9", "10"), ("11", "12"), ("13", "14"), ("15", "16")];
    for (part, outputs, clocks, count) in [
        ("SI53301", &six[..], [("10", "11"), ("14", "15")], 33),
        ("Si53302", &ten[..], [("14", "15"), ("19", "20")], 45),
        ("SI53308", &six[..], [("10", "11"), ("14", "15")], 33),
        ("Si53340", &four[..], [("6", "7"), ("3", "4")], 17),
    ] {
        let item = find(&items, part)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(part.into());
        };
        assert_eq!(iec_prefix(symbol), Some("KFC"));
        let mut original = None;
        for (style, reference) in [(1, "IC1"), (2, "KFC1")] {
            let mut editor = crate::Editor::default();
            let state = editor.place_model(&placement(item, 1, style)?, Point::new(50, 50))?;
            assert_eq!(state.parts[0].label, reference);
            let (wires, body) = probe_unit(item, 1, style, &[], &saved)?;
            if let Some(first) = &original {
                assert_eq!(first, &wires);
            } else {
                original = Some(wires.clone());
            }
            assert_eq!(body.pins.len(), count);
            assert_eq!(
                labels(&body).contains(&"MUX 2:1"),
                style == 2 && part != "SI53308"
            );
            controls(&body, part)?;
            pairs(&body, outputs, false)?;
            if part != "Si53340" {
                let (bank_a, bank_b) = outputs.split_at(outputs.len() / 2);
                let bank_modes: Vec<_> = bank_a
                    .iter()
                    .flat_map(|&(p, n)| [(p.to_owned(), 1), (n.to_owned(), 1)])
                    .collect();
                let (mixed_wires, mixed) = probe_unit(item, 1, style, &bank_modes, &saved)?;
                assert_eq!(mixed_wires, wires);
                pairs(&mixed, bank_a, true)?;
                for (index, &(p, n)) in bank_b.iter().enumerate() {
                    let channel = bank_a.len() + index;
                    check(&mixed, p, &format!("Q{channel}"), "output")?;
                    check(&mixed, n, &format!("Q{channel}b"), "output")?;
                    assert_eq!(mixed.terminal(n).ok_or(n)?.shape, "inverted");
                }
            }
            let choices: Vec<_> = body
                .pins
                .iter()
                .filter(|pin| pin.functions.len() == 2)
                .map(|p| (p.number.clone(), 1))
                .collect();
            assert_eq!(
                choices.len(),
                if part == "Si53340" {
                    4
                } else {
                    4 + outputs.len() * 2
                }
            );
            let (after, single) = probe_unit(item, 1, style, &choices, &saved)?;
            assert_eq!(after, wires);
            controls(&single, part)?;
            pairs(&single, outputs, part != "Si53340")?;
            for (index, (p, n)) in clocks.into_iter().enumerate() {
                check(&body, p, &format!("CLK{index}"), "input")?;
                check(&body, n, &format!("CLK{index}b"), "input")?;
                assert_eq!(body.terminal(n).ok_or(n)?.shape, "inverted");
                check(&single, p, &format!("CLK{index}_SE"), "input")?;
                check(&single, n, &format!("BIAS{index}"), "input")?;
                assert_eq!(single.terminal(n).ok_or(n)?.shape, "line");
            }
        }
    }
    Ok(())
}
