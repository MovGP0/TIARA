use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_unit;
use super::{Asset, Fixture, placement};
use tiara_circuit::schematic_document::Point;
use tiara_parts::drawing::Drawing;

// R01DS0097EJ0120 tables 1.3–1.5. Pin assignments differ between packages.
fn contacts(body: &Drawing, unit: u16, bga: bool) -> Result<(), String> {
    let defaults: &[(&str, &str, &str, &str, &str)] = match unit {
        1 => &[
            ("19", "G1", "RES", "input", "inverted"),
            ("20", "G2", "XTAL", "input", "line"),
            ("22", "H3", "EXTAL", "input", "clock"),
            ("62", "R9", "P53", "input", "line"),
            ("72", "P14", "PC4", "bidirectional", "line"),
            ("101", "F14", "PA0", "bidirectional", "line"),
        ],
        2 => &[
            ("11", "E2", "WDTOVF", "output", "inverted"),
            ("60", "M9", "P81", "bidirectional", "line"),
            ("144", "B2", "P05", "bidirectional", "line"),
        ],
        _ => &[
            ("5", "D3", "AVSS", "power_in", "line"),
            ("14", "F3", "VCL", "passive", "line"),
            ("140", "A3", "VREFL", "power_in", "line"),
            ("142", "B3", "VREFH", "power_in", "line"),
        ],
    };
    for &(lead, ball, name, role, shape) in defaults {
        let number = if bga { ball } else { lead };
        check(body, number, name, role)?;
        assert_eq!(body.terminal(number).ok_or(number)?.shape, shape);
    }
    let checks: &[(&str, &str, &str, &str, &str)] = match unit {
        1 => &[
            ("62", "R9", "BCLK", "output", "line"),
            ("72", "P14", "A20", "output", "line"),
            ("101", "F14", "BC0", "output", "inverted"),
        ],
        // TRSYNC# is explicitly named in section 14.3.9 of the hardware manual.
        2 => &[
            ("11", "E2", "TDO", "output", "line"),
            ("60", "M9", "TRSYNC", "output", "inverted"),
            ("144", "B2", "TCK", "input", "clock"),
            ("43", "M5", "SDA1", "bidirectional", "line"),
        ],
        _ => &[],
    };
    for &(lead, ball, name, role, shape) in checks {
        let number = if bga { ball } else { lead };
        let p = body.terminal(number).ok_or(number)?;
        let f = p.functions.iter().find(|f| f.name == name).ok_or(name)?;
        assert_eq!(
            (f.electrical.as_str(), f.shape.as_str()),
            (role, shape),
            "{number} {name}"
        );
    }
    Ok(())
}

#[test]
fn cern_rx610_packages_preserve_all_three_units_and_pin_functions() -> Result<(), String> {
    let items = library("Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("rx610.tsm");
    for (part, counts) in [
        ("R5F56108VNFP", [75, 51, 18]),
        ("R5F56108WNBG", [76, 74, 26]),
    ] {
        let item = find(&items, part)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(part.into());
        };
        assert_eq!(iec_prefix(symbol), Some("KEB"));
        let mut original = Vec::new();
        for (style, reference) in [(1, "IC1"), (2, "KEB1")] {
            let mut editor = crate::Editor::default();
            let state = editor.place_model(&placement(item, 1, style)?, Point::new(50, 50))?;
            assert_eq!(state.parts[0].label, reference);
            let mut seen = std::collections::BTreeSet::new();
            for unit in 1..=3 {
                let index = usize::from(unit - 1);
                let (wires, body) = probe_unit(item, unit, style, &[], &saved)?;
                if style == 1 {
                    original.push(wires.clone());
                } else {
                    assert_eq!(original[index], wires);
                }
                assert_eq!(labels(&body).contains(&"RX610"), style == 2);
                assert_eq!(body.pins.len(), counts[index]);
                contacts(&body, unit, part.ends_with("BG"))?;
                let mut selections = 0;
                for pin in &body.pins {
                    assert!(!pin.hidden && seen.insert(pin.number.clone()));
                    let choices: std::collections::BTreeSet<_> =
                        pin.functions.iter().map(|f| &f.name).collect();
                    assert_eq!(choices.len(), pin.functions.len(), "{part} {}", pin.number);
                }
                // Visit every route by selecting one function on each pad per pass.
                let passes = body
                    .pins
                    .iter()
                    .map(|p| p.functions.len())
                    .max()
                    .ok_or("no GPIO")?;
                for i in 0..passes {
                    let index = u16::try_from(i).map_err(|e| e.to_string())?;
                    let modes: Vec<_> = body
                        .pins
                        .iter()
                        .filter(|p| p.functions.len() > i)
                        .map(|p| (p.number.clone(), index))
                        .collect();
                    selections += modes.len();
                    let (after, active) = probe_unit(item, unit, style, &modes, &saved)?;
                    assert_eq!(after, wires);
                    for (ball, _) in modes {
                        let expected = &body.terminal(&ball).ok_or("source")?.functions[i];
                        let pin = active.terminal(&ball).ok_or("lost ball")?;
                        assert_eq!(
                            (&pin.name, &pin.electrical, &pin.shape),
                            (&expected.name, &expected.electrical, &expected.shape)
                        );
                    }
                }

                assert_eq!(selections, [248, 125, 0][index]);
            }
        }
    }
    Ok(())
}
