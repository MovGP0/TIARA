use super::*;

fn scoped_editor() -> Result<Editor, String> {
    let mut editor = Editor::default();
    let id = editor
        .sheet
        .place_pinned("R", Point::new(10, 10), definition("R").0);
    editor
        .sheet
        .place_pinned("C", Point::new(30, 10), definition("C").0);
    editor.sheet.mark_saved();
    editor.sheet.select(id, false);
    editor.enter_macro_scope()?;
    Ok(editor)
}

#[test]
fn identical_scoped_documents_cannot_export_each_others_pending_request() -> Result<(), String> {
    let path = test_file("different-owner-export.tsm").map_err(|error| error.to_string())?;
    std::fs::write(&path, "Keep this file").map_err(|error| error.to_string())?;
    let first = scoped_editor()?;
    let second = scoped_editor()?;
    assert!(
        first
            .sheet
            .document()
            .same_contents(second.sheet.document())
    );
    let prepared = first.prepare_macro_export()?;
    let refused = second.export_macro(&prepared, Some(&path)).is_err();
    let contents = std::fs::read_to_string(&path).map_err(|error| error.to_string())?;
    std::fs::remove_file(path).map_err(|error| error.to_string())?;
    assert!(refused);
    assert_eq!(contents, "Keep this file");
    Ok(())
}

#[test]
fn export_writes_only_the_active_scope_and_does_not_save_or_rename_the_project()
-> Result<(), String> {
    let path = test_file("export-scope.tsm").map_err(|error| error.to_string())?;
    let mut editor = scoped_editor()?;
    let id = editor.sheet.document().parts()[0].id.number();
    editor.edit(Edit::Value {
        id,
        value: "4k".into(),
    })?;
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    let prepared = editor.prepare_macro_export()?;
    assert_eq!(
        editor.export_macro(&prepared, Some(&path))?,
        Some(path.clone())
    );
    let loaded = macro_file::read(&path).map_err(|error| error.to_string())?;
    assert_eq!(loaded.circuit.parts().len(), 1);
    assert_eq!(loaded.circuit.parts()[0].value, "4k");
    assert_eq!(loaded.circuit.parts()[0].pins, definition("R").0);
    assert_eq!(editor.sheet.project_document().parts().len(), 2);
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
    assert!(editor.path.is_none());
    std::fs::remove_file(path).map_err(|error| error.to_string())?;
    Ok(())
}

#[test]
fn cancelled_failed_or_stale_exports_keep_the_document_and_output_unchanged() -> Result<(), String>
{
    let path = test_file("refused-export.tsm").map_err(|error| error.to_string())?;
    std::fs::write(&path, "Keep this file").map_err(|error| error.to_string())?;
    let mut editor = scoped_editor()?;
    let prepared = editor.prepare_macro_export()?;
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    assert_eq!(editor.export_macro(&prepared, None)?, None);
    assert!(
        editor
            .export_macro(&prepared, Some(Path::new("wrong.tsc")))
            .is_err()
    );
    let blocker = path.join("cannot-be-created.tsm");
    assert!(editor.export_macro(&prepared, Some(&blocker)).is_err());
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
    editor.edit(Edit::Place {
        kind: "L".into(),
        at: Point::new(20, 10),
    })?;
    let changed = serde_json::to_value(editor.snapshot()).unwrap();
    assert!(
        editor
            .export_macro(&prepared, Some(&path))
            .unwrap_err()
            .contains("changed")
    );
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), changed);
    assert_eq!(
        std::fs::read_to_string(&path).map_err(|error| error.to_string())?,
        "Keep this file"
    );
    std::fs::remove_file(path).map_err(|error| error.to_string())?;
    Ok(())
}

#[test]
fn export_requires_a_scope_and_cannot_replace_the_open_project() -> Result<(), String> {
    let path = test_file("macro-export-source.tsm").map_err(|error| error.to_string())?;
    let mut editor = Editor::default();
    editor.example();
    assert!(
        editor
            .prepare_macro_export()
            .unwrap_err()
            .contains("Enter a macro")
    );
    editor.save(&path)?;
    let source = std::fs::read(&path).map_err(|error| error.to_string())?;
    let id = editor.sheet.document().parts()[0].id;
    editor.sheet.select(id, false);
    editor.enter_macro_scope()?;
    let prepared = editor.prepare_macro_export()?;
    assert!(
        editor
            .export_macro(&prepared, Some(&path))
            .unwrap_err()
            .contains("different file")
    );
    let alias = path
        .parent()
        .ok_or("Parent folder")?
        .join(".")
        .join(path.file_name().ok_or("File name")?);
    assert!(editor.export_macro(&prepared, Some(&alias)).is_err());
    assert_eq!(
        std::fs::read(&path).map_err(|error| error.to_string())?,
        source
    );
    std::fs::remove_file(path).map_err(|error| error.to_string())?;
    Ok(())
}

#[test]
fn native_scope_export_retains_class_pin_and_symbol_identity_and_solver_refusal()
-> Result<(), String> {
    let source = Path::new(env!("TIARA_EXAMPLES")).join("1st Steps/RLC_1.TSC");
    let path = test_file("native-scope-export.tsm").map_err(|error| error.to_string())?;
    let mut editor = Editor::default();
    let opened = editor.open(&source)?;
    let part = opened
        .parts
        .iter()
        .find(|part| part.kind == "R")
        .ok_or("Native resistor")?
        .clone();
    let class = editor
        .sheet
        .document()
        .native_component_class(part.id)
        .ok_or("Native class")?;
    editor.sheet.select(part.id, false);
    editor.enter_macro_scope()?;
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    let symbols = editor.snapshot().symbols;
    let prepared = editor.prepare_macro_export()?;
    editor.export_macro(&prepared, Some(&path))?;
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
    let mut reopened = Editor::default();
    let snapshot = reopened.open(&path)?;
    assert_eq!(snapshot.symbols, symbols);
    assert_eq!(part.native_tolerance_percent(), Some(10.0));
    assert_eq!(
        serde_json::to_value(&snapshot.parts[0]).unwrap()["tolerancePercent"],
        10.0
    );
    if std::env::var_os("TIARA_TINA_HOME").is_some() {
        assert!(
            snapshot
                .symbols
                .iter()
                .any(|symbol| symbol.available && !symbol.primitives.is_empty())
        );
    }
    assert_eq!(snapshot.parts.as_slice(), std::slice::from_ref(&part));
    assert_eq!(
        reopened.sheet.document().native_component_class(part.id),
        Some(class)
    );
    assert!(
        snapshot
            .symbols
            .iter()
            .any(|symbol| symbol.id == part.id.number() && symbol.class == Some(class))
    );
    assert!(
        reopened
            .prepare_analysis(AnalysisRequest::OperatingPoint)
            .unwrap_err()
            .contains("native component")
    );
    assert!(
        reopened
            .operating_point()
            .unwrap_err()
            .contains("native component")
    );
    std::fs::remove_file(path).map_err(|error| error.to_string())?;
    Ok(())
}
