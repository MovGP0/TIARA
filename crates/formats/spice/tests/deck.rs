use std::io;
use tiara_format_spice::{Analysis, Card, Scale, Startup, decode, encode};

#[test]
fn filter_retains_subcircuits_probe_and_trailing_whitespace() -> io::Result<()> {
    let path = std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join("Spice/filter.cir");
    let mut bytes = std::fs::read(path)?;
    bytes.extend_from_slice(b" \t\r\n");
    let file = decode(&bytes)?;
    assert_eq!(encode(&file)?, bytes);
    assert_eq!(
        file.sections()?.termination,
        tiara_format_spice::Termination::Circuit
    );
    let statements = file.statements();
    assert_eq!(
        statements
            .iter()
            .filter(|s| matches!(
                s.card(),
                Card::Directive {
                    keyword: ".SUBCKT",
                    ..
                }
            ))
            .count(),
        2
    );
    assert!(statements.iter().any(|s| matches!(
        s.card(),
        Card::Directive {
            keyword: ".PROBE",
            ..
        }
    )));
    Ok(())
}

#[test]
fn logical_cards_preserve_exact_physical_lines() -> io::Result<()> {
    let source = b"\xef\xbb\xbfMy test\r\n* hi\n R1 a 0\r\n* continuation next\r+ 1Meg  tc=0\r.foo {a*b}\n.tran 1n 1u 0 2n SKIPBP\n.end";
    let deck = decode(source)?;
    assert_eq!(encode(&deck)?, source);
    let cards = deck.statements();
    assert_eq!(cards[0].lines, 1..4);
    assert_eq!(
        cards[0].card(),
        Card::Device {
            reference: "R1",
            fields: "a 0 1Meg  tc=0"
        }
    );
    assert_eq!(
        cards[1].card(),
        Card::Directive {
            keyword: ".foo",
            arguments: "{a*b}"
        }
    );
    assert!(matches!(
        Analysis::parse(cards[2].card())?,
        Some(Analysis::Transient {
            startup: Some(Startup::SkipBp),
            ..
        })
    ));
    Ok(())
}

#[test]
fn analyses_preserve_suffixes_and_nested_source_order() -> io::Result<()> {
    for value in [
        ".OP",
        ".AC OCT 12 1m 10Meg",
        ".DC LIN V1 0 5 1 V2 1 -1 -1",
        ".TRAN 2n 1u 0 1n UIC",
    ] {
        let request = Analysis::parse(Card::parse(value))?
            .ok_or_else(|| io::Error::other("missing analysis"))?;
        assert_eq!(request.to_string(), value);
    }
    assert!(matches!(
        Analysis::parse(Card::parse(".ac dec 1 5 10"))?,
        Some(Analysis::Ac {
            scale: Scale::Decade,
            ..
        })
    ));
    for bad in [".op x", ".ac lin 0 1 2", ".dc V1 1 2", ".tran UIC"] {
        assert!(Analysis::parse(Card::parse(bad)).is_err());
    }
    Ok(())
}

#[test]
fn bad_boundaries_are_rejected_on_input_and_after_mutation() -> io::Result<()> {
    for text in [
        "",
        "no end\nR1 1 0 5\n",
        "T\n+ orphan\n.END",
        "T\n.end\nV1 x 0 2",
        "T\n.ENDS\n.END",
        "T\n.SUBCKT X\n.END",
        "T\n.CONTROL\n.END",
        "T\n\0\n.end",
    ] {
        assert!(decode(text.as_bytes()).is_err(), "{text:?}");
    }
    let mut deck = decode(b"Title\nR1 1 0 1k\n.END\n")?;
    deck.body[0].text.push_str("\n.END");
    assert!(deck.encode().is_err());
    Ok(())
}

#[test]
fn every_spice_example_keeps_original_cards_and_terminators() -> io::Result<()> {
    let dir = std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join("Spice");
    let mut count = 0;
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("cir"))
        {
            let bytes = std::fs::read(&path)?;
            let deck = decode(&bytes)
                .map_err(|why| io::Error::other(format!("{}: {why}", path.display())))?;
            assert!(encode(&deck)? == bytes, "Changed {}", path.display());
            count += 1;
        }
    }
    assert!(count >= 3);
    Ok(())
}
