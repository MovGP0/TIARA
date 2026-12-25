//! Terminal ordering, syntax and physical diagnostics for distributed lines.
use tiara_format_spice::{
    lossy_line::{Card, Family, model, parse},
    model::parse as declaration,
    source::{Problem, Token, scan},
};

fn spelling<'s>(text: &'s str, field: &Token<'s>) -> &'s str {
    let source = &text[field.bytes.clone()];
    assert_eq!(field.text, source);
    source
}

#[test]
fn differential_and_grounded_ports_retain_their_physical_tokens() -> Result<(), Problem> {
    for newline in ["\r", "\n", "\r\n"] {
        let text = "\u{feff}Trace Ω\nO1 a b\n+ c d Pair\ny2 α 0 β 0 Via\n+ lEn =\n+ 25m ; short\nY3 a 0 b 0 Via\n.end".replace('\n',newline);
        let source = scan(&text)?;
        let Card::Ltra { terminals, model } = parse(&source.records[0])? else {
            panic!("expected O")
        };
        assert_eq!(
            terminals
                .iter()
                .map(|t| spelling(&text, t))
                .collect::<Vec<_>>(),
            ["a", "b", "c", "d"]
        );
        assert_eq!(spelling(&text, model), "Pair");
        let Card::Txl {
            terminals,
            model,
            length: Some(len),
        } = parse(&source.records[1])?
        else {
            panic!("expected Y with LEN")
        };
        assert_eq!(
            terminals
                .iter()
                .map(|t| spelling(&text, t))
                .collect::<Vec<_>>(),
            ["α", "0", "β", "0"]
        );
        assert_eq!(spelling(&text, model), "Via");
        assert_eq!(spelling(&text, &len), "25m");
        assert!(matches!(
            parse(&source.records[2])?,
            Card::Txl { length: None, .. }
        ));
    }
    Ok(())
}

#[test]
fn declarations_preserve_spelling_and_absent_parameters() -> Result<(), Problem> {
    let text = "Pair Ω\n.model Pair LtRa (R=1, L=250n\n+ g=0, C=100p, len=2)\n.MODEL Via TXL length=2e-2 c=3p L=1n\n.end";
    let source = scan(text)?;
    let first = declaration(&source.records[0])?;
    let second = declaration(&source.records[1])?;
    let pair = model(&first)?;
    let via = model(&second)?;
    assert_eq!(pair.family, Family::Ltra);
    assert_eq!(spelling(text, pair.name), "Pair");
    assert_eq!(spelling(text, pair.length), "2");
    assert_eq!(
        [
            pair.resistance,
            pair.inductance,
            pair.conductance,
            pair.capacitance
        ]
        .map(|v| v.map(|t| spelling(text, t))),
        [Some("1"), Some("250n"), Some("0"), Some("100p")]
    );
    assert_eq!(via.family, Family::Txl);
    assert_eq!(spelling(text, via.length), "2e-2");
    assert!(via.resistance.is_none() && via.conductance.is_none());
    Ok(())
}

#[test]
fn invalid_cards_point_at_the_original_field() -> Result<(), Problem> {
    for (line, invalid) in [
        ("T1 a 0 b 0 m", "T1"),
        ("O1 a 0 b 0", "O1"),
        ("o1 a 0 b 0 m LEN=1", "LEN=1"),
        ("Y1 a return b 0 m", "return"),
        ("y1 a 0 b 3 m", "3"),
        ("Y1 a 0 b 0 m LENGTH=1", "LENGTH"),
        ("Y1 a 0 b 0 m LEN=1\n+ len=2", "len"),
        ("Y1 a 0 b 0 m LEN=", "="),
        ("Y1 a 0 b 0 m LEN=,1", ","),
        ("O1 a 0 b 0 foo=1", "="),
    ] {
        let text = format!("Ω\n{line}\n.end");
        let source = scan(&text)?;
        let error = parse(&source.records[0]).unwrap_err();
        assert_eq!(&text[error.bytes], invalid, "{line}");
    }
    Ok(())
}

#[test]
fn model_keywords_are_specific_to_the_declared_family() -> Result<(), Problem> {
    for (body, invalid) in [
        ("LTRA R=1", "LTRA"),
        ("txl l=1", "txl"),
        ("LTRA LENGTH=1", "LENGTH"),
        ("TXL len=1", "len"),
        ("TXL LENGTH=1 R=1\n+ r=2", "r"),
        ("LTRA LEN=2\n+ len=1", "len"),
        ("LTRA LEN=1 REL=2", "REL"),
        ("CPL LENGTH=1", "CPL"),
    ] {
        let text = format!("Ω\n.model pair {body}\n.end");
        let source = scan(&text)?;
        let card = declaration(&source.records[0])?;
        let error = model(&card).unwrap_err();
        assert_eq!(&text[error.bytes], invalid, "{body}");
    }
    Ok(())
}
