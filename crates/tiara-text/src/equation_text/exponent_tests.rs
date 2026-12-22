use super::*;

#[test]
fn exponent_template_has_typed_arguments_and_shared_main_style() {
    let parsed = parse(r"\e(x,2)").unwrap();
    let value = serde_json::to_value(&parsed).unwrap();
    assert_eq!(value["lines"][0][0]["type"], "exponent");
    assert_eq!(value["lines"][0][0]["base"][0]["value"], "x");
    assert_eq!(value["lines"][0][0]["exponent"][0]["value"], "2");
    let style = EquationStyle::default();
    assert_eq!(value["exponentSize"], style.ratios.exponent_size);
    assert_eq!(value["exponentOverlap"], style.ratios.exponent_overlap);
}

#[test]
fn exponents_and_fractions_nest_in_each_argument_without_reinterpreting_plain_source() {
    let source = r"Ω \e(\f((a,b),c),\e(x,2),z) end";
    let value = serde_json::to_value(parse(source).unwrap()).unwrap();
    let exponent = &value["lines"][0][1];
    assert_eq!(exponent["base"][0]["type"], "fraction");
    assert_eq!(exponent["base"][0]["numerator"][0]["value"], "(a,b)");
    assert_eq!(exponent["exponent"][0]["type"], "exponent");
    assert_eq!(exponent["exponent"][1]["value"], ",z");
    let plain = serde_json::to_value(interpret(source, TextFormat::Plain).unwrap()).unwrap();
    assert_eq!(plain["lines"][0][0]["type"], "text");
    assert_eq!(plain["lines"][0][0]["value"], source);
    let in_fraction = serde_json::to_value(parse(r"\f(\e(x,2),\e(,))").unwrap()).unwrap();
    assert_eq!(
        in_fraction["lines"][0][0]["denominator"][0]["base"],
        serde_json::json!([])
    );
}

#[test]
fn exponent_errors_name_the_command_and_keep_line_and_nesting_limits() {
    for (source, reason) in [(r"\e(x)", "comma"), (r"\e(x,2", "closing")] {
        let error = parse(&format!("line\n{source}")).unwrap_err();
        assert_eq!(error.line, 2);
        assert!(error.message.contains("Exponent"));
        assert!(error.message.contains(reason));
    }
    let source = format!(
        "{}x{}",
        r"\e(x,".repeat(MAX_NESTING),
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
