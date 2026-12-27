use super::*;
use crate::editor::Workspace;
use crate::editor::insert_text::TextInsertionAction;
use tiara_circuit::schematic_document::Point;

#[test]
fn help_success_and_failure_preserve_the_document_and_allow_later_acceptance() {
    for fail in [false, true] {
        let mut editor = Editor::default();
        let part = editor.sheet.place("R", Point::new(1, 2));
        editor.sheet.select(part, false);
        editor.sheet.mark_saved();
        let info = editor
            .open_insert_text(&editor.interactive_owner(), Point::new(8, 9))
            .unwrap();
        let before = serde_json::to_value(editor.snapshot()).unwrap();
        let before_document = editor.sheet.document().clone();
        assert_eq!(serde_json::to_value(&info).unwrap()["helpAvailable"], false);
        let mut context = None;
        let result = editor.show_text_help(&info.session, true, |value| {
            context = Some(value);
            if fail {
                Err("browser unavailable".into())
            } else {
                Ok(())
            }
        });
        assert_eq!(result.is_err(), fail);
        assert_eq!(context, Some(0x20b));
        assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
        let accepted = editor
            .change_insert_text(
                &info.session,
                TextInsertionAction::Accept {
                    body: "Unsubmitted Ω\nsecond line".into(),
                },
            )
            .unwrap()
            .unwrap();
        assert_eq!(accepted.notes[0].text, "Unsubmitted Ω\nsecond line");
        assert_eq!(accepted.notes[0].at, Point::new(8, 9));
        editor.sheet.undo();
        assert!(editor.sheet.document().same_contents(&before_document));
        assert!(editor.sheet.document().is_selected(part));
        assert!(!editor.sheet.is_modified());
        assert!(editor.sheet.can_redo());
    }
}

#[test]
fn unavailable_closed_and_replaced_sessions_refuse_help_before_provider_dispatch() {
    let mut editor = Editor::default();
    assert!(
        editor
            .show_text_help("missing", true, |_| panic!(
                "No provider for a closed session"
            ))
            .is_err()
    );
    let first = editor
        .open_insert_text(&editor.interactive_owner(), Point::new(1, 2))
        .unwrap();
    assert!(
        editor
            .show_text_help(&first.session, false, |_| panic!(
                "No missing help provider"
            ))
            .is_err()
    );
    let next = editor
        .open_insert_text(&editor.interactive_owner(), Point::new(3, 4))
        .unwrap();
    assert!(
        editor
            .show_text_help(&first.session, true, |_| panic!("No stale provider"))
            .is_err()
    );
    editor
        .change_insert_text(&next.session, TextInsertionAction::Cancel)
        .unwrap();
    assert!(
        editor
            .show_text_help(&next.session, true, |_| panic!("No cancelled provider"))
            .is_err()
    );
    assert!(!editor.sheet.can_undo());
}

#[test]
fn source_changes_and_native_storage_cannot_dispatch_text_help() {
    let mut editor = Editor::default();
    let info = editor
        .open_insert_text(&editor.interactive_owner(), Point::new(1, 2))
        .unwrap();
    editor.sheet.place("R", Point::new(3, 4));
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    assert!(
        editor
            .show_text_help(&info.session, true, |_| panic!(
                "No changed-source provider"
            ))
            .is_err()
    );
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
    let info = editor
        .open_insert_text(&editor.interactive_owner(), Point::new(1, 2))
        .unwrap();
    editor.native_file = true;
    assert!(
        editor
            .show_text_help(&info.session, true, |_| panic!(
                "No unsupported native provider"
            ))
            .unwrap_err()
            .contains("Native TSC")
    );
}

#[test]
fn a_different_active_tab_cannot_dispatch_an_old_text_help_request() {
    let mut workspace = Workspace::default();
    let editor = workspace.active_mut();
    let info = editor
        .open_insert_text(&editor.interactive_owner(), Point::new(1, 2))
        .unwrap();
    workspace.new_document(false);
    let before = serde_json::to_value(workspace.snapshot()).unwrap();
    assert!(
        workspace
            .active_mut()
            .show_text_help(&info.session, true, |_| panic!("No different-tab provider"))
            .is_err()
    );
    assert_eq!(serde_json::to_value(workspace.snapshot()).unwrap(), before);
}
