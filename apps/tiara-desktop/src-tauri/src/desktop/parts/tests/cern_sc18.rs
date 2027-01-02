use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_unit;
use super::{Asset, Fixture, placement};
use tiara_circuit::schematic_document::Point;
use tiara_parts::drawing::Drawing;

// NXP SC18IM700 Rev. 4 and SC18IS602B Rev. 7, Figure 2 and Table 3.
fn serial(body: &Drawing, spi: bool) -> Result<(), String> {
    check(body, "4", "VSS", "power_in")?;
    check(body, "12", "VDD", "power_in")?;
    check(body, "7", "SDA", "bidirectional")?;
    check(body, "3", "RESET", "input")?;
    assert_eq!(body.terminal("3").ok_or("RESET")?.shape, "inverted");
    if spi {
        for (number, name, role) in [
            ("5", "MISO", "input"),
            ("6", "MOSI", "output"),
            ("8", "SCL", "input"),
            ("9", "INT", "open_collector"),
            ("11", "SPICLK", "output"),
            ("14", "A0", "input"),
            ("15", "A1", "input"),
            ("16", "A2", "input"),
        ] {
            check(body, number, name, role)?;
        }
        assert_eq!(body.terminal("8").ok_or("SCL")?.shape, "clock");
        assert_eq!(body.terminal("11").ok_or("SPICLK")?.shape, "line");
        assert_eq!(body.terminal("9").ok_or("INT")?.shape, "inverted");
    } else {
        check(body, "8", "SCL", "output")?;
        check(body, "9", "RX", "input")?;
        check(body, "10", "TX", "output")?;
        check(body, "13", "WAKEUP", "input")?;
        assert_eq!(body.terminal("8").ok_or("SCL")?.shape, "line");
        assert_eq!(body.terminal("13").ok_or("WAKEUP")?.shape, "inverted");
    }
    Ok(())
}

#[test]
fn cern_sc18_bridges_keep_wires_across_gpio_and_chip_select_modes() -> Result<(), String> {
    let items = library("Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("sc18.tsm");
    for (part, pads, legend) in [
        (
            "SC18IM700IPW",
            &["1", "2", "5", "6", "15", "14", "11", "16"][..],
            "UART / I²C",
        ),
        ("SC18IS602B", &["1", "2", "10", "13"][..], "I²C / SPI"),
    ] {
        let spi = part == "SC18IS602B";
        let item = find(&items, part)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(part.into());
        };
        assert_eq!(iec_prefix(symbol), Some("TFC"));
        let mut original = None;
        for (style, reference) in [(1, "IC1"), (2, "TFC1")] {
            let mut editor = crate::Editor::default();
            let state = editor.place_model(&placement(item, 1, style)?, Point::new(50, 50))?;
            assert_eq!(state.parts[0].label, reference);
            let (wires, body) = probe_unit(item, 1, style, &[], &saved)?;
            if let Some(first) = &original {
                assert_eq!(first, &wires);
            } else {
                original = Some(wires.clone());
            }
            assert_eq!(labels(&body).contains(&legend), style == 2);
            assert_eq!(body.pins.len(), 16);
            serial(&body, spi)?;
            for (bit, &pad) in pads.iter().enumerate() {
                let pin = body.terminal(pad).ok_or(pad)?;
                assert_eq!(pin.functions.len(), 4 + usize::from(spi));
                if spi {
                    check(&body, pad, &format!("SS{bit}"), "output")?;
                    assert_eq!(pin.shape, "inverted");
                }
            }
            // PortConf and F7h both use 00 quasi-bidirectional, 01 input,
            // 10 push-pull and 11 open-drain. The SPI part starts with SS.
            for (index, suffix, role) in [
                (0, "", "bidirectional"),
                (1, "_IN", "input"),
                (2, "_PP", "output"),
                (3, "_OD", "open_collector"),
            ] {
                let choices: Vec<_> = pads
                    .iter()
                    .map(|&pad| (pad.to_owned(), index + u16::from(spi)))
                    .collect();
                let (after, active) = probe_unit(item, 1, style, &choices, &saved)?;
                assert_eq!(wires, after);
                serial(&active, spi)?;
                for (bit, &pad) in pads.iter().enumerate() {
                    check(&active, pad, &format!("GPIO{bit}{suffix}"), role)?;
                    assert_eq!(active.terminal(pad).ok_or(pad)?.shape, "line");
                }
            }
        }
    }
    Ok(())
}
