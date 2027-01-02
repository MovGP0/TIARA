use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_unit;
use super::{Asset, Fixture, placement};
use tiara_circuit::schematic_document::Point;
use tiara_parts::drawing::Drawing;

// R01UH0437EJ0700 table 1.4. Use only the first (176-pin QFP) column.
fn contacts(body: &Drawing, unit: u16) -> Result<(), String> {
    if unit <= 8 {
        for (bit, pin) in body.pins.iter().enumerate() {
            assert_eq!(pin.name, format!("P{}_{bit}", unit - 1));
            let input_only = unit == 1 || unit == 2 && bit >= 8;
            assert_eq!(
                pin.electrical,
                if input_only { "input" } else { "bidirectional" }
            );
            assert_eq!(pin.shape, "line");
        }
    }
    if unit == 9 {
        for (number, name, role, shape) in [
            ("70", "EXTAL", "input", "clock"),
            ("71", "XTAL", "output", "line"),
            ("76", "RES", "input", "inverted"),
            ("97", "TRST", "input", "inverted"),
            ("98", "JP0_1", "input", "line"),
            ("101", "TCK", "input", "clock"),
            ("145", "VBUS1", "input", "line"),
            ("152", "VBUS0", "input", "line"),
        ] {
            check(body, number, name, role)?;
            assert_eq!(body.terminal(number).ok_or(number)?.shape, shape);
        }
    }
    if unit == 10 {
        check(body, "88", "AVREF", "input")?;
        check(body, "155", "REFRIN", "input")?;
        check(body, "156", "USBAPVSS", "power_in")?;
        assert_eq!(
            body.pins
                .iter()
                .filter(|p| p.electrical == "power_in")
                .count(),
            53
        );
    }
    let checks: &[(&str, &str, &str, &str)] = match unit {
        1 => &[("63", "MD_BOOT0", "input", "line")],
        2 => &[
            ("125", "RIIC0SCL", "bidirectional", "line"),
            ("80", "DV0_DATA6", "input", "line"),
        ],
        3 => &[
            ("134", "RD_nWR", "output", "line"),
            ("134", "SSIRxD3", "input", "line"),
        ],
        4 => &[
            ("117", "SPBMO1_0", "output", "line"),
            ("118", "SPBMI1_0", "input", "line"),
            ("124", "VIO_CLK", "input", "clock"),
        ],
        5 => &[
            ("170", "SPBMO0_0", "output", "line"),
            ("172", "SPBMI0_0", "input", "line"),
        ],
        6 => &[("4", "SCK2", "bidirectional", "line")],
        7 => &[
            ("17", "WDTOVF", "output", "inverted"),
            ("24", "MLB_CLK", "input", "clock"),
            ("38", "CTS0", "bidirectional", "inverted"),
        ],
        8 => &[("45", "SCI_CTS0/RTS0", "bidirectional", "inverted")],
        9 => &[
            ("98", "TDO", "output", "line"),
            ("100", "SWDIO", "bidirectional", "line"),
            ("101", "SWDCLK", "input", "clock"),
        ],
        _ => &[],
    };
    for &(number, name, role, shape) in checks {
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
fn cern_rza1l_qfp_preserves_all_ten_units_and_pin_functions() -> Result<(), String> {
    let items = library("Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("rza1l.tsm");
    let part = "R7S721020VLFP";
    let counts = [4, 16, 10, 16, 8, 16, 16, 12, 23, 55];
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
        for unit in 1..=10 {
            let index = usize::from(unit - 1);
            let (wires, body) = probe_unit(item, unit, style, &[], &saved)?;
            if style == 1 {
                original.push(wires.clone());
            } else {
                assert_eq!(original[index], wires);
            }
            assert_eq!(labels(&body).contains(&"RZ/A1L"), style == 2);
            assert_eq!(body.pins.len(), counts[index]);
            contacts(&body, unit)?;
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

            assert_eq!(selections, [17, 79, 48, 85, 38, 85, 97, 93, 8, 0][index]);
        }
        assert_eq!(seen.len(), 176);
    }
    Ok(())
}
