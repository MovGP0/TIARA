use super::*;
use crate::equation_style::EquationStyle;

fn text(value: &str) -> EquationNode {
    EquationNode::Text {
        value: value.into(),
    }
}

#[test]
fn fraction_template_has_typed_arguments_and_shared_main_style_ratios() {
    let parsed = parse(r"\f(n,d)").unwrap();
    assert_eq!(
        parsed.lines,
        vec![vec![EquationNode::Fraction {
            numerator: vec![text("n")],
            denominator: vec![text("d")]
        }]]
    );
    let style = EquationStyle::default();
    assert_eq!(
        parsed.fraction_distance.to_bits(),
        style.ratios.fraction_distance.to_bits()
    );
    assert_eq!(parsed.line_height.to_bits(), style.line_height.to_bits());
    assert_eq!(
        serde_json::to_value(&parsed).unwrap()["lines"][0][0]["type"],
        "fraction"
    );
}

#[test]
fn format_aware_preview_keeps_plain_markup_literal() {
    let source = "\\f(n,d)\n\\q(x,2)";
    assert_eq!(
        interpret(source, TextFormat::Plain).unwrap().lines,
        vec![vec![text(r"\f(n,d)")], vec![text(r"\q(x,2)")]]
    );
    assert!(interpret(source, TextFormat::Tina).is_err());
}

#[test]
fn nested_fractions_split_only_the_first_comma_at_the_current_parenthesis_depth() {
    let parsed = parse(r"prefix \f((a,b),\f(Ω,😀),z) suffix").unwrap();
    assert_eq!(
        parsed.lines,
        vec![vec![
            text("prefix "),
            EquationNode::Fraction {
                numerator: vec![text("(a,b)")],
                denominator: vec![
                    EquationNode::Fraction {
                        numerator: vec![text("Ω")],
                        denominator: vec![text("😀")]
                    },
                    text(",z")
                ],
            },
            text(" suffix")
        ]]
    );
}

#[test]
fn empty_arguments_and_repeated_fractions_remain_distinct_nodes() {
    let parsed = parse(r"\f(,)\f(x,y)").unwrap();
    assert_eq!(
        parsed.lines[0],
        vec![
            EquationNode::Fraction {
                numerator: vec![],
                denominator: vec![]
            },
            EquationNode::Fraction {
                numerator: vec![text("x")],
                denominator: vec![text("y")]
            }
        ]
    );
}

#[test]
fn source_lines_preserve_unicode_spaces_tabs_and_literal_non_command_backslashes() {
    assert_eq!(
        parse("  Ω😀\t\\path\r\n\rnext\n").unwrap().lines,
        vec![vec![text("  Ω😀\t\\path")], vec![], vec![text("next")]]
    );
    assert!(parse("").unwrap().lines.is_empty());
    assert_eq!(parse("\n\n").unwrap().lines, vec![vec![], vec![]]);
    assert_eq!(
        parse(r"\f is ordinary text").unwrap().lines,
        vec![vec![text(r"\f is ordinary text")]]
    );
}

#[test]
fn malformed_and_unsupported_commands_have_named_errors_with_their_source_line() {
    for (source, reason) in [
        (r"\f(n)", "comma"),
        (r"\f(n,d", "closing"),
        (r"\q(x,2)", "not supported"),
        (r"\a(Link)", "comma"),
    ] {
        let error = parse(&format!("Ω😀\n{source}")).unwrap_err();
        assert_eq!(error.line, 2);
        assert!(error.to_string().contains(reason), "{error}");
    }
}

#[test]
fn anchor_parses_the_caption_and_keeps_the_destination_literal() {
    let destination = r"http:\\example.com/path?q=(a,b),c";
    let source = format!(r"See \a(Link \f(1,2),{destination}) now");
    let parsed = parse(&source).unwrap();
    assert_eq!(
        parsed.lines[0],
        [
            text("See "),
            EquationNode::Anchor {
                caption: vec![
                    text("Link "),
                    EquationNode::Fraction {
                        numerator: vec![text("1")],
                        denominator: vec![text("2")]
                    }
                ],
                destination: destination.into(),
            },
            text(" now")
        ]
    );
    assert!(parsed.contains_anchor(destination));
    assert!(!parsed.contains_anchor("https://example.com"));
    assert!(
        !interpret(&source, TextFormat::Plain)
            .unwrap()
            .contains_anchor(destination)
    );
}

#[test]
fn input_and_recursion_limits_are_explicit_and_do_not_truncate_source() {
    assert!(parse(&"Ω".repeat(MAX_SOURCE_BYTES / 2)).is_ok());
    assert!(
        parse(&"Ω".repeat(MAX_SOURCE_BYTES / 2 + 1))
            .unwrap_err()
            .to_string()
            .contains("65,536")
    );
    let mut source = "n".to_owned();
    for _ in 0..MAX_NESTING {
        source = format!(r"\f({source},d)");
    }
    assert!(parse(&source).is_ok());
    assert!(
        parse(&format!(r"\f({source},d)"))
            .unwrap_err()
            .to_string()
            .contains("nesting")
    );
    assert!(
        parse("bad\0text")
            .unwrap_err()
            .to_string()
            .contains("control")
    );
}
