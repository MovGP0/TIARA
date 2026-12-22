use tiara_circuit::schematic_document::Point;
use tiara_text::equation_text::{EquationNode, TextFormat};

use super::{Editor, TextInsertionAction, Workspace};

fn accept(body: &str) -> TextInsertionAction {
    TextInsertionAction::AcceptEquation { body: body.into() }
}

#[test]
fn preview_preserves_source_format_session_document_and_history() {
    let mut editor = Editor::default();
    editor.sheet.place("R", Point::new(1, 2));
    editor.sheet.mark_saved();
    let info = editor
        .open_insert_text(&editor.interactive_owner(), Point::new(8, 9))
        .unwrap();
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    let plain = editor
        .preview_text(&info.session, r"\f(Ω,2)", TextFormat::Plain)
        .unwrap();
    assert!(matches!(&plain.lines[0][0], EquationNode::Text { value } if value == r"\f(Ω,2)"));
    let formatted = editor
        .preview_text(&info.session, r"\f(Ω,2)", TextFormat::Tina)
        .unwrap();
    assert!(matches!(
        &formatted.lines[0][0],
        EquationNode::Fraction { .. }
    ));
    assert!(
        editor
            .preview_text(&info.session, r"\f(a", TextFormat::Tina)
            .is_err()
    );
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
    assert!(!editor.sheet.is_modified());
    assert!(!editor.sheet.can_redo());
    editor
        .change_insert_text(&info.session, TextInsertionAction::Cancel)
        .unwrap();
    assert!(
        editor
            .preview_text(&info.session, "", TextFormat::Plain)
            .is_err()
    );

    let next = editor
        .open_insert_text(&editor.interactive_owner(), Point::new(2, 3))
        .unwrap();
    assert!(
        editor
            .preview_text(&info.session, "", TextFormat::Tina)
            .is_err()
    );
    editor.native_file = true;
    assert!(
        editor
            .preview_text(&next.session, "\0", TextFormat::Tina)
            .unwrap_err()
            .contains("Native TSC")
    );
    editor.native_file = false;
    editor.sheet.place("C", Point::new(3, 4));
    assert!(
        editor
            .preview_text(&next.session, "\0", TextFormat::Tina)
            .unwrap_err()
            .contains("scope changed")
    );
    assert!(
        editor
            .change_insert_text(&next.session, accept(r"\f(a,b)"))
            .is_err()
    );

    let mut workspace = Workspace::default();
    let active = workspace.active_mut();
    let info = active
        .open_insert_text(&active.interactive_owner(), Point::new(1, 2))
        .unwrap();
    workspace.new_document(false);
    assert!(
        workspace
            .active_mut()
            .preview_text(&info.session, "", TextFormat::Tina)
            .is_err()
    );
    assert!(
        workspace
            .change_insert_text(&info.session, accept(r"\f(a,b)"))
            .is_err()
    );
}

#[test]
fn accepted_fraction_is_one_selected_typed_note_and_one_document_undo() {
    let mut editor = Editor::default();
    let part = editor.sheet.place("R", Point::new(1, 2));
    editor.sheet.select(part, false);
    editor.sheet.mark_saved();
    let info = editor
        .open_insert_text(&editor.interactive_owner(), Point::new(8, 9))
        .unwrap();
    let body = "V = \\f(Ω,2)\nnext";
    let preview = editor
        .preview_text(&info.session, body, TextFormat::Tina)
        .unwrap();
    let snapshot = editor
        .change_insert_text(&info.session, accept(body))
        .unwrap()
        .unwrap();
    assert_eq!(snapshot.notes.len(), 1);
    let note = &snapshot.notes[0];
    assert_eq!(note.text, body);
    assert_eq!(note.text_format, TextFormat::Tina);
    assert_eq!(note.at, Point::new(8, 9));
    assert_eq!(snapshot.selected, [note.id.number()]);
    assert_eq!(snapshot.formatted_notes.len(), 1);
    assert_eq!(snapshot.formatted_notes[0].content, preview);
    assert!(
        editor
            .preview_text(&info.session, body, TextFormat::Tina)
            .is_err()
    );
    assert!(
        editor
            .change_insert_text(&info.session, accept(body))
            .is_err()
    );
    editor.sheet.undo();
    assert!(editor.sheet.document().notes().is_empty());
    assert!(editor.sheet.document().is_selected(part));
    assert!(!editor.sheet.is_modified());
    assert!(editor.snapshot().formatted_notes.is_empty());
    editor.sheet.redo();
    assert_eq!(
        editor.sheet.document().notes()[0].text_format,
        TextFormat::Tina
    );
    assert_eq!(editor.snapshot().formatted_notes[0].content, preview);
}

#[test]
fn invalid_fraction_acceptance_keeps_session_source_and_redo_for_retry() {
    let mut editor = Editor::default();
    editor.sheet.place("R", Point::new(1, 2));
    editor.sheet.undo();
    let info = editor
        .open_insert_text(&editor.interactive_owner(), Point::new(3, 4))
        .unwrap();
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    for body in [r"\f(a", r"\q(a,b)", "\0", &"Ω".repeat(32_769)] {
        assert!(
            editor
                .change_insert_text(&info.session, accept(body))
                .is_err()
        );
        assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
        assert!(editor.sheet.can_redo());
        assert!(!editor.sheet.can_undo());
    }
    editor
        .change_insert_text(&info.session, accept(r"\f(a,b)"))
        .unwrap();
    assert!(!editor.sheet.can_redo());
    assert_eq!(editor.sheet.document().notes()[0].text, r"\f(a,b)");
}
