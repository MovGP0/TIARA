use super::*;

#[test]
fn every_global_parameter_validation_error_has_specific_text() {
    let cases = [
        (
            GlobalParameterValidationError::EmptyName { row: 2 },
            "Parameter row 2 has no name.",
        ),
        (
            GlobalParameterValidationError::EmptyValue { row: 3 },
            "Parameter row 3 has no value.",
        ),
        (
            GlobalParameterValidationError::ReservedName("time".to_owned()),
            "time is a reserved name.",
        ),
        (
            GlobalParameterValidationError::DuplicateName("gain".to_owned()),
            "gain is used more than once.",
        ),
        (
            GlobalParameterValidationError::InvalidNameStart("1gain".to_owned()),
            "1gain must start with an ASCII letter.",
        ),
        (
            GlobalParameterValidationError::InvalidNameCharacter("bad-name".to_owned()),
            "bad-name can contain only ASCII letters, digits, and underscores.",
        ),
    ];

    for (error, expected) in cases {
        assert_eq!(error.to_string(), expected);
    }
}

struct NumericEvaluator;

impl ExpressionEvaluator for NumericEvaluator {
    fn evaluate(&self, expression: &str, _context: &[ExpressionRecord]) -> Result<f64, String> {
        expression.parse::<f64>().map_err(|error| error.to_string())
    }
}

#[test]
fn validation_reports_the_first_global_row_error() {
    let rows = vec![
        GlobalParameterRow::new("Gain", "1", true),
        GlobalParameterRow::new("gain", "2", true),
    ];
    assert_eq!(
        validate_global_parameter_rows(&rows, &[]),
        Err(GlobalParameterValidationError::DuplicateName(
            "gain".to_owned()
        ))
    );
    assert_eq!(
        validate_global_parameter_rows(&[GlobalParameterRow::new("temp", "1", true)], &[]),
        Err(GlobalParameterValidationError::ReservedName(
            "temp".to_owned()
        ))
    );
    assert_eq!(
        validate_global_parameter_rows(
            &[GlobalParameterRow::new("HIDDEN", "1", true)],
            &["HIDDEN".to_owned()]
        ),
        Err(GlobalParameterValidationError::ReservedName(
            "HIDDEN".to_owned()
        ))
    );
}

#[test]
fn formatting_splits_visible_and_configuration_assignments() {
    let mut hidden = GlobalParameterRow::new("internal", "2", true);
    hidden.set_visible(false);
    let formatted =
        format_global_parameter_text(&[GlobalParameterRow::new("gain", "1", true), hidden]);

    assert_eq!(formatted.visible_assignments, ["gain=1"]);
    assert_eq!(formatted.configuration_names, ["internal"]);
    assert_eq!(formatted.all_assignments(), ["gain=1", "internal=2"]);
    assert_eq!(
        formatted.lines(),
        ["gain=1", CONFIGURATION_BEGIN, "internal", CONFIGURATION_END]
    );
}

#[test]
fn evaluation_is_temporary_and_includes_supplied_context() -> Result<(), String> {
    let auxiliary = vec![ExpressionRecord {
        name: "aux".to_owned(),
        expression: String::new(),
        result: Some(4.0),
    }];
    let records = evaluate_parameter_expressions(
        &[GlobalParameterRow::new("gain", "2", true)],
        &auxiliary,
        &[],
        &NumericEvaluator,
    )?;

    assert_eq!(records[0].result, Some(2.0));
    assert_eq!(records[1], auxiliary[0]);
    Ok(())
}

#[test]
fn compatible_refresh_preserves_configuration_and_skips_the_attached_object() {
    let mut objects = vec![
        ParameterTextObject {
            id: 1,
            object_type: 8,
            state: 2,
            lines: vec!["old=1".to_owned()],
            bounds: Bounds {
                width: 5.0,
                height: 1.0,
                ..Bounds::default()
            },
        },
        ParameterTextObject {
            id: 2,
            object_type: 8,
            state: 2,
            lines: vec![
                CONFIGURATION_BEGIN.to_owned(),
                "gain".to_owned(),
                CONFIGURATION_END.to_owned(),
            ],
            bounds: Bounds {
                width: 5.0,
                height: 1.0,
                ..Bounds::default()
            },
        },
    ];

    let invalidations = refresh_parameter_text_objects(
        &mut objects,
        Some(1),
        &["gain=global".to_owned(), "offset=2".to_owned()],
    );

    assert_eq!(objects[0].lines, ["old=1"]);
    assert_eq!(
        objects[1].lines,
        ["offset=2", CONFIGURATION_BEGIN, "gain", CONFIGURATION_END]
    );
    assert_eq!(invalidations.len(), 1);
}

#[test]
fn runtime_transfer_uses_product_or_minimum_and_clears_working_ownership() {
    let objects = vec![
        RuntimeParameterObject {
            name: "a".to_owned(),
            factor: 3,
        },
        RuntimeParameterObject {
            name: "b".to_owned(),
            factor: 2,
        },
    ];
    let mut product_working = objects.clone();
    let mut product = RuntimeParameterState::default();
    transfer_runtime_parameter_objects(&mut product, &mut product_working, false);
    assert!((product.derived_aggregate - 6.0).abs() < f64::EPSILON);
    assert!(product_working.is_empty());
    assert_eq!(product.current, objects.first().cloned());

    let mut minimum_working = objects;
    let mut minimum = RuntimeParameterState::default();
    transfer_runtime_parameter_objects(&mut minimum, &mut minimum_working, true);
    assert!((minimum.derived_aggregate - 2.0).abs() < f64::EPSILON);
}

#[test]
fn the_evaluator_works_out_a_plain_expression() {
    let evaluator = Evaluator;
    assert_eq!(evaluator.evaluate("2*3+1", &[]), Ok(7.0));
    assert_eq!(evaluator.evaluate("4k7", &[]), Ok(4000.0));
    assert!(evaluator.evaluate("nonsense", &[]).is_err());
}

#[test]
fn a_parameter_may_be_written_in_terms_of_another() {
    let context = vec![
        ExpressionRecord {
            name: "Vcc".to_owned(),
            expression: "12".to_owned(),
            result: Some(12.0),
        },
        ExpressionRecord {
            name: "Vbias".to_owned(),
            expression: "Vcc/2".to_owned(),
            result: None,
        },
    ];
    let evaluator = Evaluator;

    assert_eq!(evaluator.evaluate("Vbias", &context), Ok(6.0));
    assert_eq!(evaluator.evaluate("Vbias + Vcc", &context), Ok(18.0));
}

#[test]
fn a_chain_of_parameters_is_followed_to_the_end() {
    let context = vec![
        ExpressionRecord {
            name: "a".to_owned(),
            expression: "2".to_owned(),
            result: None,
        },
        ExpressionRecord {
            name: "b".to_owned(),
            expression: "a*3".to_owned(),
            result: None,
        },
        ExpressionRecord {
            name: "c".to_owned(),
            expression: "b+1".to_owned(),
            result: None,
        },
    ];

    assert_eq!(Evaluator.evaluate("c", &context), Ok(7.0));
}

#[test]
fn engineering_mega_and_milli_keep_their_tina_meanings_in_parameter_expressions() {
    assert_eq!(Evaluator.evaluate("2 * 1M + 500m", &[]), Ok(2_000_000.5));
}

#[test]
fn a_parameter_written_in_terms_of_itself_is_refused_rather_than_followed() {
    let context = vec![
        ExpressionRecord {
            name: "a".to_owned(),
            expression: "b+1".to_owned(),
            result: None,
        },
        ExpressionRecord {
            name: "b".to_owned(),
            expression: "a+1".to_owned(),
            result: None,
        },
    ];

    assert_eq!(Evaluator.evaluate("2+3", &context), Ok(5.0));
    assert_eq!(
        Evaluator.evaluate("a", &context),
        Err("'a' is defined in terms of itself".to_owned())
    );
    assert_eq!(
        Evaluator.evaluate("b", &context),
        Err("'b' is defined in terms of itself".to_owned())
    );
}

#[test]
fn a_result_already_worked_out_is_used_rather_than_worked_out_again() {
    // The expression says one thing and the result another; the result
    // is what the editor last computed, and that is what counts.
    let context = vec![ExpressionRecord {
        name: "Vcc".to_owned(),
        expression: "this would not parse".to_owned(),
        result: Some(9.0),
    }];

    assert_eq!(Evaluator.evaluate("Vcc*2", &context), Ok(18.0));
}

#[test]
fn parent_formulas_cannot_capture_names_from_a_nested_block() -> Result<(), String> {
    let row = |name, value| super::GlobalParameterRow::new(name, value, true);
    let top = super::Bindings::new(&[row("gain", "ratio*2"), row("supply", "12")])
        .map_err(|why| why.to_string())?;
    let child = top.with_locals(&[row("ratio", "3")])?;
    let leaf = child.with_locals(&[row("tap", "supply/ratio")])?;
    assert!((leaf.evaluate("tap")? - 4.).abs() < 1e-10);
    assert!(leaf.evaluate("ratio + gain").is_err());
    assert!(child.evaluate("tap").is_err());
    assert!(top.evaluate("ratio").is_err());
    Ok(())
}
