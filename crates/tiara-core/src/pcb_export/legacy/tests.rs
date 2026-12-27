use super::encode;
use tiara_circuit::pcb::{Board, Component, Net, Pad};

fn resistor() -> Board {
    Board {
        parts: vec![Component {
            reference: "R7".into(),
            value: "10k".into(),
            footprint: "AXIAL".into(),
            pads: vec!["2".into(), "1".into()],
        }],
        nets: vec![Net {
            name: "IN".into(),
            pads: vec![Pad {
                reference: "R7".into(),
                number: "2".into(),
            }],
        }],
    }
}

#[test]
fn bracket_formats_keep_empty_fields_and_only_connected_pads() -> Result<(), String> {
    for mode in [2, 5, 6, 7] {
        let (net, extra) = encode(&resistor(), mode)?;
        let contact = if mode == 5 { "R7-2" } else { "R7,2" };
        let expected = [
            "[", "R7", "AXIAL", "10k", "", "", "", "]", "(", "IN", contact, ")", "", "",
        ];
        assert_eq!(net, expected.join("\r\n").as_bytes());
        assert_eq!(extra, None);
    }
    Ok(())
}

#[test]
fn nested_formats_bind_explicit_pad_numbers_without_shorting_loose_pads() -> Result<(), String> {
    let board = resistor();
    let (orcad, extra) = encode(&board, 1)?;
    assert!(extra.is_none());
    let text = std::str::from_utf8(&orcad).map_err(|why| why.to_string())?;
    assert!(text.contains("OrCAD/PCB II"));
    assert!(text.ends_with(" ( 12345688 AXIAL R7 10k\r\n  ( 2 IN )\r\n )\r\n)\r\n"));
    let (pcad, extra) = encode(&board, 4)?;
    assert!(extra.is_none());
    let text = std::str::from_utf8(&pcad).map_err(|why| why.to_string())?;
    assert!(text.contains("{ENVIRONMENT LAYS.PCB}"));
    assert!(text.contains("{I AXIAL.PRT R7\r\n    {CN\r\n    2 IN\r\n    }"));
    assert_eq!(text.matches('{').count(), text.matches('}').count());
    Ok(())
}

#[test]
fn redac_continuations_repeat_contact_eight_then_fifteen() -> Result<(), String> {
    let mut board = resistor();
    let numbers: Vec<_> = (1..=16).map(|p| p.to_string()).collect();
    board.nets[0].pads = numbers
        .iter()
        .map(|number| Pad {
            reference: "R7".into(),
            number: number.clone(),
        })
        .collect();
    board.parts[0].pads = numbers;
    let (net, cmp) = encode(&board, 3)?;
    let cmp = cmp.ok_or("Missing REDAC component file.")?;
    assert!(cmp.ends_with(b".REF\r\n\r\n.REM 10k\r\nR7        AXIAL\r\n.EOD\r\n\r\n"));
    let text = std::str::from_utf8(&net).map_err(|why| why.to_string())?;
    assert!(text.contains(".CON\r\n.COD 2\r\n"));
    assert!(text.contains("R7 8 \r\nR7 8 R7 9 "));
    assert!(text.ends_with("R7 15 \r\nR7 15 R7 16 \r\n.EOD\r\n"));
    Ok(())
}

#[test]
fn legacy_grammar_does_not_allow_injected_records() -> Result<(), String> {
    let mut board = resistor();
    board.parts[0].value = "10 k".into();
    assert!(encode(&board, 1).is_err());
    let (tango, _) = encode(&board, 2)?;
    let (protel, _) = encode(&board, 5)?;
    assert!(tango.starts_with(b"[\r\nR7\r\nAXIAL\r\n10k\r\n"));
    assert!(protel.starts_with(b"[\r\nR7\r\nAXIAL\r\n10 k\r\n"));
    board.parts[0].value = "1k\r\n.EOD".into();
    for mode in 1..=7 {
        assert!(encode(&board, mode).is_err());
    }
    board.parts[0].value = "1k".into();
    for (mode, bad) in [(3, ".EOD"), (3, "R1234567890"), (5, "R7-1")] {
        board.parts[0].reference = bad.into();
        board.nets[0].pads[0].reference = bad.into();
        assert!(encode(&board, mode).is_err());
    }
    Ok(())
}

#[test]
fn ambiguous_identifiers_and_malformed_boards_fail_before_export() {
    for mode in [0, 8, 255] {
        assert!(encode(&resistor(), mode).is_err());
    }
    for bad in ["", "R1,2", "R[1]", "R 1", "Ω", "R\n1"] {
        let mut board = resistor();
        board.parts[0].reference = bad.into();
        board.nets[0].pads[0].reference = bad.into();
        assert!(encode(&board, 2).is_err());
    }
    for bad in ["0", "01", "A1", "1.1", "2147483648"] {
        let mut board = resistor();
        board.parts[0].pads[1] = bad.into();
        assert!(encode(&board, 7).is_err());
    }
    let mut board = resistor();
    board.nets[0].pads[0].number = "3".into();
    assert!(encode(&board, 4).is_err());
    board.nets[0].pads[0].number = "1".into();
    let mut duplicate = board.nets[0].clone();
    duplicate.name = "OUT".into();
    board.nets.push(duplicate);
    assert!(encode(&board, 1).is_err());
}
