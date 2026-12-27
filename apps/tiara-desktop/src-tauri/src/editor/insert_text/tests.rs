use tiara_circuit::schematic_document::{Document, NoteKind, NotePurpose, Point, Sheet};
use tiara_circuit::schematic_file;
use tiara_text::equation_text::TextFormat;

use super::{Editor, TextInsertionAction, Workspace};

fn accept(body: &str) -> TextInsertionAction {
    TextInsertionAction::Accept { body: body.into() }
}

#[test]
fn entry_and_cancel_leave_document_selection_history_and_saved_state_unchanged() {
    let mut editor = Editor::default();
    editor.sheet.place("R", Point::new(1, 2));
    editor.sheet.mark_saved();
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    let info = editor
        .open_insert_text(&editor.interactive_owner(), Point::new(8, 9))
        .unwrap();
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
    assert!(
        editor
            .change_insert_text(&info.session, TextInsertionAction::Cancel)
            .unwrap()
            .is_none()
    );
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
    assert!(
        editor
            .change_insert_text(&info.session, accept("late"))
            .is_err()
    );
}

#[test]
fn accepted_unicode_multiline_text_is_one_selected_saved_and_undoable_plain_object() {
    let mut editor = Editor::default();
    let part = editor.sheet.place("R", Point::new(1, 2));
    editor.sheet.select(part, false);
    editor.sheet.mark_saved();
    let body = "Voltage = 5 V\nΩ ≤ 10\n@ Configuration begin\nKeep literal\n.@ Configuration end";
    let info = editor
        .open_insert_text(&editor.interactive_owner(), Point::new(8, 9))
        .unwrap();
    let snapshot = editor
        .change_insert_text(&info.session, accept(body))
        .unwrap()
        .unwrap();
    assert_eq!(snapshot.notes.len(), 1);
    let note = &snapshot.notes[0];
    assert_eq!(note.kind, NoteKind::Text);
    assert_eq!(note.purpose, NotePurpose::Plain);
    assert_eq!(note.at, Point::new(8, 9));
    assert_eq!(note.text, body);
    assert_eq!(snapshot.selected, [note.id.number()]);
    let saved: Document =
        serde_json::from_str(&serde_json::to_string(editor.sheet.document()).unwrap()).unwrap();
    assert_eq!(saved.notes(), editor.sheet.document().notes());
    assert!(
        editor
            .change_insert_text(&info.session, accept("duplicate"))
            .is_err()
    );
    editor.sheet.undo();
    assert!(editor.sheet.document().notes().is_empty());
    assert_eq!(editor.sheet.document().parts().len(), 1);
    assert!(editor.sheet.document().is_selected(part));
    assert!(!editor.sheet.is_modified());
    editor.sheet.redo();
    assert_eq!(editor.sheet.document().notes()[0].text, body);
}

#[test]
fn stale_sessions_and_invalid_text_cannot_change_the_sheet() {
    let mut editor = Editor::default();
    let first = editor
        .open_insert_text(&editor.interactive_owner(), Point::new(1, 1))
        .unwrap();
    let next = editor
        .open_insert_text(&editor.interactive_owner(), Point::new(2, 2))
        .unwrap();
    assert!(
        editor
            .change_insert_text(&first.session, TextInsertionAction::Cancel)
            .is_err()
    );
    for body in ["bad\0text".to_owned(), "Ω".repeat(32_769)] {
        assert!(
            editor
                .change_insert_text(&next.session, accept(&body))
                .is_err()
        );
        assert!(!editor.sheet.can_undo());
    }
    editor.sheet.place("C", Point::new(3, 3));
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    assert!(
        editor
            .change_insert_text(&next.session, accept("stale"))
            .unwrap_err()
            .contains("scope changed")
    );
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
    editor
        .change_insert_text(&next.session, TextInsertionAction::Cancel)
        .unwrap();
}

#[test]
fn changed_tabs_and_owners_are_refused_without_mutation() {
    let mut workspace = Workspace::default();
    let owner = workspace.active_mut().interactive_owner();
    let info = workspace
        .active_mut()
        .open_insert_text(&owner, Point::new(3, 4))
        .unwrap();
    workspace.new_document(false);
    let before = serde_json::to_value(workspace.snapshot()).unwrap();
    assert!(
        workspace
            .change_insert_text(&info.session, accept("wrong tab"))
            .is_err()
    );
    assert!(
        workspace
            .active_mut()
            .open_insert_text(&owner, Point::new(3, 4))
            .is_err()
    );
    assert_eq!(serde_json::to_value(workspace.snapshot()).unwrap(), before);
}

#[test]
fn native_insert_and_edit_round_trip_through_the_editor_and_keep_undo_atomic() -> Result<(), String>
{
    let path = super::super::editor_tests::test_file("native-text-entry.tsc")
        .map_err(|error| error.to_string())?;
    schematic_file::write(&path, &mut Sheet::default()).map_err(|error| error.to_string())?;
    let mut editor = Editor::default();
    editor.open(&path)?;
    let owner = editor.interactive_owner();
    let outside = editor.open_insert_text(&owner, Point::new(4096, 0))?;
    assert!(
        editor
            .change_insert_text(&outside.session, accept("outside"))
            .is_err()
    );
    assert!(!editor.sheet.can_undo());
    assert!(editor.sheet.document().is_empty());

    let at = Point::new(-3, 5);
    let insert = editor.open_insert_text(&owner, at)?;
    assert!(insert.existing.is_none());
    let initial = "Ω = \\f(1,2)\nSource\n";
    let created = editor
        .change_insert_text(&insert.session, accept(initial))?
        .ok_or("Missing created note")?;
    let id = created.notes[0].id.number();
    assert_eq!(created.selected, [id]);
    assert_eq!(created.notes[0].text, initial);
    assert_eq!(created.notes[0].text_format, TextFormat::Plain);

    let edit = editor.open_edit_text(&owner, id)?;
    let entry = edit.existing.ok_or("Missing text to edit")?;
    assert_eq!(
        (entry.body.as_str(), entry.text_format),
        (initial, TextFormat::Plain)
    );
    let edited = editor
        .change_insert_text(
            &edit.session,
            TextInsertionAction::AcceptEquation {
                body: "Ω = \\f(3,2)".into(),
            },
        )?
        .ok_or("Missing edited note")?;
    assert_eq!(edited.notes.len(), 1);
    assert_eq!(edited.notes[0].id.number(), id);
    assert_eq!(edited.notes[0].at, at);
    assert_eq!(edited.notes[0].text_format, TextFormat::Tina);
    editor.sheet.undo();
    assert_eq!(editor.sheet.document().notes(), created.notes);
    editor.sheet.redo();
    editor.save(&path)?;
    let reopened = editor.open(&path)?;
    assert_eq!(reopened.notes, edited.notes);
    std::fs::remove_file(path).map_err(|error| error.to_string())?;
    Ok(())
}

#[test]
fn changing_scope_or_replacing_the_document_invalidates_text_entry() {
    let mut editor = Editor::default();
    let part = editor.sheet.place("R", Point::new(1, 2));
    editor.sheet.select(part, false);
    let info = editor
        .open_insert_text(&editor.interactive_owner(), Point::new(8, 9))
        .unwrap();
    editor.enter_macro_scope().unwrap();
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    assert!(
        editor
            .change_insert_text(&info.session, accept("outside scope"))
            .is_err()
    );
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
    editor.leave_macro_scope().unwrap();
    editor.new_document();
    assert!(
        editor
            .change_insert_text(&info.session, accept("replaced"))
            .is_err()
    );
    assert!(!editor.sheet.can_undo());
    assert!(editor.sheet.document().is_empty());
}

fn styled(body: &str, appearance: &serde_json::Value) -> TextInsertionAction {
    serde_json::from_value(serde_json::json!({
        "type":"acceptStyled", "format":"Plain", "body":body, "appearance":appearance
    }))
    .unwrap()
}

#[test]
fn remove_border_and_background_without_replacing_the_native_text() -> Result<(), String> {
    let path = super::super::editor_tests::test_file("native-text-frame.tsc")
        .map_err(|error| error.to_string())?;
    schematic_file::write(&path, &mut Sheet::default()).map_err(|error| error.to_string())?;
    let mut editor = Editor::default();
    editor.open(&path)?;
    let owner = editor.interactive_owner();
    let at = Point::new(4, 8);
    let insert = editor.open_insert_text(&owner, at)?;
    let created = editor
        .change_insert_text(&insert.session, accept("Bias"))?
        .unwrap();
    let id = created.notes[0].id.number();
    let edit = editor.open_edit_text(&owner, id)?;
    let mut style = serde_json::to_value(&edit.appearance).unwrap();
    assert_eq!(style["border"], "solid");
    assert!(style["background"].is_number());
    style["border"] = "none".into();
    style["background"] = serde_json::Value::Null;
    editor.change_insert_text(&edit.session, TextInsertionAction::Cancel)?;
    assert_eq!(editor.sheet.document().notes(), created.notes);
    let edit = editor.open_edit_text(&owner, id)?;
    let updated = editor
        .change_insert_text(&edit.session, styled("Bias", &style))?
        .unwrap();
    let note = &updated.notes[0];
    assert_eq!(note.id.number(), id);
    assert_eq!(note.at, at);
    assert_eq!(serde_json::to_value(note.text_appearance()).unwrap(), style);
    editor.sheet.undo();
    assert_eq!(editor.sheet.document().notes(), created.notes);
    editor.sheet.redo();
    editor.save(&path)?;
    let reopened = editor.open(&path)?;
    assert_eq!(reopened.notes, updated.notes);
    std::fs::remove_file(path).map_err(|error| error.to_string())?;
    Ok(())
}

#[test]
fn styled_text_refuses_invalid_properties_and_commits_one_undo_step() -> Result<(), String> {
    let mut editor = Editor::default();
    let owner = editor.interactive_owner();
    let insert = editor.open_insert_text(&owner, Point::new(2, 4))?;
    assert!(insert.popup_available);
    let mut style = serde_json::json!({
        "border":"none", "background":null, "popup":true,
        "properties":{"fontFamily":"Consolas","fontSize":14,"fontStyle":3,"fontColor":0x0033_6699_u32,
            "ratios":[0,15,85,25,30,40]}
    });
    let text = "Short\nLonger description";
    assert!(
        editor
            .change_insert_text(&insert.session, styled(text, &style))
            .is_err()
    );
    assert!(editor.sheet.document().is_empty());
    assert!(!editor.sheet.can_undo());
    style["properties"]["ratios"][0] = 80.into();
    let snapshot = editor
        .change_insert_text(&insert.session, styled(text, &style))?
        .unwrap();
    let note = &snapshot.notes[0];
    assert_eq!(note.text, text);
    let session = editor.open_edit_text(&owner, note.id.number())?;
    assert_eq!(serde_json::to_value(session.appearance).unwrap(), style);
    editor.sheet.undo();
    assert!(editor.sheet.document().is_empty());
    assert!(
        editor
            .change_insert_text(&session.session, styled("Stale", &style))
            .is_err()
    );
    editor.sheet.redo();
    assert_eq!(editor.sheet.document().notes(), snapshot.notes);
    Ok(())
}
