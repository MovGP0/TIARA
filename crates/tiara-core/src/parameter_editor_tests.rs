use super::*;

#[test]
fn parameter_editor_errors_have_complete_display_text() {
    let cases = [
        (
            ParameterEditorError::InvalidNumber("x".to_owned()),
            "x is not a valid number.",
        ),
        (
            ParameterEditorError::NegativeNumber("-1".to_owned()),
            "-1 must not be negative.",
        ),
        (
            ParameterEditorError::InvalidInteger("1.5".to_owned()),
            "1.5 is not a valid integer.",
        ),
        (
            ParameterEditorError::NegativeInteger("-2".to_owned()),
            "-2 must not be negative.",
        ),
        (
            ParameterEditorError::InvalidHexToken("0x".to_owned()),
            "0x is not a valid hexadecimal token.",
        ),
        (
            ParameterEditorError::MissingValueRule { row: 3 },
            "Parameter row 3 has no value rule.",
        ),
        (
            ParameterEditorError::ReservedName("TEMP".to_owned()),
            "TEMP is a reserved name.",
        ),
        (
            ParameterEditorError::DuplicateName("gain".to_owned()),
            "gain is used more than once.",
        ),
        (
            ParameterEditorError::InvalidNameStart("1bad".to_owned()),
            "1bad must start with an ASCII letter.",
        ),
        (
            ParameterEditorError::InvalidNameCharacter("bad-name".to_owned()),
            "bad-name can contain only ASCII letters, digits, and underscores.",
        ),
        (
            ParameterEditorError::NegativeExtraAttributeSlot(-1),
            "Extra-attribute slot -1 is negative.",
        ),
    ];

    for (error, expected) in cases {
        assert_eq!(error.to_string(), expected);
    }
}

#[test]
fn macro_value_rules_cover_engineering_nonnegative_integer_and_token_values() {
    assert!(validate_macro_value("1.5MEG", MacroValueRule::EngineeringNumber).is_ok());
    assert_eq!(
        validate_macro_value("-1m", MacroValueRule::NonNegativeNumber),
        Err(ParameterEditorError::NegativeNumber("-1m".to_owned()))
    );
    assert_eq!(
        validate_macro_value("2.5", MacroValueRule::NonNegativeInteger),
        Err(ParameterEditorError::InvalidInteger("2.5".to_owned()))
    );
    assert!(validate_macro_value("01aF", MacroValueRule::HexToken).is_ok());
    assert_eq!(
        validate_macro_value("0x10", MacroValueRule::HexToken),
        Err(ParameterEditorError::InvalidHexToken("0x10".to_owned()))
    );
}

#[test]
fn schematic_names_reject_known_reserved_duplicates_and_bad_characters() {
    let reserved = vec![ParameterRow {
        name: "TEMP".to_owned(),
        value: "1".to_owned(),
    }];
    assert_eq!(
        serialize_schematic_rows(&reserved),
        Err(ParameterEditorError::ReservedName("TEMP".to_owned()))
    );

    let duplicate = vec![
        ParameterRow {
            name: "gain".to_owned(),
            value: "1".to_owned(),
        },
        ParameterRow {
            name: "gain".to_owned(),
            value: "2".to_owned(),
        },
    ];
    assert_eq!(
        serialize_schematic_rows(&duplicate),
        Err(ParameterEditorError::DuplicateName("gain".to_owned()))
    );

    let malformed = vec![ParameterRow {
        name: "1bad".to_owned(),
        value: "1".to_owned(),
    }];
    assert!(matches!(
        serialize_schematic_rows(&malformed),
        Err(ParameterEditorError::InvalidNameStart(_))
    ));
}

#[test]
fn schematic_serialization_omits_incomplete_rows_and_quotes_composite_values() {
    let rows = vec![
        ParameterRow {
            name: "gain".to_owned(),
            value: " 2 ".to_owned(),
        },
        ParameterRow {
            name: "model".to_owned(),
            value: "a,\"b\"".to_owned(),
        },
        ParameterRow {
            name: String::new(),
            value: "3".to_owned(),
        },
    ];

    assert_eq!(
        serialize_schematic_rows(&rows),
        Ok("gain=2,\"model=a,\"\"b\"\"\"".to_owned())
    );
}

#[test]
fn spice_serialization_applies_each_typed_rule_before_omitting_empty_names() {
    let rows = vec![
        ParameterRow {
            name: "gain".to_owned(),
            value: "1k".to_owned(),
        },
        ParameterRow {
            name: String::new(),
            value: "-1".to_owned(),
        },
    ];
    let config = SpiceSerializationConfig {
        pair_separator: ';',
        validation: SpiceValueValidation::Typed(vec![
            MacroValueRule::EngineeringNumber,
            MacroValueRule::NonNegativeInteger,
        ]),
        quoted_value_prefixes: Vec::new(),
    };

    assert_eq!(
        serialize_spice_rows(&rows, &config),
        Err(ParameterEditorError::NegativeInteger("-1".to_owned()))
    );
}

#[test]
fn custom_spice_serialization_can_quote_caller_identified_composite_values() {
    let rows = vec![ParameterRow {
        name: "table".to_owned(),
        value: "PWL(0,1)\"x".to_owned(),
    }];
    let config = SpiceSerializationConfig {
        pair_separator: ';',
        validation: SpiceValueValidation::None,
        quoted_value_prefixes: vec!["PWL(".to_owned()],
    };

    assert_eq!(
        serialize_spice_rows(&rows, &config),
        Ok("\"table=PWL(0,1)\"\"x\"".to_owned())
    );
    assert_eq!(
        serialize_spice_memo(&[String::new(), "a=1".to_owned(), "b=2".to_owned()], ';'),
        "a=1;b=2"
    );
}

#[test]
fn extra_attribute_initialization_defaults_bad_slots_and_uses_later_duplicates()
-> Result<(), ParameterEditorError> {
    let values = initialize_extra_attribute_values(&[
        "bad|first".to_owned(),
        "0|second".to_owned(),
        "4|fifth".to_owned(),
        "6|higher".to_owned(),
    ])?;

    assert_eq!(values[0], "second");
    assert_eq!(values[4], "fifth");
    assert_eq!(values[6], "higher");
    Ok(())
}

#[test]
fn extra_attribute_commit_replaces_only_supported_nonempty_slots() {
    let mut target = vec!["9|old".to_owned()];
    replace_extra_attribute_values(
        &mut target,
        &[
            " first ".to_owned(),
            String::new(),
            "internal\tvalue".to_owned(),
            "\n fourth \r".to_owned(),
            "fifth".to_owned(),
            "unsupported".to_owned(),
        ],
    );

    assert_eq!(
        target,
        ["0|first", "2|internal\tvalue", "3|fourth", "4|fifth"]
    );
}
