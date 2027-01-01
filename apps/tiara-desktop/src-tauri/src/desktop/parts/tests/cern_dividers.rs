use super::super::reference::iec_prefix;
use super::cern::{find, labels, library};
use super::{Asset, Fixture, placement};
use tiara_circuit::{library_symbol, schematic_document::Point};
use tiara_parts::drawing::Drawing;

fn check(
    body: &Drawing,
    number: &str,
    signal: &str,
    role: &str,
    style: &str,
) -> Result<(), String> {
    let pin = body
        .terminal(number)
        .ok_or_else(|| format!("missing {number} ({signal})"))?;
    assert_eq!(pin.name, signal, "pad {number}");
    assert_eq!(pin.electrical, role, "pad {number}");
    assert_eq!(pin.length_nm, 5_080_000);
    assert_eq!(
        pin.shape,
        if body.style == 2 || signal == "CLOCK" {
            style
        } else if matches!(signal, "CLK1" | "CLK2") {
            "clock"
        } else {
            "line"
        },
        "pad {number}"
    );
    Ok(())
}

fn monostable(body: &Drawing, hc: bool, unit: u16) -> Result<(), String> {
    let [a, b, clear, q, nq, rc, cap] = match (hc, unit) {
        (true, 1) => ["1", "2", "3", "13", "4", "15", "14"],
        (true, _) => ["9", "10", "11", "5", "12", "7", "6"],
        (false, 1) => ["4", "5", "3", "6", "7", "2", "1"],
        (false, _) => ["12", "11", "13", "10", "9", "14", "15"],
    };
    if hc {
        check(body, a, "~{A}", "input", "inverted")?;
        check(body, b, "B", "input", "line")?;
        check(body, cap, "CX", "passive", "non_logic")?;
    } else {
        check(body, a, "A", "input", "line")?;
        check(body, b, "~{B}", "input", "inverted")?;
        check(body, cap, "Cx/Vss", "power_in", "line")?;
        assert!(!body.terminal(cap).ok_or("lost VSS")?.hidden);
    }
    check(
        body,
        clear,
        if hc { "~{R}" } else { "~{RST}" },
        "input",
        "inverted",
    )?;
    check(
        body,
        rc,
        if hc { "CX/RX" } else { "Cx/Rx" },
        "passive",
        "non_logic",
    )?;
    check(body, q, "Q", "output", "line")?;
    check(body, nq, "~{Q}", "output", "inverted")?;
    if body.style == 2 {
        let marks = labels(body);
        assert_eq!(marks.contains(&"&"), hc);
        assert_eq!(marks.contains(&"≥1"), !hc);
        assert!(marks.contains(&"R"));
    }
    Ok(())
}

fn ripple(body: &Drawing, name: &str) -> Result<(), String> {
    let marks = labels(body);
    let long = name == "4521";
    let taps: &[(&str, u8)] = if long {
        for (pad, signal) in [("3", "VSS'"), ("5", "VDD'")] {
            check(body, pad, signal, "power_in", "line")?;
        }
        check(body, "9", "IN1", "input", "line")?;
        check(body, "6", "IN2", "input", "inverted_clock")?;
        check(body, "7", "OUT1", "output", "line")?;
        check(body, "4", "OUT2", "output", "inverted")?;
        &[
            ("10", 18),
            ("11", 19),
            ("12", 20),
            ("13", 21),
            ("14", 22),
            ("15", 23),
            ("1", 24),
        ]
    } else {
        let hc = name == "744060";
        check(
            body,
            "11",
            if hc { "CLOCK" } else { "I" },
            "input",
            "inverted_clock",
        )?;
        check(
            body,
            "10",
            if hc { "OSC_Out1" } else { "~{O}" },
            "output",
            "inverted",
        )?;
        check(
            body,
            "9",
            if hc { "OSC_Out2" } else { "O" },
            "output",
            "line",
        )?;
        &[
            ("7", 4),
            ("5", 5),
            ("4", 6),
            ("6", 7),
            ("14", 8),
            ("13", 9),
            ("15", 10),
            ("1", 12),
            ("2", 13),
            ("3", 14),
        ]
    };
    check(
        body,
        if long { "2" } else { "12" },
        "RESET",
        "input",
        "line",
    )?;
    for &(number, stage) in taps {
        check(body, number, &format!("Q{stage}"), "output", "line")?;
        if body.style == 2 {
            assert!(marks.contains(&(stage - 1).to_string().as_str()));
        }
    }
    if body.style == 2 {
        assert!(marks.contains(if long { &"CTR24" } else { &"CTR14" }));
        assert!(marks.contains(&"CT = 0"));
        assert!(!marks.contains(&"10"), "no exposed Q11");
    }
    Ok(())
}

fn programmable(body: &Drawing, ls: bool) -> Result<(), String> {
    let marks = labels(body);
    let pads = if ls {
        ["2", "1", "15", "14"]
    } else {
        ["9", "10", "11", "12"]
    };
    for (pad, name) in pads.into_iter().zip(["A", "B", "C", "D"]) {
        check(body, pad, name, "input", "line")?;
    }
    if ls {
        for pad in ["6", "9", "10", "12", "13"] {
            check(body, pad, "NC", "no_connect", "line")?;
        }
        check(body, "3", "TP", "output", "line")?;
        check(body, "7", "Q", "output", "line")?;
        check(body, "11", "~{CLR}", "input", "inverted")?;
        // Either input can gate the other. The combined clock is edge-sensitive.
        check(body, "4", "CLK1", "input", "line")?;
        check(body, "5", "CLK2", "input", "line")?;
        if body.style == 2 {
            assert!(marks.contains(&"≥1") && marks.contains(&"n < 2: INH"));
        }
    } else {
        for (pad, name) in [
            ("1", "SET"),
            ("2", "RESET"),
            ("6", "8-BYP"),
            ("7", "CLK-INH"),
            ("14", "OSC-INH"),
        ] {
            check(body, pad, name, "input", "line")?;
        }
        check(body, "3", "IN1", "input", "inverted_clock")?;
        check(body, "15", "MONO-IN", "input", "non_logic")?;
        for (pad, name) in [("4", "OUT1"), ("5", "OUT2"), ("13", "DECODE")] {
            check(
                body,
                pad,
                name,
                "output",
                if pad == "5" { "inverted" } else { "line" },
            )?;
        }
        assert!(marks.contains(&"DECODE OUT"));
        if body.style == 2 {
            assert!(marks.contains(&"CT n") && marks.contains(&"CT n+8"));
        }
    }
    Ok(())
}

#[test]
fn cern_dividers_preserve_oscillators_and_pin_assignments() -> Result<(), String> {
    let items = library("Standard Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("timing.tsm");
    for name in [
        "14528", "74123_b", "4060", "744060", "4521", "4536", "74294",
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        let dual = matches!(name, "14528" | "74123_b");
        let code = if dual { "GFB" } else { "KE" };
        assert_eq!(iec_prefix(symbol), Some(code));
        for unit in 1..=if dual { 2 } else { 1 } {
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
                let body = library_symbol::embedded(part).ok_or("lost timer")?;
                assert_eq!(body.style, style);
                let rails = if matches!(name, "74123_b" | "744060" | "74294") {
                    ["VCC", "GND"]
                } else {
                    ["VDD", "VSS"]
                };
                for (pad, rail) in ["16", "8"].into_iter().zip(rails) {
                    check(body, pad, rail, "power_in", "line")?;
                    assert_eq!(body.terminal(pad).ok_or("lost rail")?.hidden, dual);
                }
                assert!(body.bonds.is_empty());
                match name {
                    "14528" | "74123_b" => monostable(body, name == "74123_b", unit)?,
                    "4536" | "74294" => programmable(body, name == "74294")?,
                    _ => ripple(body, name)?,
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
