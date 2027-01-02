use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_unit;
use super::{Asset, Fixture, placement};
use tiara_circuit::schematic_document::Point;
use tiara_parts::drawing::Drawing;

// SPNS174C Tables 4-1 through 4-21, 144-pin PGE only.
fn contacts(body: &Drawing, unit: u16) -> Result<(), String> {
    match unit {
        1 => {
            check(body, "66", "ADREFHI", "input")?;
            check(body, "67", "ADREFLO", "input")?;
            check(body, "68", "VSSAD", "power_in")?;
            check(body, "69", "VCCAD", "power_in")?;
            check(body, "86", "AD1EVT", "input")?;
            let adc = [
                "60", "71", "73", "74", "76", "78", "80", "61", "83", "70", "72", "75", "77", "79",
                "82", "85", "58", "59", "62", "63", "64", "65", "81", "84",
            ];
            for (channel, pad) in adc.into_iter().enumerate() {
                check(body, pad, &format!("AD1IN[{channel}]"), "input")?;
                if channel >= 8 {
                    let pin = body.terminal(pad).ok_or(pad)?;
                    assert_eq!(pin.functions[1].name, format!("AD2IN[{}]", channel % 16));
                }
            }
        }
        2 => {
            check(body, "38", "N2HET1[6]", "bidirectional")?;
            check(body, "39", "N2HET1[13]", "bidirectional")?;
            check(body, "91", "N2HET1[24]", "bidirectional")?;
        }
        3 => {
            check(body, "142", "GIOB[2]", "bidirectional")?;
            assert!(body.terminal("142").ok_or("GIOB")?.functions.is_empty());
            check(body, "90", "CAN1RX", "input")?;
            check(body, "89", "CAN1TX", "output")?;
        }
        4 => {
            for (pad, role) in [
                ("46", "input"),
                ("116", "bidirectional"),
                ("117", "bidirectional"),
                ("109", "input"),
            ] {
                let p = body.terminal(pad).ok_or(pad)?;
                assert_eq!(
                    (p.electrical.as_str(), p.shape.as_str()),
                    (role, "inverted")
                );
            }
            check(body, "19", "KELVIN_GND", "input")?;
            check(body, "34", "TEST", "bidirectional")?;
        }
        5 => {
            for (name, count) in [("VCCP", 1), ("VCC", 12), ("VCCIO", 6), ("VSS", 18)] {
                assert_eq!(
                    body.pins
                        .iter()
                        .filter(|p| p.name == name && p.electrical == "power_in")
                        .count(),
                    count
                );
            }
            check(body, "7", "FLTP1", "passive")?;
            check(body, "8", "FLTP2", "passive")?;
        }
        _ => return Err("unexpected PGE unit".into()),
    }
    let checks: &[(&str, &str, &str, &str)] = match unit {
        1 => &[("86", "RMII_RX_ER", "input", "line")],
        2 => &[
            ("14", "N2HET1_PIN_DIS", "input", "inverted"),
            ("14", "EXTCLKIN", "input", "clock"),
            ("38", "SCIRX", "input", "line"),
            ("39", "SCITX", "output", "line"),
            ("107", "MII_RX_CLK", "input", "clock"),
            ("118", "MII_TX_CLK", "input", "clock"),
            ("118", "MII_TX_AVCLK4", "output", "line"),
            ("118", "USB1.TXEN", "output", "inverted"),
        ],
        // PINMMR29[16] selects pin 55 instead of 142 as the GIOB[2] input.
        3 => &[
            ("55", "GIOB[2]", "input", "line"),
            ("55", "N2HET2_PIN_DIS", "input", "inverted"),
            ("55", "AD2EVT", "input", "line"),
            ("95", "MIBSPI1CLK_DEV", "input", "clock"),
            ("95", "MIBSPI1CLK_HOST", "output", "line"),
        ],
        4 => &[("119", "ECLK_IO", "bidirectional", "line")],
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
fn cern_rm48l950_pge_preserves_all_five_units_and_pin_functions() -> Result<(), String> {
    let items = library("Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("rm48l950.tsm");
    let part = "RM48L950DPGET";
    let counts = [29, 32, 30, 14, 39];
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
        for unit in 1..=5 {
            let index = usize::from(unit - 1);
            let (wires, body) = probe_unit(item, unit, style, &[], &saved)?;
            if style == 1 {
                original.push(wires.clone());
            } else {
                assert_eq!(original[index], wires);
            }
            assert_eq!(labels(&body).contains(&"MCU"), style == 2);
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

            assert_eq!(selections, [36, 171, 96, 2, 0][index]);
        }
        assert_eq!(seen.len(), 144);
    }
    Ok(())
}
