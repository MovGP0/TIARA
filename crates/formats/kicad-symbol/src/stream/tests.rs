use super::*;
use tiara_format_ports::Import;

fn visit(source: impl AsRef<[u8]>, emit: &mut Emit<'_>) -> Result<()> {
    Symbols::visit_folder_definitions(&[source.as_ref().to_vec()], emit).map_err(invalid)
}

#[test]
fn unpacked_libraries_keep_verbatim_children_and_original_versions()
-> std::result::Result<(), String> {
    let child = "(symbol \"Variant\" # exact text\r\n (extends Base) (property A \"µs\"))";
    let base = "(symbol Base (property B parent))";
    let files = [
        format!("(kicad_symbol_lib {child} (version 20260101))").into_bytes(),
        format!("(kicad_symbol_lib (version 20241209) {base})").into_bytes(),
    ];
    let mut seen = Vec::new();
    Symbols::visit_folder_definitions(&files, &mut |part, text, version| {
        assert_eq!(part.name, Symbols::definition_name(text)?);
        assert_eq!(part.field("B"), "parent");
        seen.push((text.to_owned(), version));
        Ok(())
    })?;
    assert_eq!(seen, [(child.into(), 2026_0101), (base.into(), 2024_1209)]);
    let duplicate = [files[1].clone(), files[1].clone()];
    assert!(Symbols::visit_folder_definitions(&duplicate, &mut |_, _, _| Ok(())).is_err());
    Ok(())
}

#[test]
fn derived_records_preserve_order_pin_stacks_overrides_and_simulation() -> Result<()> {
    let source = br#"(kicad_symbol_lib
        (version 20260101)
        (symbol "Variant" (extends "Middle") (property "Value" "Edited"))
        (symbol "Base" (property "Value" "Original") (property "Sim.Device" "D")
            (symbol "Base_1_1" (pin input line (at 0 1.27 90) (length 2.54)
                (name "In") (number "[1,2]"))))
        (symbol "Middle" (extends "Base") (property "MPN" "part"))
        (symbol "Other" (extends "Base")))"#;
    let mut actual = Vec::new();
    visit(source, &mut |c, raw, version| {
        assert_eq!(version, 2026_0101);
        if c.name == "Variant" {
            assert_eq!(
                raw,
                r#"(symbol "Variant" (extends "Middle") (property "Value" "Edited"))"#
            );
        }
        actual.push(c);
        Ok(())
    })?;
    assert_eq!(actual, Symbols.import(source)?);
    assert_eq!(actual[0].name, "Variant");
    assert_eq!(actual[0].field("Value"), "Edited");
    assert_eq!(actual[0].field("MPN"), "part");
    assert_eq!(actual[0].pins.len(), 2);
    Ok(())
}

#[test]
fn rejects_malformed_documents_and_unresolved_references() {
    for source in [
        "(other (version 1))",
        "(kicad_symbol_lib(symbol x))",
        "(kicad_symbol_lib(version bad))",
        "(kicad_symbol_lib(version 1)(symbol \"\"))",
        "(kicad_symbol_lib(version 1)(symbol a)(symbol a))",
        "(kicad_symbol_lib(version 1)(symbol a(extends b)))",
        "(kicad_symbol_lib(version 1)(symbol a(extends b))(symbol b(extends a)))",
        "(kicad_symbol_lib(version 1)(symbol a(property key)))",
        "(kicad_symbol_lib(version 1)(symbol a)) trailing",
    ] {
        assert!(visit(source, &mut |_, _, _| Ok(())).is_err(), "{source}");
    }
}

#[test]
fn excessive_inheritance_is_rejected_before_delivering_the_first_variant() -> Result<()> {
    use std::fmt::Write;
    let mut source = String::from("(kicad_symbol_lib(version 1)");
    for i in 0..64 {
        write!(&mut source, "(symbol S{i}(extends S{}))", i + 1).map_err(Error::other)?;
    }
    source.push_str("(symbol S64))");
    let mut calls = 0;
    let result = visit(source, &mut |_, _, _| {
        calls += 1;
        Ok(())
    });
    assert!(result.is_err_and(|e| e.to_string().contains("deep inheritance")));
    assert_eq!(calls, 0);
    Ok(())
}

#[test]
fn paths_must_refer_to_regular_files() {
    let result = Symbols::visit_file(Path::new("."), &mut |_| Ok(()));
    assert!(result.is_err_and(|e| e.contains("regular symbol library file")));
}

#[test]
fn consumer_errors_abort_before_more_records_are_emitted() {
    let mut calls = 0;
    let result = visit(
        "(kicad_symbol_lib(version 1)(symbol a)(symbol b))",
        &mut |_, _, _| {
            calls += 1;
            Err("transaction cancelled".into())
        },
    );
    assert!(result.is_err_and(|e| e.to_string() == "transaction cancelled"));
    assert_eq!(calls, 1);
}

#[test]
fn imports_across_multiple_windows_without_materializing_the_output() -> Result<()> {
    use std::fmt::Write;
    let mut source = String::from("(kicad_symbol_lib(version 1)");
    for i in 0..5000 {
        write!(
            &mut source,
            "(symbol S{i}(extends Base)(property Index {i}))"
        )
        .map_err(Error::other)?;
    }
    source.push_str("(symbol Base(property Tag ok)))");
    let mut emitted = 0;
    visit(source, &mut |component, _, _| {
        assert_eq!(component.field("Tag"), "ok");
        if emitted < 5000 {
            assert_eq!(component.field("Index"), emitted.to_string());
        }
        emitted += 1;
        Ok(())
    })?;
    assert_eq!(emitted, 5001);
    Ok(())
}
