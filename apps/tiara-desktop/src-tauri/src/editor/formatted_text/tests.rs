use super::*;
use crate::editor::Editor;
use tiara_circuit::schematic_document::Point;

#[test]
fn an_unmapped_saved_symbol_has_a_named_notice_without_partial_projection_or_mutation() {
    let mut editor = Editor::default();
    editor
        .sheet
        .write_equation_text(r"\s(😀)".into(), Point::new(0, 0))
        .unwrap();
    let before = editor.sheet.document().clone();
    let snapshot = editor.snapshot();
    assert!(snapshot.formatted_notes.is_empty());
    assert!(
        snapshot
            .notices
            .iter()
            .any(|notice| notice.contains("Text 1:")
                && (notice.contains("U+1F600") || notice.contains("Symbol")))
    );
    assert_eq!(editor.sheet.document(), &before);
}

#[test]
fn snapshot_projects_only_typed_notes_without_changing_document_selection_or_history() {
    let mut editor = Editor::default();
    editor.sheet.write_text(r"\f(n,d)".into(), Point::new(0, 0));
    let id = editor
        .sheet
        .write_equation_text(r"\f(n,\f(a,b))".into(), Point::new(2, 3))
        .unwrap();
    let before = editor.sheet.document().clone();
    let snapshot = editor.snapshot();
    assert_eq!(editor.sheet.document(), &before);
    assert_eq!(snapshot.formatted_notes.len(), 1);
    assert_eq!(snapshot.formatted_notes[0].id, id.number());
    let value = serde_json::to_value(snapshot).unwrap();
    assert_eq!(
        value["formattedNotes"][0]["content"]["lines"][0][0]["type"],
        "fraction"
    );
    assert_eq!(
        value["formattedNotes"][0]["content"]["lines"][0][0]["denominator"][0]["type"],
        "fraction"
    );
    assert_eq!(value["notes"][0]["text"], r"\f(n,d)");
    assert!(editor.sheet.can_undo());
    editor.sheet.undo();
    assert!(editor.snapshot().formatted_notes.is_empty());
    editor.sheet.redo();
    assert_eq!(editor.snapshot().formatted_notes.len(), 1);
}

#[test]
fn invalid_saved_formatted_source_has_a_named_notice_without_partial_projection() {
    let mut editor = Editor::default();
    editor
        .sheet
        .write_equation_text(r"\f(n,d)".into(), Point::new(1, 2))
        .unwrap();
    let mut value = serde_json::to_value(editor.sheet.document()).unwrap();
    value["notes"][0]["text"] = "\\f(n,d".into();
    let document = serde_json::from_value(value).unwrap();
    let projection = project(&document);
    assert!(projection.notes.is_empty());
    assert_eq!(projection.notices.len(), 1);
    assert!(projection.notices[0].contains("Text 1:"));
    assert!(projection.notices[0].contains("closing"));
}

#[test]
fn plain_snapshots_keep_their_existing_json_shape() {
    let editor = Editor::default();
    let snapshot = serde_json::to_value(editor.snapshot()).unwrap();
    assert!(snapshot.get("formattedNotes").is_none());
}

#[test]
fn print_preview_uses_the_same_typed_note_projection() {
    let mut editor = Editor::default();
    editor.sheet.place("R", Point::new(0, 0));
    let id = editor
        .sheet
        .write_equation_text(r"\f(n,d)".into(), Point::new(2, 3))
        .unwrap();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../.temp/equation-renderer-unwritten-preferences.json");
    let page = crate::EditorPreferences::read(&path).page();
    let preview = editor.open_print_preview(page).unwrap();
    assert_eq!(preview.document.formatted_notes.len(), 1);
    assert_eq!(preview.document.formatted_notes[0].id, id.number());
    let value = serde_json::to_value(preview).unwrap();
    assert_eq!(
        value["document"]["formattedNotes"][0]["content"]["lines"][0][0]["type"],
        "fraction"
    );
}

#[test]
fn exponent_preview_acceptance_and_print_share_typed_source_with_retry_and_undo() {
    use crate::TextInsertionAction;

    let mut editor = Editor::default();
    let part = editor.sheet.place("R", Point::new(1, 2));
    editor.sheet.mark_saved();
    let entry = editor
        .open_insert_text(&editor.interactive_owner(), Point::new(3, 4))
        .unwrap();
    let before = editor.sheet.document().clone();
    let invalid = editor
        .change_insert_text(
            &entry.session,
            TextInsertionAction::AcceptEquation {
                body: r"\e(x".into(),
            },
        )
        .unwrap_err();
    assert!(invalid.contains("Exponent"));
    assert_eq!(editor.sheet.document(), &before);
    assert!(!editor.sheet.is_modified());
    let source = r"\e(Ω,\f(\e(a,b),c))";
    let preview = editor
        .preview_text(&entry.session, source, TextFormat::Tina)
        .unwrap();
    let snapshot = editor
        .change_insert_text(
            &entry.session,
            TextInsertionAction::AcceptEquation {
                body: source.into(),
            },
        )
        .unwrap()
        .unwrap();
    assert_eq!(snapshot.formatted_notes[0].content, preview);
    assert_eq!(snapshot.notes[0].text, source);
    assert_eq!(snapshot.notes[0].at, Point::new(3, 4));
    assert_eq!(snapshot.notes[0].text_format, TextFormat::Tina);
    assert_eq!(snapshot.selected, [snapshot.notes[0].id.number()]);
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../.temp/exponent-unwritten-preferences.json");
    let page = crate::EditorPreferences::read(&path).page();
    let print = editor.open_print_preview(page).unwrap();
    assert_eq!(print.document.formatted_notes[0].content, preview);
    let value = serde_json::to_value(print).unwrap();
    assert_eq!(
        value["document"]["formattedNotes"][0]["content"]["lines"][0][0]["type"],
        "exponent"
    );
    assert_eq!(
        value["document"]["formattedNotes"][0]["content"]["lines"][0][0]["exponent"][0]["type"],
        "fraction"
    );
    editor.sheet.undo();
    assert!(editor.sheet.document().notes().is_empty());
    assert!(editor.sheet.document().is_selected(part));
    assert!(!editor.sheet.is_modified());
    editor.sheet.redo();
    assert_eq!(editor.snapshot().formatted_notes[0].content, preview);
}

#[test]
fn index_preview_acceptance_and_print_keep_one_typed_note_and_one_undo() {
    use crate::TextInsertionAction;

    let mut editor = Editor::default();
    let part = editor.sheet.place("R", Point::new(1, 2));
    editor.sheet.select(part, false);
    editor.sheet.mark_saved();
    let entry = editor
        .open_insert_text(&editor.interactive_owner(), Point::new(3, 4))
        .unwrap();
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    let error = editor
        .change_insert_text(
            &entry.session,
            TextInsertionAction::AcceptEquation {
                body: r"\i(a".into(),
            },
        )
        .unwrap_err();
    assert!(error.contains("Index"));
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
    let source = r"\i(\e(Ω,2),\f(a,\i(b,c)))";
    let plain = editor
        .preview_text(&entry.session, source, TextFormat::Plain)
        .unwrap();
    assert_eq!(
        serde_json::to_value(plain).unwrap()["lines"][0][0]["value"],
        source
    );
    let preview = editor
        .preview_text(&entry.session, source, TextFormat::Tina)
        .unwrap();
    let snapshot = editor
        .change_insert_text(
            &entry.session,
            TextInsertionAction::AcceptEquation {
                body: source.into(),
            },
        )
        .unwrap()
        .unwrap();
    assert_eq!(snapshot.formatted_notes[0].content, preview);
    assert_eq!(snapshot.notes.len(), 1);
    assert_eq!(snapshot.notes[0].text, source);
    assert_eq!(snapshot.notes[0].text_format, TextFormat::Tina);
    assert_eq!(snapshot.notes[0].at, Point::new(3, 4));
    assert_eq!(snapshot.selected, [snapshot.notes[0].id.number()]);
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../.temp/index-unwritten-preferences.json");
    let page = crate::EditorPreferences::read(&path).page();
    let print = editor.open_print_preview(page).unwrap();
    assert_eq!(print.document.formatted_notes[0].content, preview);
    let value = serde_json::to_value(print).unwrap();
    let index = &value["document"]["formattedNotes"][0]["content"]["lines"][0][0];
    assert_eq!(index["type"], "index");
    assert_eq!(index["base"][0]["type"], "exponent");
    assert_eq!(index["index"][0]["type"], "fraction");
    editor.sheet.undo();
    assert!(editor.sheet.document().notes().is_empty());
    assert!(editor.sheet.document().is_selected(part));
    assert!(!editor.sheet.is_modified());
    editor.sheet.redo();
    assert_eq!(editor.snapshot().formatted_notes[0].content, preview);
}

#[test]
fn overlay_preview_acceptance_and_print_preserve_raw_source_and_typed_history() {
    use crate::TextInsertionAction;

    let mut editor = Editor::default();
    let part = editor.sheet.place("R", Point::new(1, 2));
    editor.sheet.select(part, false);
    editor.sheet.mark_saved();
    let entry = editor
        .open_insert_text(&editor.interactive_owner(), Point::new(3, 4))
        .unwrap();
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    let error = editor
        .change_insert_text(
            &entry.session,
            TextInsertionAction::AcceptEquation {
                body: r"\o(U".into(),
            },
        )
        .unwrap_err();
    assert!(error.contains("Overlay"));
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
    let source = r"\o(\i(Ω,0),\f(^,~))";
    let plain = editor
        .preview_text(&entry.session, source, TextFormat::Plain)
        .unwrap();
    assert_eq!(
        serde_json::to_value(plain).unwrap()["lines"][0][0]["value"],
        source
    );
    let preview = editor
        .preview_text(&entry.session, source, TextFormat::Tina)
        .unwrap();
    let snapshot = editor
        .change_insert_text(
            &entry.session,
            TextInsertionAction::AcceptEquation {
                body: source.into(),
            },
        )
        .unwrap()
        .unwrap();
    assert_eq!(snapshot.formatted_notes[0].content, preview);
    assert_eq!(snapshot.notes.len(), 1);
    assert_eq!(snapshot.notes[0].text, source);
    assert_eq!(snapshot.notes[0].text_format, TextFormat::Tina);
    assert_eq!(snapshot.notes[0].at, Point::new(3, 4));
    assert_eq!(snapshot.selected, [snapshot.notes[0].id.number()]);
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../.temp/overlay-unwritten-preferences.json");
    let page = crate::EditorPreferences::read(&path).page();
    let print = editor.open_print_preview(page).unwrap();
    assert_eq!(print.document.formatted_notes[0].content, preview);
    let value = serde_json::to_value(print).unwrap();
    let overlay = &value["document"]["formattedNotes"][0]["content"]["lines"][0][0];
    assert_eq!(overlay["type"], "overlay");
    assert_eq!(overlay["base"][0]["type"], "index");
    assert_eq!(overlay["accent"][0]["type"], "fraction");
    editor.sheet.undo();
    assert!(editor.sheet.document().notes().is_empty());
    assert!(editor.sheet.document().is_selected(part));
    assert!(!editor.sheet.is_modified());
    editor.sheet.redo();
    assert_eq!(editor.snapshot().formatted_notes[0].content, preview);
}
