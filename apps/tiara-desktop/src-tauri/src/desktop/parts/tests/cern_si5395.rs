use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_unit;
use super::{Asset, Fixture, placement};
use tiara_circuit::schematic_document::Point;
use tiara_parts::drawing::Drawing;

// Si5395A-A-GM, Skyworks 206689B table 23. The exposed ground is pad 65 in CERN.
fn fixed(body: &Drawing) -> Result<(), String> {
    assert_eq!(body.pins.len(), 65);
    check(body, "5", "RSVD", "no_connect")?;
    check(body, "65", "GND_EP", "power_in")?;
    check(body, "13", "VDDA", "power_in")?;
    for p in ["32", "46", "60"] {
        check(body, p, "VDD", "power_in")?;
    }
    for (index, pad) in ["22", "26", "29", "33", "36", "40", "43", "49", "52", "57"]
        .into_iter()
        .enumerate()
    {
        check(body, pad, &format!("VDDO{index}"), "power_in")?;
    }
    for (p, name, role) in [
        ("6", "RST", "input"),
        ("11", "OE", "input"),
        ("12", "INTR", "output"),
        ("47", "LOL", "output"),
    ] {
        check(body, p, name, role)?;
        assert_eq!(body.terminal(p).ok_or(p)?.shape, "inverted");
    }
    for (p, name) in [("16", "SCLK"), ("48", "FINC"), ("25", "FDEC")] {
        check(body, p, name, "input")?;
        assert_eq!(body.terminal(p).ok_or(p)?.shape, "clock");
    }
    Ok(())
}

// 206631B Fig. 19. OUT0A and OUT9A share their neighbour's supply but have their own drivers.
const PAIRS: [(&str, &str, &str); 12] = [
    ("0A", "21", "20"),
    ("0", "24", "23"),
    ("1", "28", "27"),
    ("2", "31", "30"),
    ("3", "35", "34"),
    ("4", "38", "37"),
    ("5", "42", "41"),
    ("6", "45", "44"),
    ("7", "51", "50"),
    ("8", "54", "53"),
    ("9", "56", "55"),
    ("9A", "59", "58"),
];

fn outputs(body: &Drawing, formats: [[u16; 2]; 12]) -> Result<(), String> {
    for ((channel, p, n), [first, second]) in PAIRS.into_iter().zip(formats) {
        for (pin, leg, mode) in [(p, "", first), (n, "b", second)] {
            let (suffix, inverted) = match mode {
                0 => ("", pin == n),
                1 => ("_SE", false),
                2 => ("_SEI", true),
                _ => return Err(format!("invalid clock mode {mode}")),
            };
            check(body, pin, &format!("OUT{channel}{leg}{suffix}"), "output")?;
            assert_eq!(
                body.terminal(pin).ok_or(pin)?.shape,
                if inverted { "inverted" } else { "line" }
            );
        }
    }
    Ok(())
}

fn bus(body: &Drawing, mode: u16) -> Result<(), String> {
    let (address, kind, data, direction, select) = match mode {
        1 => ("A1", "input", "SDA", "bidirectional", "A0"),
        2 => ("SDO", "tri_state", "SDI", "input", "CS"),
        3 => ("UNUSED", "no_connect", "SDIO", "bidirectional", "CS"),
        _ => return Err(format!("invalid bus mode {mode}")),
    };
    check(body, "17", address, kind)?;
    check(body, "18", data, direction)?;
    check(body, "19", select, "input")?;
    assert_eq!(
        body.terminal("19").ok_or("CS")?.shape,
        if mode == 1 { "line" } else { "inverted" }
    );
    Ok(())
}

fn reference(body: &Drawing, mode: u16) -> Result<(), String> {
    for (pad, shield) in [("7", "X1"), ("10", "X2")] {
        if mode < 2 {
            check(body, pad, shield, "passive")?;
        } else {
            check(body, pad, "NC", "no_connect")?;
        }
    }
    let (a, b) = match mode {
        2 => ("REFCLKb", "REFCLK"),
        3 => ("REF_SE", "REF_ACG"),
        _ => ("XA", "XB"),
    };
    check(body, "8", a, "input")?;
    check(body, "9", b, "input")?;
    // The differential path in Figure 5 routes the complementary driver to XA.
    assert_eq!(
        body.terminal("8").ok_or("XA")?.shape,
        if mode == 2 { "inverted" } else { "line" }
    );
    assert_eq!(body.terminal("9").ok_or("XB")?.shape, "line");
    let (p, n) = match mode {
        1 => ("IN3_SE", "IN3_ACG"),
        2 => ("FB_IN", "FB_INb"),
        3 => ("FB_SE", "FB_ACG"),
        _ => ("IN3", "IN3b"),
    };
    check(body, "61", p, "input")?;
    check(body, "62", n, "input")?;
    assert_eq!(
        body.terminal("62").ok_or("IN3b")?.shape,
        if n.ends_with('b') { "inverted" } else { "line" }
    );
    for (i, (a, b)) in [("63", "64"), ("1", "2"), ("14", "15")]
        .into_iter()
        .enumerate()
    {
        check(
            body,
            a,
            &format!("IN{i}{}", if mode == 1 { "_SE" } else { "" }),
            "input",
        )?;
        check(
            body,
            b,
            &format!("IN{i}{}", if mode == 1 { "_ACG" } else { "b" }),
            "input",
        )?;
        assert_eq!(
            body.terminal(b).ok_or(b)?.shape,
            if mode == 1 { "line" } else { "inverted" }
        );
    }
    Ok(())
}

fn functions(mode: u16, formats: [[u16; 2]; 12]) -> Vec<(String, u16)> {
    let mut choices = vec![
        ("17".to_owned(), mode),
        ("18".into(), [0, 1, 3, 2][usize::from(mode)]),
        ("19".into(), mode.min(2)),
        ("61".into(), mode),
        ("62".into(), mode),
    ];
    if mode == 1 {
        choices.extend(["63", "64", "1", "2", "14", "15"].map(|p| (p.to_owned(), 1)));
    } else {
        choices.extend(["7", "10"].map(|p| (p.to_owned(), 1)));
        choices.extend(["8", "9"].map(|p| (p.to_owned(), mode - 1)));
    }
    for ((_, p, n), [first, second]) in PAIRS.into_iter().zip(formats) {
        for (pin, index) in [(p, first), (n, second)] {
            if index > 0 {
                choices.push((pin.to_owned(), index));
            }
        }
    }
    choices
}

#[test]
fn cern_si5395_preserves_reserved_pin_and_programmable_clock_paths() -> Result<(), String> {
    let items = library("Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("si5395.tsm");
    let item = find(&items, "Si5395")?;
    let Asset::Symbol(symbol) = &item.asset else {
        return Err("Si5395".into());
    };
    assert_eq!(iec_prefix(symbol), Some("TFC"));
    let mut original = None;
    for (style, reference_label) in [(1, "IC1"), (2, "TFC1")] {
        let mut editor = crate::Editor::default();
        let state = editor.place_model(&placement(item, 1, style)?, Point::new(50, 50))?;
        assert_eq!(state.parts[0].label, reference_label);
        let (wires, body) = probe_unit(item, 1, style, &[], &saved)?;
        if let Some(first) = &original {
            assert_eq!(first, &wires);
        } else {
            original = Some(wires.clone());
        }
        assert_eq!(labels(&body).contains(&"PLL"), style == 2);
        fixed(&body)?;
        outputs(&body, [[0; 2]; 12])?;
        reference(&body, 0)?;
        let inputs = [
            ("0", "63", "64"),
            ("1", "1", "2"),
            ("2", "14", "15"),
            ("3", "61", "62"),
        ];
        let dc: Vec<_> = inputs
            .iter()
            .flat_map(|&(channel, p, n)| {
                let option = if channel == "3" { 4 } else { 2 };
                [(p.to_owned(), option), (n.to_owned(), option)]
            })
            .collect();
        let (dc_wires, cmos) = probe_unit(item, 1, style, &dc, &saved)?;
        assert_eq!(dc_wires, wires);
        for (channel, p, n) in inputs {
            check(&cmos, p, &format!("IN{channel}_DC"), "input")?;
            check(&cmos, n, &format!("IN{channel}_NC"), "no_connect")?;
            assert_eq!(cmos.terminal(n).ok_or(n)?.shape, "line");
        }
        let mut mixed = [[0; 2]; 12];
        mixed[4] = [1, 2];
        mixed[8] = [2, 1];
        for (mode, formats) in [(1, [[1; 2]; 12]), (2, [[2; 2]; 12]), (3, mixed)] {
            let choices = functions(mode, formats);
            let (after, active) = probe_unit(item, 1, style, &choices, &saved)?;
            assert_eq!(after, wires);
            fixed(&active)?;
            reference(&active, mode)?;
            outputs(&active, formats)?;
            bus(&active, mode)?;
        }
    }
    Ok(())
}
