//! Coupled line syntax and physical source ranges.
use tiara_format_spice::{
    cpl::{model, parse},
    source::{Problem, Token, scan},
};

fn spelling<'s>(text: &'s str, field: &Token<'_>) -> &'s str {
    let source = &text[field.bytes.clone()];
    assert_eq!(field.text, source);
    source
}

#[test]
fn ports_keep_distinct_returns_and_length_overrides() -> Result<(), Problem> {
    for newline in ["\r", "\n", "\r\n"] {
        let text = "\u{feff}Trace Ω\np1 α len near\n+ β out far Wire\n+ LeN =\n+ 25m ; short\nP2 a 0 b 0 LEN\n.end".replace('\n',newline);
        let source = scan(&text)?;
        let card = parse(&source.records[0])?;
        assert_eq!(
            card.terminals
                .iter()
                .map(|t| spelling(&text, t))
                .collect::<Vec<_>>(),
            ["α", "len", "near", "β", "out", "far"]
        );
        assert_eq!(spelling(&text, card.model), "Wire");
        assert_eq!(
            card.length.as_ref().map(|v| spelling(&text, v)),
            Some("25m")
        );
        let single = parse(&source.records[1])?;
        assert_eq!(single.terminals.len(), 4);
        assert_eq!(single.model.text, "LEN");
        assert!(single.length.is_none());
    }
    Ok(())
}

#[test]
fn vectors_retain_each_continued_coefficient_in_source_units() -> Result<(), Problem> {
    let text = "Ω\n.model Pair CpL(Length=2.5e-2, L=(200n, 20n,\r\n+ 250n), C=110p,-3p 105p)\n.MODEL Via cpl length = 1\n+R=1 0 2\n+L=3n 0 4n\n+G=0 0\n+C=10p -1p 11p ; inline\n.end";
    let source = scan(text)?;
    let pair = model(&source.records[0])?;
    assert_eq!(spelling(text, &pair.name), "Pair");
    assert_eq!(spelling(text, &pair.family), "CpL");
    assert_eq!(spelling(text, &pair.length), "2.5e-2");
    let values = |v: &[Token<'_>]| v.iter().map(|t| spelling(text, t)).collect::<Vec<_>>();
    assert_eq!(values(&pair.inductance), ["200n", "20n", "250n"]);
    assert_eq!(values(&pair.capacitance), ["110p", "-3p", "105p"]);
    assert!(pair.resistance.is_empty());
    assert!(pair.conductance.is_empty());
    let via = model(&source.records[1])?;
    assert_eq!(values(&via.resistance), ["1", "0", "2"]);
    assert_eq!(values(&via.conductance), ["0", "0"]);
    assert_eq!(values(&via.inductance), ["3n", "0", "4n"]);
    assert_eq!(values(&via.capacitance), ["10p", "-1p", "11p"]);
    Ok(())
}

#[test]
fn eight_signals_allow_four_complete_packed_triangles() -> Result<(), Problem> {
    let vector = ["0"; 36].join(",");
    let text = format!(
        "Ω\nP1 a b c d e f g h 0 i j k l m n o p 0 line LEN=1\n.model line CPL(LENGTH=(1),R=({vector}),G=({vector}),C=({vector}),L=({vector}))"
    );
    let source = scan(&text)?;
    let card = parse(&source.records[0])?;
    assert_eq!(card.terminals.len(), 18);
    assert_eq!(card.length.as_ref().map(|v| spelling(&text, v)), Some("1"));
    assert_eq!(model(&source.records[1])?.inductance.len(), 36);
    Ok(())
}

#[test]
fn oversized_vectors_highlight_the_first_excess_entry() -> Result<(), Problem> {
    let vector = ["0"; 36].join(",");
    let text = format!("Ω\n.model wire CPL LENGTH=1 L=1 C={vector}\n+ 37p");
    let source = scan(&text)?;
    let error = model(&source.records[0]).unwrap_err();
    assert_eq!(&text[error.bytes], "37p");
    Ok(())
}

#[test]
fn invalid_instances_point_to_the_physical_token() -> Result<(), Problem> {
    for (line, invalid) in [
        ("T1 a 0 b 0 wire", "T1"),
        ("P1 a 0 b 0", "P1"),
        ("P1 a b 0 c 0 wire", "P1"),
        ("P1 a b c d e f g h i 0 j k l m n o p q r 0 wire", "P1"),
        ("P1 a, 0 b 0 wire", ","),
        ("P1 a 0 b 0 wire length=1", "length"),
        ("P1 a 0 b 0 wire LEN=1\n+ len=2", "len"),
        ("P1 a 0 b 0 wire LEN=", "="),
        ("P1 a 0 b 0 wire LEN=,1", ","),
        ("P1 a 0 b 0 wire LEN=1 2", "2"),
    ] {
        let text = format!("Ω\n{line}\n.end");
        let source = scan(&text)?;
        let error = parse(&source.records[0]).unwrap_err();
        assert_eq!(&text[error.bytes], invalid, "{line}");
    }
    Ok(())
}

#[test]
fn malformed_declarations_never_drop_an_assignment() -> Result<(), Problem> {
    for (body, invalid) in [
        ("TXL LENGTH=1", "TXL"),
        ("CPL L=1 C=1", "CPL"),
        ("CPL LENGTH=1 C=1", "CPL"),
        ("CPL LENGTH=1 L=1", "CPL"),
        ("CPL len=1 L=1 C=1", "len"),
        ("CPL LENGTH=1 2 L=1 C=1", "2"),
        ("CPL LENGTH=1 L=1 C=1\n+ l=2", "l"),
        ("CPL LENGTH=1 L= C=1", "L"),
        ("CPL LENGTH=1 L=1 C=", "C"),
        ("CPL LENGTH=1 L=1 C=()", ")"),
        ("CPL LENGTH=1 L=(1,2,) C=1", ","),
        ("CPL LENGTH=1 L=1,,2 C=1", ","),
        ("CPL LENGTH=1 L=(1,2 C=1", "("),
        ("CPL(LENGTH=1 L=1 C=2", "("),
        ("CPL(LENGTH=1 L=1 C=2) extra", "extra"),
        ("CPL LENGTH=1 L=1 C=1)", ")"),
        ("CPL LENGTH=1 L=1 C=1,", ","),
        ("CPL LENGTH=1 L=1 C=1\n+ FREQ=1", "FREQ"),
    ] {
        let text = format!("Ω\n.model wire {body}\n.end");
        let source = scan(&text)?;
        let error = model(&source.records[0]).unwrap_err();
        assert_eq!(&text[error.bytes], invalid, "{body}");
    }
    Ok(())
}
