use super::*;

#[test]
fn special_character_template_is_a_typed_overlay_with_shared_main_overlap() {
    let value = serde_json::to_value(parse(r"\o(U,^)").unwrap()).unwrap();
    assert_eq!(value["lines"][0][0]["type"], "overlay");
    assert_eq!(value["lines"][0][0]["base"][0]["value"], "U");
    assert_eq!(value["lines"][0][0]["accent"][0]["value"], "^");
    assert_eq!(
        value["specialOverlap"],
        EquationStyle::default().ratios.special_overlap
    );
}

#[test]
fn overlays_keep_nested_arguments_parentheses_empty_arguments_and_plain_source() {
    let source = r"\o(\i(U,0),\e(^,2))\o((a,b),^,z)\o(,)";
    let value = serde_json::to_value(parse(source).unwrap()).unwrap();
    assert_eq!(value["lines"][0][0]["base"][0]["type"], "index");
    assert_eq!(value["lines"][0][0]["accent"][0]["type"], "exponent");
    assert_eq!(value["lines"][0][1]["base"][0]["value"], "(a,b)");
    assert_eq!(value["lines"][0][1]["accent"][0]["value"], "^,z");
    assert_eq!(value["lines"][0][2]["base"], serde_json::json!([]));
    assert_eq!(value["lines"][0][2]["accent"], serde_json::json!([]));
    let plain = serde_json::to_value(interpret(source, TextFormat::Plain).unwrap()).unwrap();
    assert_eq!(plain["lines"][0][0]["type"], "text");
    assert_eq!(plain["lines"][0][0]["value"], source);
}

#[test]
fn overlay_errors_name_the_command_and_share_mixed_nesting_limits() {
    for (source, reason) in [(r"\o(U)", "comma"), (r"\o(U,^", "closing")] {
        let error = parse(&format!("line\n{source}")).unwrap_err();
        assert_eq!(error.line, 2);
        assert!(error.message.contains("Overlay"));
        assert!(error.message.contains(reason));
    }
    let source = format!(
        "{}x{}",
        r"\o(U,".repeat(MAX_NESTING),
        ")".repeat(MAX_NESTING)
    );
    assert!(parse(&source).is_ok());
    assert!(
        parse(&format!(r"\i(a,{source})"))
            .unwrap_err()
            .message
            .contains("64")
    );
}
