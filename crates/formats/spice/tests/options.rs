use tiara_format_spice::{
    options::parse,
    source::{Problem, scan},
};

#[test]
fn option_spans_survive_comments_continuations_and_duplicate_cards() -> Result<(), Problem> {
    for end in ["\r", "\r\n", "\n"] {
        let text=("\u{feff}Title 😀\n* .OPTIONS TNOM=-1\n.OpTions list, tNom = -12.5; Ω\n+ reltol=1e-3,method=gear $ ignored\n* note\n+ RELTOL\n+=2m\n.OPTIONS TNOM=0\n.end").replace('\n',end);
        let source = scan(&text)?;
        assert_eq!(source.records.len(), 3);
        let entries = parse(&source.records[0])?;
        let expected = [
            ("list", None),
            ("tNom", Some("-12.5")),
            ("reltol", Some("1e-3")),
            ("method", Some("gear")),
            ("RELTOL", Some("2m")),
        ];
        assert_eq!(entries.len(), expected.len());
        for (entry, (key, value)) in entries.iter().zip(expected) {
            assert_eq!(entry.name.text, key);
            assert_eq!(entry.value.as_ref().map(|t| t.text), value);
            for token in std::iter::once(&entry.name).chain(entry.value.as_ref()) {
                assert_eq!(&text[token.bytes.clone()], token.text);
            }
        }
        let last = parse(&source.records[1])?;
        assert_eq!(last[0].value.as_ref().unwrap().text, "0");
    }
    Ok(())
}

#[test]
fn scalar_entries_can_span_multiple_lines_and_empty_cards_keep_their_head() -> Result<(), Problem> {
    let source = scan("Title\n.options ; blank\n.options gmin=\n+ 1e-12, foo_2=+1.5e+02\n.end")?;
    assert!(parse(&source.records[0])?.is_empty());
    let second = parse(&source.records[1])?;
    assert_eq!(second[0].value.as_ref().unwrap().text, "1e-12");
    assert_eq!(second[1].value.as_ref().unwrap().text, "+1.5e+02");
    Ok(())
}

#[test]
fn report_ambiguous_values_at_the_offending_token() -> Result<(), Problem> {
    for (card, token) in [
        (".opt tnom=27", ".opt"),
        (".option tnom=27", ".option"),
        (".options x= ; missing", "="),
        (".options x==1", "="),
        (".options x=1,y=2,", ","),
        (".options x=1,,y=2", ","),
        (".options =12", "="),
        (".options x=1+2", "1+2"),
        (".options x=f(1)", "("),
        (".options x={1m*2}", "{1m*2}"),
        (".options x='a b'", "'a"),
        (".options x=\"a;b\"", "\"a"),
        (".options x=1 y=2 / 3", "/"),
        (".options x=1$comment", "1$comment"),
        (".options x= y=1", "="),
    ] {
        let text = format!("title\n{card}\n.end");
        let deck = scan(&text)?;
        let err = parse(&deck.records[0]).unwrap_err();
        assert_eq!(&text[err.bytes], token, "{card}");
    }
    Ok(())
}
