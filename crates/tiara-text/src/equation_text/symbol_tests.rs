use super::*;

#[test]
fn symbol_template_has_one_recursive_argument_without_a_comma_requirement() {
    let parsed = parse(r"\s(b)").unwrap();
    let value = serde_json::to_value(&parsed).unwrap();
    assert_eq!(value["lines"][0][0]["type"], "symbol");
    assert_eq!(value["lines"][0][0]["content"][0]["value"], "b");
    assert_eq!(parsed.symbol_sources(), Some(vec![(1, "b")]));
    let nested = parse(r"\s((a,b),\f(n,\e(x,2)))").unwrap();
    assert_eq!(
        nested.symbol_sources(),
        Some(vec![(1, "(a,b),"), (1, "n"), (1, "x"), (1, "2")])
    );
}

#[test]
fn symbol_scope_is_inherited_by_nested_formats_and_restored_for_following_text() {
    let parsed = parse("before\\s(\\i(b,\\o(c,d)))after\n\\f(n,\\s(e))tail").unwrap();
    assert_eq!(
        parsed.symbol_sources(),
        Some(vec![(1, "b"), (1, "c"), (1, "d"), (2, "e")])
    );
    assert_eq!(
        parse(r"\s()\s(\s(b))").unwrap().symbol_sources(),
        Some(vec![(1, "b")])
    );
    assert_eq!(parse(r"\s()").unwrap().symbol_sources(), Some(vec![]));
    assert_eq!(parse(r"plain \f(a,b)").unwrap().symbol_sources(), None);
}

#[test]
fn plain_symbol_markup_stays_literal_and_no_font_scope_is_requested() {
    let source = r"\s(b)\s(w)\s(f)";
    let plain = interpret(source, TextFormat::Plain).unwrap();
    assert_eq!(plain.symbol_sources(), None);
    assert_eq!(
        serde_json::to_value(plain).unwrap()["lines"][0][0]["value"],
        source
    );
}

#[test]
fn malformed_symbol_arguments_and_mixed_nesting_have_named_errors() {
    let error = parse("plain\n\\s(b").unwrap_err();
    assert_eq!(error.line, 2);
    assert!(error.message.contains("Symbol"));
    let source = format!("{}b{}", r"\s(".repeat(MAX_NESTING), ")".repeat(MAX_NESTING));
    assert!(parse(&source).is_ok());
    assert!(
        parse(&format!(r"\f(n,{source})"))
            .unwrap_err()
            .message
            .contains("64")
    );
}
