use super::*;
use tiara_text::equation_text::EquationNode;

#[test]
fn symbol_preview_acceptance_projection_and_print_keep_the_same_source_and_font_scope() {
    if crate::symbol_font::cached().is_err() {
        return;
    }
    let mut editor = Editor::default();
    editor.sheet.place("R", Point::new(0, 0));
    editor.sheet.mark_saved();
    let entry = editor
        .open_insert_text(&editor.interactive_owner(), Point::new(2, 3))
        .unwrap();
    let before = editor.sheet.document().clone();
    for source in [r"\s(b", r"\s(😀)"] {
        assert!(
            editor
                .preview_text(&entry.session, source, TextFormat::Tina)
                .is_err()
        );
        assert!(
            editor
                .change_insert_text(
                    &entry.session,
                    TextInsertionAction::AcceptEquation {
                        body: source.into()
                    }
                )
                .is_err()
        );
        assert_eq!(editor.sheet.document(), &before);
        assert!(!editor.sheet.is_modified());
        assert!(!editor.sheet.can_redo());
    }
    let source = r"gain \s(\e(b,2)) + \s(w) tail";
    let preview = editor
        .preview_text(&entry.session, source, TextFormat::Tina)
        .unwrap();
    assert_eq!(editor.sheet.document(), &before);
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
    assert_eq!(snapshot.notes[0].at, Point::new(2, 3));
    assert_eq!(snapshot.selected, [snapshot.notes[0].id.number()]);
    assert!(matches!(preview.lines[0][1], EquationNode::Symbol { .. }));
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../.temp/symbol-unwritten-preferences.json");
    let page = crate::EditorPreferences::read(&path).page();
    let print = editor.open_print_preview(page).unwrap();
    assert_eq!(print.document.formatted_notes[0].content, preview);
    editor.sheet.undo();
    assert_eq!(editor.sheet.document().notes(), before.notes());
    assert!(!editor.sheet.is_modified());
    editor.sheet.redo();
    assert_eq!(editor.snapshot().formatted_notes[0].content, preview);
    assert!(
        editor
            .preview_text(&entry.session, source, TextFormat::Tina)
            .is_err()
    );
}

#[test]
fn plain_symbol_markup_is_accepted_without_font_interpretation_and_cancel_keeps_the_sheet() {
    let mut editor = Editor::default();
    let entry = editor
        .open_insert_text(&editor.interactive_owner(), Point::new(0, 0))
        .unwrap();
    let source = r"\s(😀)";
    let preview = editor
        .preview_text(&entry.session, source, TextFormat::Plain)
        .unwrap();
    assert_eq!(preview.symbol_sources(), None);
    editor
        .change_insert_text(&entry.session, TextInsertionAction::Cancel)
        .unwrap();
    assert!(editor.sheet.document().notes().is_empty());
    let entry = editor
        .open_insert_text(&editor.interactive_owner(), Point::new(0, 0))
        .unwrap();
    let snapshot = editor
        .change_insert_text(
            &entry.session,
            TextInsertionAction::Accept {
                body: source.into(),
            },
        )
        .unwrap()
        .unwrap();
    assert_eq!(snapshot.notes[0].text, source);
    assert!(snapshot.formatted_notes.is_empty());
}
