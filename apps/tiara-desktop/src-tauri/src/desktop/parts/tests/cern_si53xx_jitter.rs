use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_unit;
use super::{Asset, Fixture, placement};
use tiara_circuit::schematic_document::Point;
use tiara_parts::drawing::Drawing;

// Skyworks Si5317 pp. 36–39, Si5324 pp. 60–63, Si5326 pp. 58–62, Si5328 pp. 58–61.
fn contacts(body: &Drawing, part: &str) -> Result<(), String> {
    for p in ["5", "10", "32"] {
        check(body, p, "VDD", "power_in")?;
    }
    for p in ["8", "31"] {
        check(body, p, "GND", "power_in")?;
    }
    check(body, "37", "GND_EP", "power_in")?;
    check(body, "1", "RST", "input")?;
    assert_eq!(body.terminal("1").ok_or("RST")?.shape, "inverted");
    let unused: &[&str] = match part {
        "Si5317" => &["4", "9", "12", "13", "21", "36"],
        "Si5328" => &["2", "9", "14", "19", "20", "30", "33"],
        _ => &["2", "9", "14", "30", "33"],
    };
    assert_eq!(
        body.pins
            .iter()
            .filter(|pin| pin.electrical == "no_connect")
            .count(),
        unused.len()
    );
    for &pad in unused {
        check(body, pad, "NC", "no_connect")?;
    }
    for (pad, signal) in [("19", "DEC"), ("20", "INC")] {
        match part {
            "Si5324" => check(body, pad, "GND", "power_in")?,
            "Si5328" => check(body, pad, "NC", "no_connect")?,
            _ => {
                check(body, pad, signal, "input")?;
                assert_eq!(
                    body.terminal(pad).ok_or(pad)?.shape,
                    if part == "Si5317" { "clock" } else { "line" }
                );
            }
        }
    }
    Ok(())
}

fn outputs(body: &Drawing, single: bool) -> Result<(), String> {
    for (index, (p, n)) in [("28", "29"), ("35", "34")].into_iter().enumerate() {
        let channel = index + 1;
        check(
            body,
            p,
            &format!("CKOUT{channel}{}", if single { "_SE1" } else { "+" }),
            "tri_state",
        )?;
        check(
            body,
            n,
            &format!("CKOUT{channel}{}", if single { "_SE2" } else { "-" }),
            "tri_state",
        )?;
        assert_eq!(body.terminal(n).ok_or(n)?.shape, "line");
    }
    Ok(())
}

fn serial(body: &Drawing, spi: bool) -> Result<(), String> {
    assert_eq!(body.terminal("22").ok_or("SCL")?.shape, "clock");
    if spi {
        check(body, "22", "SCLK", "input")?;
        check(body, "23", "SDO", "tri_state")?;
        check(body, "26", "SS", "input")?;
        check(body, "21", "CA", "output")?;
        check(body, "3", "C1B", "tri_state")?;
        assert_eq!(body.terminal("26").ok_or("SS")?.shape, "inverted");
    } else {
        check(body, "22", "SCL", "input")?;
        check(body, "23", "SDA", "bidirectional")?;
        check(body, "26", "A2", "input")?;
        check(body, "21", "CS", "input")?;
        check(body, "3", "INT", "tri_state")?;
        assert_eq!(body.terminal("26").ok_or("A2")?.shape, "line");
    }
    Ok(())
}

#[test]
fn cern_si53xx_jitter_preserves_skew_ground_and_serial_assignments() -> Result<(), String> {
    let items = library("Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("si53xx.tsm");
    for part in ["Si5317", "Si5324", "Si5326", "Si5328"] {
        let item = find(&items, part)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(part.into());
        };
        let cleaner = part == "Si5317";
        let prefix = if cleaner { "RF" } else { "TFC" };
        assert_eq!(iec_prefix(symbol), Some(prefix));
        let mut original = None;
        for (style, reference) in [(1, "IC"), (2, prefix)] {
            let mut editor = crate::Editor::default();
            let state = editor.place_model(&placement(item, 1, style)?, Point::new(50, 50))?;
            assert_eq!(state.parts[0].label, format!("{reference}1"));
            let (wires, body) = probe_unit(item, 1, style, &[], &saved)?;
            if let Some(first) = &original {
                assert_eq!(first, &wires);
            } else {
                original = Some(wires.clone());
            }
            assert_eq!(body.pins.len(), 37);
            assert_eq!(labels(&body).contains(&"PLL"), style == 2);
            contacts(&body, part)?;
            outputs(&body, false)?;
            let mut choices: Vec<_> = ["28", "29", "34", "35"]
                .into_iter()
                .map(|p| (p.to_owned(), 1))
                .collect();
            if !cleaner {
                check(&body, "23", "SDA_SDO", "bidirectional")?;
                check(&body, "21", "CS_CA", "bidirectional")?;
                assert_eq!(body.terminal("26").ok_or("A2/SS")?.shape, "line");
                let modes = ["3", "21", "23", "26"];
                let address = modes.map(|p| (p.to_owned(), 1));
                let (after, bus) = probe_unit(item, 1, style, &address, &saved)?;
                assert_eq!(wires, after);
                serial(&bus, false)?;
                outputs(&bus, false)?;
                choices.extend(modes.map(|p| (p.to_owned(), 2)));
                choices.push(("22".to_owned(), 1));
            }
            let (after, active) = probe_unit(item, 1, style, &choices, &saved)?;
            assert_eq!(after, wires);
            contacts(&active, part)?;
            outputs(&active, true)?;
            if !cleaner {
                serial(&active, true)?;
            }
        }
    }
    Ok(())
}
