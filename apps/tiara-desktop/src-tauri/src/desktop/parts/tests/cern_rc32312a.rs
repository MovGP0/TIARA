use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_unit;
use super::{Asset, Fixture, placement};
use tiara_circuit::schematic_document::Point;
use tiara_parts::drawing::Drawing;

// R31DS0128EU0117 Table 1, RC32312 column. OUT6 and OUT7 have ascending
// positive/negative pad numbers, unlike their neighbours.
fn clock_banks(body: &Drawing) -> Result<(), String> {
    for (index, (p, n)) in [("15", "16"), ("13", "14"), ("11", "12"), ("19", "20")]
        .into_iter()
        .enumerate()
    {
        for (pad, side) in [(p, "P"), (n, "N")] {
            check(body, pad, &format!("CLKIN{index}_{side}"), "input")?;
            assert_eq!(body.terminal(pad).ok_or(pad)?.shape, "clock");
        }
    }
    let banks = [
        ("61", "60", "59", ""),
        ("56", "58", "57", "_FOD0"),
        ("55", "54", "53", ""),
        ("50", "52", "51", ""),
        ("48", "47", "46", ""),
        ("44", "43", "42", ""),
        ("37", "38", "39", ""),
        ("33", "34", "35", ""),
        ("32", "31", "30", "_FOD1"),
        ("27", "29", "28", ""),
        ("26", "25", "24", "_FOD2"),
        ("21", "23", "22", ""),
    ];
    for (index, (supply, p, n, suffix)) in banks.into_iter().enumerate() {
        check(body, supply, &format!("VDDO{index}{suffix}"), "power_in")?;
        for (pad, side) in [(p, "P"), (n, "N")] {
            check(body, pad, &format!("OUT{index}_{side}"), "output")?;
            assert_eq!(body.terminal(pad).ok_or(pad)?.shape, "line");
        }
    }
    for (index, pad) in ["62", "41", "40", "36", "63", "49", "45"]
        .into_iter()
        .enumerate()
    {
        check(body, pad, &format!("GPIO{index}"), "bidirectional")?;
    }
    for (pad, name) in [
        ("1", "VDD_VCO"),
        ("3", "VDDXO_DCD"),
        ("8", "VDDD33_SERIAL"),
        ("9", "VDDD33_DIA"),
        ("10", "VDD_CLK"),
        ("65", "VSS_EP"),
    ] {
        check(body, pad, name, "power_in")?;
    }
    check(body, "4", "XIN", "input")?;
    check(body, "5", "XOUT", "output")?;
    check(body, "2", "LOCK", "output")?;
    check(body, "64", "MR", "input")?;
    assert_eq!(body.terminal("64").ok_or("MR")?.shape, "inverted");
    Ok(())
}

#[test]
fn cern_rc32312a_serial_modes_keep_clock_banks_and_wiring() -> Result<(), String> {
    let items = library("Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("rc32312a.tsm");
    let item = find(&items, "RC32312A")?;
    let Asset::Symbol(symbol) = &item.asset else {
        return Err("RC32312A".into());
    };
    assert_eq!(iec_prefix(symbol), Some("GFB"));
    let mut original = None;
    for (style, reference) in [(1, "IC1"), (2, "GFB1")] {
        let mut editor = crate::Editor::default();
        let state = editor.place_model(&placement(item, 1, style)?, Point::new(50, 50))?;
        assert_eq!(state.parts[0].label, reference);
        // I²C, three-wire SPI and four-wire SPI, respectively.
        for (choices, serial) in [
            (
                [0, 0, 0, 0],
                [
                    ("A0", "input", "line"),
                    ("A1", "input", "line"),
                    ("SCL", "bidirectional", "clock"),
                    ("SDA", "bidirectional", "line"),
                ],
            ),
            (
                [1, 2, 1, 1],
                [
                    ("CS", "input", "inverted"),
                    ("UNUSED", "no_connect", "line"),
                    ("SCLK", "input", "clock"),
                    ("SDIO", "bidirectional", "line"),
                ],
            ),
            (
                [1, 1, 1, 2],
                [
                    ("CS", "input", "inverted"),
                    ("SDO", "output", "line"),
                    ("SCLK", "input", "clock"),
                    ("SDI", "input", "line"),
                ],
            ),
        ] {
            let pins = ["6", "7", "17", "18"];
            let modes: Vec<_> = pins
                .into_iter()
                .zip(choices)
                .map(|(pin, index)| (pin.to_owned(), index))
                .collect();
            let (wires, body) = probe_unit(item, 1, style, &modes, &saved)?;
            if let Some(first) = &original {
                assert_eq!(first, &wires);
            } else {
                original = Some(wires);
            }
            assert_eq!(labels(&body).contains(&"PLL"), style == 2);
            assert_eq!(body.pins.len(), 65);
            clock_banks(&body)?;
            for (pad, (name, role, shape)) in pins.into_iter().zip(serial) {
                check(&body, pad, name, role)?;
                assert_eq!(body.terminal(pad).ok_or(pad)?.shape, shape);
            }
        }
    }
    Ok(())
}
