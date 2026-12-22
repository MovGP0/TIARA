use super::*;

#[test]
fn index_template_has_separate_typed_arguments_and_shared_main_style() {
    let value = serde_json::to_value(parse(r"\i(a,i)").unwrap()).unwrap();
    assert_eq!(value["lines"][0][0]["type"], "index");
    assert_eq!(value["lines"][0][0]["base"][0]["value"], "a");
    assert_eq!(value["lines"][0][0]["index"][0]["value"], "i");
    let style = EquationStyle::default();
    assert_eq!(value["indexSize"], style.ratios.index_size);
    assert_eq!(value["indexOverlap"], style.ratios.index_overlap);
}

#[test]
fn mixed_scripts_and_fractions_keep_argument_boundaries_and_plain_source_literal() {
    let source = r"\i(\e(x,2),\f((a,b),\i(Ω,😀),tail))";
    let parsed = parse(source).unwrap();
    let value = serde_json::to_value(&parsed).unwrap();
    let index = &value["lines"][0][0];
    assert_eq!(index["base"][0]["type"], "exponent");
    assert_eq!(index["index"][0]["type"], "fraction");
    assert_eq!(index["index"][0]["numerator"][0]["value"], "(a,b)");
    assert_eq!(index["index"][0]["denominator"][0]["type"], "index");
    assert_eq!(index["index"][0]["denominator"][1]["value"], ",tail");
    let plain = serde_json::to_value(interpret(source, TextFormat::Plain).unwrap()).unwrap();
    assert_eq!(plain["lines"][0][0]["type"], "text");
    assert_eq!(plain["lines"][0][0]["value"], source);
    let empty = serde_json::to_value(parse(r"\i(,)\i(a,i)").unwrap()).unwrap();
    assert_eq!(empty["lines"][0][0]["base"], serde_json::json!([]));
    assert_eq!(empty["lines"][0][0]["index"], serde_json::json!([]));
    assert_eq!(empty["lines"][0].as_array().unwrap().len(), 2);
}

#[test]
fn index_errors_name_the_command_and_share_line_and_mixed_nesting_limits() {
    for (source, reason) in [(r"\i(a)", "comma"), (r"\i(a,i", "closing")] {
        let error = parse(&format!("line\n{source}")).unwrap_err();
        assert_eq!(error.line, 2);
        assert!(error.message.contains("Index"));
        assert!(error.message.contains(reason));
    }
    let source = format!(
        "{}x{}",
        r"\i(a,".repeat(MAX_NESTING),
        ")".repeat(MAX_NESTING)
    );
    assert!(parse(&source).is_ok());
    assert!(
        parse(&format!(r"\e(x,{source})"))
            .unwrap_err()
            .message
            .contains("64")
    );
}
