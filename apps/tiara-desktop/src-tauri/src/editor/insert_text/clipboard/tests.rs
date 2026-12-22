use super::*;
use crate::editor::Workspace;
use crate::editor::insert_text::{MAX_TEXT_BYTES, TextInsertionAction};
use tiara_circuit::schematic_document::Point;

#[test]
fn copy_success_and_failure_preserve_the_session_and_complete_editor_snapshot() {
    for fail in [false, true] {
        let mut editor = Editor::default();
        let part = editor.sheet.place("R", Point::new(1, 2));
        editor.sheet.select(part, false);
        editor.sheet.mark_saved();
        let info = editor
            .open_insert_text(&editor.interactive_owner(), Point::new(3, 4))
            .unwrap();
        let before = serde_json::to_value(editor.snapshot()).unwrap();
        let mut copied = None;
        let result = editor.copy_text(&info.session, " Ω😀\n\\f(n,d) ", |text| {
            copied = Some(text.to_owned());
            if fail {
                Err("clipboard busy".into())
            } else {
                Ok(())
            }
        });
        assert_eq!(result.is_err(), fail);
        assert_eq!(
            copied.as_deref(),
            Some(if cfg!(windows) {
                " Ω😀\r\n\\f(n,d) "
            } else {
                " Ω😀\n\\f(n,d) "
            })
        );
        assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
        let accepted = editor
            .change_insert_text(
                &info.session,
                TextInsertionAction::Accept {
                    body: "Complete unsubmitted draft".into(),
                },
            )
            .unwrap()
            .unwrap();
        assert_eq!(accepted.notes[0].text, "Complete unsubmitted draft");
        assert_eq!(accepted.notes[0].at, Point::new(3, 4));
    }
}

#[test]
fn empty_invalid_and_oversized_clipboard_payloads_do_not_invoke_the_provider() {
    let mut editor = Editor::default();
    let info = editor
        .open_insert_text(&editor.interactive_owner(), Point::new(0, 0))
        .unwrap();
    editor
        .copy_text(&info.session, "", |_| {
            panic!("No write for an empty selection")
        })
        .unwrap();
    for text in [
        "before\0after".into(),
        "a".repeat(MAX_TEXT_BYTES + 1),
        "😀".repeat(MAX_TEXT_BYTES / 4 + 1),
    ] {
        assert!(
            editor
                .copy_text(&info.session, &text, |_| panic!(
                    "No lossy or oversized write"
                ))
                .is_err()
        );
    }
    let boundary = "Ω".repeat(MAX_TEXT_BYTES / 2);
    editor
        .copy_text(&info.session, &boundary, |text| {
            assert_eq!(text, boundary);
            Ok(())
        })
        .unwrap();
    assert!(!editor.sheet.can_undo());
}

#[test]
fn changed_native_closed_replaced_and_different_tab_owners_refuse_copy_before_output() {
    let mut editor = Editor::default();
    let first = editor
        .open_insert_text(&editor.interactive_owner(), Point::new(0, 0))
        .unwrap();
    editor.sheet.place("R", Point::new(1, 2));
    assert!(
        editor
            .copy_text(&first.session, "draft", |_| panic!("No changed source"))
            .is_err()
    );
    let current = editor
        .open_insert_text(&editor.interactive_owner(), Point::new(0, 0))
        .unwrap();
    assert!(
        editor
            .copy_text(&first.session, "draft", |_| panic!("No replaced session"))
            .is_err()
    );
    editor.native_file = true;
    assert!(
        editor
            .copy_text(&current.session, "draft", |_| panic!("No native source"))
            .is_err()
    );
    editor.native_file = false;
    editor
        .change_insert_text(&current.session, TextInsertionAction::Cancel)
        .unwrap();
    assert!(
        editor
            .copy_text(&current.session, "draft", |_| panic!("No closed session"))
            .is_err()
    );
    let mut workspace = Workspace::default();
    let active = workspace.active_mut();
    let info = active
        .open_insert_text(&active.interactive_owner(), Point::new(0, 0))
        .unwrap();
    workspace.new_document(false);
    assert!(
        workspace
            .active_mut()
            .copy_text(&info.session, "draft", |_| panic!("No other tab"))
            .is_err()
    );
}

#[test]
fn clipboard_line_endings_preserve_blank_lines_without_a_trailing_newline() {
    let text = " Ω\r\n\r\n😀\rfinal\nline";
    assert_eq!(clipboard_text(text, true), " Ω\r\n\r\n😀\r\nfinal\r\nline");
    assert_eq!(clipboard_text(text, false), text);
    assert_eq!(clipboard_text("", true), "");
    assert_eq!(clipboard_text("\n", true), "\r\n");
}
