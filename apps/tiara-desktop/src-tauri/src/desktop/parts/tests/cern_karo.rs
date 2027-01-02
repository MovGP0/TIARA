use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_unit;
use super::{Asset, Fixture, placement};
use tiara_circuit::schematic_document::Point;
use tiara_parts::drawing::Drawing;

// Ka-Ro QS93 pp. 5–10 and QSMP (2021-12-01) pp. 7–13.
fn contacts(body: &Drawing, qs93: bool, debug: bool) -> Result<(), String> {
    for (number, name, role, shape) in [
        ("1", "SPIA_NSS", "output", "inverted"),
        ("2", "SPIA_MISO", "input", "line"),
        ("4", "SPIA_SCK", "output", "line"),
        ("5", "I2CA_SCL", "bidirectional", "line"),
        ("23", "ENET_MDC", "output", "line"),
        ("24", "ENET_RXC", "input", "clock"),
        ("49", "VIN", "power_in", "line"),
        ("101", "EP_GND", "power_in", "line"),
    ] {
        check(body, number, name, role)?;
        assert_eq!(body.terminal(number).ok_or(number)?.shape, shape);
    }
    if qs93 {
        check(body, "20", "ENET_CK125", "output")?;
        check(body, "43", "USBA_VBUS", "power_in")?;
        check(body, "51", "POR", "input")?;
        check(body, "95", "UARTC_RTS", "output")?;
        check(body, "96", "UARTC_CTS", "input")?;
        assert_eq!(body.terminal("51").ok_or("POR")?.shape, "inverted");
        check(body, "83", "LVDS_D1_P", "output")?;
    } else {
        check(body, "20", "ENET_CK125", "input")?;
        assert_eq!(body.terminal("20").ok_or("clock")?.shape, "clock");
        check(body, "46", "USBB_VBUS", "input")?;
        check(body, "51", "NRST_PWREN", "bidirectional")?;
        check(body, "95", "UARTC_CTS", "input")?;
        check(body, "96", "UARTC_RTS", "output")?;
        for num in ["43", "83", "84", "85", "86", "87", "88"] {
            check(body, num, "NC", "no_connect")?;
            assert!(body.terminal(num).ok_or(num)?.functions.is_empty());
        }
        assert!(
            body.pins
                .iter()
                .flat_map(|p| &p.functions)
                .all(|f| !f.name.starts_with("DSI"))
        );
    }
    for (num, name, role) in [
        ("A1", "JTAG_TRST_B", "input"),
        ("A3", "JTAG_TMS", "input"),
        ("B2", "JTAG_TDO", "output"),
        ("C1", "JTAG_TDI", "input"),
        ("C3", "JTAG_TCK", "input"),
    ] {
        if debug {
            check(body, num, name, role)?;
        } else {
            assert!(body.terminal(num).is_none());
        }
    }
    let checks: &[(&str, &str, &str, &str)] = if qs93 {
        &[
            ("4", "LPSPI5_SCK_TARGET", "input", "clock"),
            ("90", "BOOT_MODE[0]", "input", "line"),
            ("4", "GPIO2[21]", "bidirectional", "line"),
        ]
    } else {
        &[
            ("4", "SPI4_SCK_TARGET", "input", "clock"),
            ("19", "DAC_OUT1", "output", "line"),
            ("57", "DFSDM1_CKIN4", "input", "clock"),
        ]
    };
    for &(ball, name, role, shape) in checks {
        let pin = body.terminal(ball).ok_or(ball)?;
        let f = pin
            .functions
            .iter()
            .find(|f| f.name == name)
            .ok_or_else(|| format!("{ball} lacks {name}"))?;
        assert_eq!(
            (f.electrical.as_str(), f.shape.as_str()),
            (role, shape),
            "{ball} {name}"
        );
    }
    Ok(())
}

#[test]
fn cern_karo_module_routes_survive_both_styles() -> Result<(), String> {
    let items = library("Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("karo.tsm");
    for (part, processor, count) in [
        ("QS93-5210", "i.MX 9352", 542),
        ("QS93-5210_a", "i.MX 9352", 534),
        ("QSMP-1530", "STM32MP153A", 1080),
        ("QSMP-1530_a", "STM32MP153A", 1072),
    ] {
        let item = find(&items, part)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(part.into());
        };
        assert_eq!(iec_prefix(symbol), Some("KEB"));
        let mut original = None;
        for (style, reference) in [(1, "IC1"), (2, "KEB1")] {
            let mut editor = crate::Editor::default();
            let state = editor.place_model(&placement(item, 1, style)?, Point::new(50, 50))?;
            assert_eq!(state.parts[0].label, reference);
            let mut selections = 0;
            let unit = 1;
            let (wires, body) = probe_unit(item, unit, style, &[], &saved)?;
            if style == 1 {
                original = Some(wires.clone());
            } else {
                assert_eq!(original.as_ref(), Some(&wires));
            }
            assert_eq!(labels(&body).contains(&processor), style == 2);
            let debug = !part.ends_with("_a");
            assert_eq!(body.pins.len(), if debug { 106 } else { 101 });
            contacts(&body, part.starts_with("QS93"), debug)?;
            for pin in &body.pins {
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
            assert_eq!(selections, count);
        }
    }
    Ok(())
}
