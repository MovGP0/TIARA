use super::*;

fn field(name: &str, value: &str) -> Field {
    Field {
        name: name.into(),
        value: value.into(),
    }
}

#[test]
fn round_trip_keeps_layout_comments_private_and_unrecognized_clauses() -> Result<(), String> {
    let source = r#" (symbol "µF" (extends "Parent")
        (property private "Vendor" # why
          "ACME" (at 1.27 2.54 90) (hide yes) (future_field 3))
        (property "private" "public" (effects (font (size 1 1))))
        (property Value "\nA\\B")
        (future_clause (property "nested" "untouched"))
        (symbol "µF_1_1" (property "secondary" "untouched"))
    ) "#;
    assert_eq!(Symbols::definition_name(source)?, "µF");
    let mut fields = Symbols::definition_fields(source)?;
    assert_eq!(
        fields,
        [
            field("Vendor", "ACME"),
            field("private", "public"),
            field("Value", "\nA\\B"),
        ]
    );
    assert_eq!(Symbols::edit_definition(source, &fields)?, source);
    fields[0].value = "München".into();
    fields[1].value = "changed".into();
    assert_eq!(
        Symbols::edit_definition(source, &fields)?,
        source
            .replace("ACME", "München")
            .replace("public", "changed")
    );
    Ok(())
}

#[test]
fn deletion_and_addition_affect_direct_properties_only() -> Result<(), String> {
    let source = r#"(symbol Q (extends B) (property A bare) (property B "retire" (at 0 0 0)) (future (property B "nested")))"#;
    let fields = [field("A", "other"), field("C", "added")];
    let edited = Symbols::edit_definition(source, &fields)?;
    assert_eq!(Symbols::definition_fields(&edited)?, fields);
    assert!(!edited.contains("retire"));
    assert!(edited.contains(r#"(future (property B "nested"))"#));
    let removed = Symbols::edit_definition(&edited, &[])?;
    assert!(Symbols::definition_fields(&removed)?.is_empty());
    assert!(removed.contains("(extends B)"));
    let added = Symbols::edit_definition(&removed, &fields)?;
    assert!(added.starts_with("(symbol Q (extends B) (property"));
    assert_eq!(Symbols::definition_fields(&added)?, fields);
    Ok(())
}

#[test]
fn malicious_looking_strings_remain_literal_values() -> Result<(), String> {
    let fields = [
        field("Value", "\")(symbol \"injected\") ; #\n\\\r\tµ"),
        field("key\")(extends Fake)", "x"),
    ];
    let edited = Symbols::edit_definition("(symbol Q(property Value old))", &fields)?;
    let (raw, _) = parse_record(&edited, "symbol").map_err(|e| e.to_string())?;
    assert_eq!(raw.items().len(), 4);
    assert_eq!(Symbols::definition_name(&edited)?, "Q");
    assert_eq!(Symbols::definition_fields(&edited)?, fields);
    Ok(())
}

#[test]
fn rejects_duplicate_keys_malformed_records_and_trailing_expressions() {
    for source in [
        "(symbol)",
        "(symbol \"\")",
        "(symbol x (property y))",
        "(symbol x (property A 1) (property private A 2))",
        "(symbol x) (symbol y)",
        "(symbol x); trailing",
        "(symbol x)garbage",
        "(symbol x (property A \"unterminated))",
        "(other x)",
    ] {
        assert!(Symbols::definition_fields(source).is_err(), "{source}");
        assert!(Symbols::edit_definition(source, &[]).is_err(), "{source}");
    }
    assert!(Symbols::definition_name("(symbol x) (symbol y)").is_err());
    for fields in [
        vec![field("A", "1"), field("A", "2")],
        vec![field(" ", "1")],
        vec![field("nil", "\0")],
        vec![field("A", "1"); MAX_FIELDS + 1],
    ] {
        assert!(Symbols::edit_definition("(symbol x)", &fields).is_err());
    }
}
