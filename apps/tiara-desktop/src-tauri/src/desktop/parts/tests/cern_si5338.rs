use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_unit;
use super::{Asset, Fixture, placement};
use tiara_circuit::schematic_document::Point;
use tiara_parts::drawing::Drawing;

// Si5338 data sheet Rev. 1.6, Tables 16 and 17. IN4 is a device option.
fn contacts(body: &Drawing, variant_n: bool, alternate: bool) -> Result<(), String> {
    for p in ["7", "24"] {
        check(body, p, "VDD", "power_in")?;
    }
    for (index, pad) in ["20", "16", "15", "11"].into_iter().enumerate() {
        check(body, pad, &format!("VDDO{index}"), "power_in")?;
    }
    check(body, "23", "RSVD_GND", "power_in")?;
    check(body, "25", "GND_EP", "power_in")?;
    check(body, "8", "INTR", "open_collector")?;
    assert_eq!(body.terminal("8").ok_or("INTR")?.shape, "line");
    check(body, "12", "SCL", "input")?;
    assert_eq!(body.terminal("12").ok_or("SCL")?.shape, "clock");
    check(body, "19", "SDA", "bidirectional")?;
    check(body, "3", "CLKIN_SE", "input")?;
    let fourth = match (variant_n, alternate) {
        (false, _) => "I2C_LSB",
        (true, false) => "FDBK_SE",
        (true, true) => "REF_SE",
    };
    check(body, "4", fourth, "input")?;
    if alternate {
        check(body, "1", "XTAL1", "passive")?;
        check(body, "2", "XTAL2", "passive")?;
        check(body, "5", "REF", "input")?;
        check(body, "6", "REFB", "input")?;
    } else {
        check(body, "1", "CLKIN", "input")?;
        check(body, "2", "CLKINB", "input")?;
        check(body, "5", "FDBK", "input")?;
        check(body, "6", "FDBKB", "input")?;
    }
    assert_eq!(
        body.terminal("2").ok_or("IN2")?.shape,
        if alternate { "line" } else { "inverted" }
    );
    assert_eq!(body.terminal("6").ok_or("IN6")?.shape, "inverted");
    Ok(())
}

const PAIRS: [(&str, &str); 4] = [("22", "21"), ("18", "17"), ("14", "13"), ("10", "9")];

// The format and inversion bits in registers 36–39 are independent for each driver.
fn outputs(body: &Drawing, formats: [[u16; 2]; 4]) -> Result<(), String> {
    for (index, (a, b)) in PAIRS.into_iter().enumerate() {
        let [first, second] = formats[index];
        for (pin, leg, mode) in [(a, 'A', first), (b, 'B', second)] {
            let (suffix, inverted) = match mode {
                0 => ("", leg == 'B'),
                1 => ("_SE", false),
                2 => ("_SEI", true),
                3 => ("_REV", leg == 'A'),
                _ => return Err(format!("invalid clock mode {mode}")),
            };
            check(body, pin, &format!("CLK{index}{leg}{suffix}"), "tri_state")?;
            assert_eq!(
                body.terminal(pin).ok_or(pin)?.shape,
                if inverted { "inverted" } else { "line" }
            );
        }
    }
    Ok(())
}

#[test]
fn cern_si5338_generators_keep_feedback_and_independent_driver_modes() -> Result<(), String> {
    let items = library("Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("si5338.tsm");
    for part in ["Si5338A", "Si5338N"] {
        let item = find(&items, part)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(part.into());
        };
        let variant_n = part == "Si5338N";
        assert_eq!(iec_prefix(symbol), Some("GFB"));
        let mut original = None;
        for (style, reference) in [(1, "IC1"), (2, "GFB1")] {
            let mut editor = crate::Editor::default();
            let state = editor.place_model(&placement(item, 1, style)?, Point::new(50, 50))?;
            assert_eq!(state.parts[0].label, reference);
            let (wires, body) = probe_unit(item, 1, style, &[], &saved)?;
            if let Some(first) = &original {
                assert_eq!(first, &wires);
            } else {
                original = Some(wires.clone());
            }
            assert_eq!(body.pins.len(), 25);
            assert_eq!(labels(&body).contains(&"PLL"), style == 2);
            contacts(&body, variant_n, false)?;
            outputs(&body, [[0; 2]; 4])?;
            for formats in [
                [[1; 2]; 4],
                [[2; 2]; 4],
                [[3; 2]; 4],
                [[0, 0], [1, 2], [3, 3], [1, 1]],
            ] {
                let mut choices: Vec<_> = ["1", "2", "5", "6"]
                    .into_iter()
                    .map(|p| (p.to_owned(), 1))
                    .collect();
                if variant_n {
                    choices.push(("4".to_owned(), 1));
                }
                for ((a, b), [first, second]) in PAIRS.into_iter().zip(formats) {
                    for (pin, mode) in [(a, first), (b, second)] {
                        if mode != 0 {
                            choices.push((pin.to_owned(), mode));
                        }
                    }
                }
                let (after, active) = probe_unit(item, 1, style, &choices, &saved)?;
                assert_eq!(after, wires);
                contacts(&active, variant_n, true)?;
                outputs(&active, formats)?;
            }
        }
    }
    Ok(())
}
