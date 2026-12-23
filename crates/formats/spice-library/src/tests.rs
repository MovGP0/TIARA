use super::{MAX_BYTES, Subcircuits, codec};
use tiara_format_ports::Import;

#[test]
fn public_interfaces_keep_terminal_and_source_order() -> std::io::Result<()> {
    let source = "\u{feff}* simple library\r\n\
        .include does-not-exist.lib\r\n\
        .sUbCkt Zbuf Out In ; more pins follow\r\n\
        + Vdd Vss PARAMS: gain=2 $ ignore this\r\n\
        .subckt helper a b\r\n.ends helper\r\n\
        X1 In Out helper\r\n.ends ZBuf\r\n\
        .subckt amp n p\r\n.ends\r\n";
    let library = Subcircuits.import(source.as_bytes())?;
    assert_eq!(library.len(), 2);
    assert_eq!(library[0].name, "Zbuf");
    assert_eq!(library[0].terminals, ["Out", "In", "Vdd", "Vss"]);
    assert_eq!(library[0].defaults, "gain=2");
    assert_eq!(library[1].name, "amp");
    assert!(library[1].defaults.is_empty());
    let records = codec::parse(source.trim_start_matches('\u{feff}'))?;
    assert_eq!((records[0].line, records[0].end_line), (3, 8));
    assert_eq!((records[1].line, records[1].end_line), (9, 10));
    Ok(())
}

#[test]
fn parameter_syntax_does_not_add_phantom_terminals() -> std::io::Result<()> {
    for suffix in ["PARAM: K=1", "k=1", "K = 1", "params: K={2 + 3}"] {
        let header = format!(".subckt x 2 1 {suffix}\n.ends");
        let models = Subcircuits.import(header.as_bytes())?;
        assert_eq!(models[0].terminals, ["2", "1"]);
        assert!(models[0].defaults.contains('='));
    }
    Ok(())
}

#[test]
fn ambiguity_is_rejected_by_mapper_without_a_partial_result() -> std::io::Result<()> {
    for input in [
        ".subckt Buf a b\n.ends\n.subckt BUF a b\n.ends",
        ".subckt Buf a A\n.ends",
    ] {
        assert!(!codec::parse(input)?.is_empty());
        assert!(Subcircuits.import(input.as_bytes()).is_err());
    }
    Ok(())
}

#[test]
fn refuses_invalid_input_before_exposing_choices() {
    for invalid in [
        ".subckt a z\n.ends\n.subckt broken b",
        ".ends",
        ".subckt one x\n.ends two",
        ".subckt\n.ends",
        "<Encrypted Library>\n.subckt x y\n.ends",
        ".subckt x y\0\n.ends",
    ] {
        assert!(
            Subcircuits.import(invalid.as_bytes()).is_err(),
            "{invalid:?}"
        );
    }
    assert!(Subcircuits.import(&[0xff, 0xfe]).is_err());
    assert!(Subcircuits.import(&vec![b' '; MAX_BYTES + 1]).is_err());
}

#[test]
fn unrelated_cards_do_not_create_macros() -> std::io::Result<()> {
    assert!(
        Subcircuits
            .import(b"* .subckt fake a b\n.model demo D\n")?
            .is_empty()
    );
    Ok(())
}

#[test]
fn legacy_comment_bytes_never_reach_the_interface() -> std::io::Result<()> {
    let source = b"* \xb5F\n.subckt RC a b ; 25\xb0C\n.ends";
    assert_eq!(Subcircuits.import(source)?[0].terminals, ["a", "b"]);
    for bad in [
        b".subckt \xff a b\n.ends".as_slice(),
        b".subckt RC a \x80\n.ends",
        b".subckt RC a b params: C=1\xb5\n.ends",
    ] {
        assert!(Subcircuits.import(bad).is_err());
    }
    Ok(())
}

#[test]
fn refuses_unsupported_or_malformed_headers() {
    for bad in [
        "+ .subckt x a\n.ends",
        ".subckt x (in out)\n.ends",
        ".subckt x a OPTIONAL: b\n.ends",
        ".subckt x a params:\n.ends",
        ".subckt x a params: nonsense\n.ends",
        ".subckt x a params: K=\n.ends",
        ".subckt x a params: K=1 param: L=2\n.ends",
        ".subckt x a\n.ends x y",
        ".subckt x\n.ends",
        "$CDNENCSTART\n.subckt x a b\n.ends",
    ] {
        assert!(Subcircuits.import(bad.as_bytes()).is_err(), "{bad:?}");
    }
}

#[test]
fn preserves_opaque_defaults_and_quoted_comment_markers() -> std::io::Result<()> {
    let defaults = r#"msg="a  b; $ c" k = {mode == 3}"#;
    let card = format!(".subckt x a b PARAMS:{defaults} ; outside\n.ends");
    assert_eq!(Subcircuits.import(card.as_bytes())?[0].defaults, defaults);
    Ok(())
}
