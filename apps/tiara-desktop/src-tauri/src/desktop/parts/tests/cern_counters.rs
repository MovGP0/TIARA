use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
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
    assert_eq!(
        pin.shape,
        if body.style == 2 || name == "CLOCK" && number == "10" {
            shape
        } else {
            "line"
        },
        "pad {number}"
    );
    Ok(())
}

fn reversible(body: &Drawing, name: &str) -> Result<(), String> {
    // TI numbers from one, onsemi from zero. Physical weights are identical.
    let offset = usize::from(name == "4029_a");
    let marks = labels(body);
    for (bit, (p, q)) in ["4", "12", "13", "3"]
        .into_iter()
        .zip(["6", "11", "14", "2"])
        .enumerate()
    {
        let index = bit + offset;
        check(body, p, &format!("P{index}"), "input")?;
        check(body, q, &format!("Q{index}"), "output")?;
        if body.style == 2 {
            assert!(marks.contains(&format!("[{}]", 1 << bit).as_str()));
            assert!(marks.contains(&bit.to_string().as_str()));
        }
    }
    contact(body, "5", "~{Cin}", "input", "inverted")?;
    contact(body, "7", "~{Cout}", "output", "inverted")?;
    contact(
        body,
        "15",
        if name == "4516" { "CLOCK" } else { "CLK" },
        "input",
        "clock",
    )?;
    check(body, "1", "PE", "input")?;
    check(body, "10", "U/D", "input")?;
    check(
        body,
        "9",
        if name == "4516" { "RESET" } else { "B/D" },
        "input",
    )?;
    if body.style == 2 {
        assert_eq!(marks.contains(&"CT = 0"), name == "4516");
        assert_eq!(marks.contains(&"M4 [BIN]"), name != "4516");
        assert!(marks.contains(&"G2") && marks.contains(&"M3 [UP]"));
        assert!(marks.contains(&"2,3+ / 2,~{3}-") && marks.contains(&"2,~{3}CT = 0"));
        if name == "4516" {
            assert!(marks.contains(&"2,3CT = 15"));
        } else {
            assert!(marks.contains(&"2,3,4CT = 15") && marks.contains(&"2,3,~{4}CT = 9"));
        }
    }
    Ok(())
}

fn johnson(body: &Drawing, decoded: bool) -> Result<(), String> {
    let marks = labels(body);
    if decoded {
        for (index, pad) in ["3", "2", "4", "7", "10", "1", "5", "6", "9", "11"]
            .into_iter()
            .enumerate()
        {
            check(body, pad, &format!("Q{index}"), "output")?;
        }
        contact(body, "14", "CP0", "input", "line")?;
        contact(body, "13", "~{CP}1", "input", "inverted")?;
        contact(body, "12", "COUT", "output", "inverted")?;
        check(body, "15", "MR", "input")?;
        if body.style == 2 {
            assert!(
                marks.contains(&"&") && marks.contains(&"CT ≥ 5") && marks.contains(&"CTRDIV10")
            );
        }
    } else {
        for (bit, (input, output)) in ["2", "3", "7", "9", "12"]
            .into_iter()
            .zip(["5", "4", "6", "11", "13"])
            .enumerate()
        {
            let index = bit + 1;
            check(body, input, &format!("JAM{index}"), "input")?;
            contact(
                body,
                output,
                &format!("~{{Q{index}}}"),
                "output",
                "inverted",
            )?;
        }
        contact(body, "14", "CLK", "input", "clock")?;
        check(body, "15", "RESET", "input")?;
        check(body, "1", "DATA", "input")?;
        check(body, "10", "PR_EN", "input")?;
        if body.style == 2 {
            assert!(marks.contains(&"SRG5") && marks.contains(&"1D [1]"));
        }
    }
    Ok(())
}

fn binary(body: &Drawing, name: &str, unit: u16) -> Result<(), String> {
    let marks = labels(body);
    let a = unit == 1;
    match name {
        "744040" => {
            contact(body, "10", "CLOCK", "input", "inverted_clock")?;
            check(body, "11", "RESET", "input")?;
            for (bit, pad) in [
                "9", "7", "6", "5", "3", "2", "4", "13", "12", "14", "15", "1",
            ]
            .into_iter()
            .enumerate()
            {
                check(body, pad, &format!("Q{}", bit + 1), "output")?;
                if body.style == 2 {
                    assert!(marks.contains(&bit.to_string().as_str()));
                }
            }
        }
        "74393" => {
            contact(
                body,
                if a { "1" } else { "13" },
                &format!("{unit}~{{CP}}"),
                "input",
                "inverted_clock",
            )?;
            check(
                body,
                if a { "2" } else { "12" },
                &format!("{unit}MR"),
                "input",
            )?;
            for (bit, pad) in (if a {
                ["3", "4", "5", "6"]
            } else {
                ["11", "10", "9", "8"]
            })
            .into_iter()
            .enumerate()
            {
                check(body, pad, &format!("{unit}Q{bit}"), "output")?;
            }
        }
        _ => {
            contact(body, if a { "1" } else { "9" }, "CLK", "input", "line")?;
            contact(body, if a { "2" } else { "10" }, "EN", "input", "inverted")?;
            check(body, if a { "7" } else { "15" }, "RESET", "input")?;
            for (bit, pad) in (if a {
                ["3", "4", "5", "6"]
            } else {
                ["11", "12", "13", "14"]
            })
            .into_iter()
            .enumerate()
            {
                check(body, pad, &format!("Q{bit}"), "output")?;
            }
            if body.style == 2 {
                assert!(marks.contains(&"≥1"));
            }
        }
    }
    Ok(())
}

fn decade(body: &Drawing, ls: bool, unit: u16) -> Result<(), String> {
    if ls {
        for pad in ["4", "13"] {
            check(body, pad, "NC", "no_connect")?;
        }
        for (pad, signal) in [("2", "R0-1"), ("3", "R0-2"), ("6", "R9-1"), ("7", "R9-2")] {
            check(body, pad, signal, "input")?;
        }
        contact(body, "14", "CKA", "input", "inverted_clock")?;
        contact(body, "1", "CKB", "input", "inverted_clock")?;
        for (pad, signal) in [("12", "QA"), ("9", "QB"), ("8", "QC"), ("11", "QD")] {
            check(body, pad, signal, "output")?;
        }
    } else {
        let [a, b, reset, q0, q1, q2, q3] = if unit == 1 {
            ["1", "4", "2", "3", "5", "6", "7"]
        } else {
            ["15", "12", "14", "13", "11", "10", "9"]
        };
        contact(
            body,
            a,
            &format!("{unit}~{{CP}}0"),
            "input",
            "inverted_clock",
        )?;
        contact(
            body,
            b,
            &format!("{unit}~{{CP}}1"),
            "input",
            "inverted_clock",
        )?;
        check(body, reset, &format!("{unit}MR"), "input")?;
        for (bit, pad) in [q0, q1, q2, q3].into_iter().enumerate() {
            check(body, pad, &format!("{unit}Q{bit}"), "output")?;
        }
    }
    if body.style == 2 {
        let marks = labels(body);
        assert!(marks.contains(&"DIV2") && marks.contains(&"DIV5"));
        if ls {
            assert!(
                marks.contains(&"Z3")
                    && marks.contains(&"3CT = 1")
                    && marks.contains(&"3CT = 4")
                    && marks.contains(&"CT = 0")
            );
        } else {
            assert!(marks.contains(&"Z1"));
            assert_eq!(marks.iter().filter(|&&s| s == "1CT = 0").count(), 2);
        }
    }
    Ok(())
}

#[test]
fn cern_counters_keep_independent_clocks_and_weighted_pads() -> Result<(), String> {
    let items = library("Standard Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("counters.tsm");
    for name in [
        "4017", "4018", "4029", "4029_a", "4516", "4520", "744040", "74390", "74393", "7490",
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        let dual = matches!(name, "4520" | "74390" | "74393");
        assert_eq!(iec_prefix(symbol), Some("KE"));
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
                let body = library_symbol::embedded(part).ok_or("lost counter")?;
                assert_eq!(body.style, style);
                let rails = match name {
                    "7490" => [("5", "VCC"), ("10", "GND")],
                    "74393" => [("14", "VCC"), ("7", "GND")],
                    "74390" | "744040" => [("16", "VCC"), ("8", "GND")],
                    "4520" => [("16", "VDD"), ("8", "GND")],
                    _ => [("16", "VDD"), ("8", "VSS")],
                };
                for (pad, rail) in rails {
                    check(body, pad, rail, "power_in")?;
                    assert_eq!(body.terminal(pad).ok_or("lost supply")?.hidden, dual);
                }
                assert!(body.bonds.is_empty());
                match name {
                    "4017" | "4018" => johnson(body, name == "4017")?,
                    "4029" | "4029_a" | "4516" => reversible(body, name)?,
                    "74390" | "7490" => decade(body, name == "7490", unit)?,
                    _ => binary(body, name, unit)?,
                }
                if let Some(contacts) = &original {
                    assert_eq!(contacts, &part.pins);
                } else {
                    original = Some(part.pins.clone());
                }
            }
        }
    }
    Ok(())
}
