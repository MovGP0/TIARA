use super::*;
use crate::editor::Workspace;
use crate::editor::insert_text::TextInsertionAction;
use tiara_circuit::schematic_document::Point;

#[test]
fn clipboard_reads_preserve_absent_empty_and_literal_text_without_changing_the_editor() {
    for value in [None, Some(String::new()), Some(" Ω😀\r\n\\f(n,d) ".into())] {
        let mut editor = Editor::default();
        let info = editor
            .open_insert_text(&editor.interactive_owner(), Point::new(2, 3))
            .unwrap();
        let before = serde_json::to_value(editor.snapshot()).unwrap();
        let mut calls = 0;
        let read = editor
            .read_text_for_paste(&info.session, || {
                calls += 1;
                Ok(value.clone())
            })
            .unwrap();
        assert_eq!(read, value);
        assert_eq!(calls, 1);
        assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
        editor
            .change_insert_text(&info.session, TextInsertionAction::Cancel)
            .unwrap();
    }
}

#[test]
fn failed_or_invalid_clipboard_reads_preserve_the_draft_owner_and_allow_retry() {
    let mut editor = Editor::default();
    let info = editor
        .open_insert_text(&editor.interactive_owner(), Point::new(0, 0))
        .unwrap();
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    assert_eq!(
        editor
            .read_text_for_paste(&info.session, || Err("clipboard busy".into()))
            .unwrap_err(),
        "clipboard busy"
    );
    for text in [
        "a\0b".into(),
        "a\u{85}b".into(),
        "a".repeat(MAX_TEXT_BYTES + 1),
        "😀".repeat(MAX_TEXT_BYTES / 4 + 1),
    ] {
        assert!(
            editor
                .read_text_for_paste(&info.session, || Ok(Some(text)))
                .is_err()
        );
        assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
    }
    assert_eq!(
        editor
            .read_text_for_paste(&info.session, || Ok(Some("retry Ω".into())))
            .unwrap()
            .as_deref(),
        Some("retry Ω")
    );
}

#[test]
fn outdated_changed_native_and_different_tab_sessions_refuse_paste_before_reading() {
    let mut editor = Editor::default();
    let first = editor
        .open_insert_text(&editor.interactive_owner(), Point::new(0, 0))
        .unwrap();
    editor.sheet.place("R", Point::new(1, 2));
    assert!(
        editor
            .read_text_for_paste(&first.session, || panic!("No changed source read"))
            .is_err()
    );
    let current = editor
        .open_insert_text(&editor.interactive_owner(), Point::new(0, 0))
        .unwrap();
    assert!(
        editor
            .read_text_for_paste(&first.session, || panic!("No replaced owner read"))
            .is_err()
    );
    editor.native_file = true;
    assert!(
        editor
            .read_text_for_paste(&current.session, || panic!("No native source read"))
            .is_err()
    );
    editor.native_file = false;
    editor
        .change_insert_text(&current.session, TextInsertionAction::Cancel)
        .unwrap();
    assert!(
        editor
            .read_text_for_paste(&current.session, || panic!("No closed owner read"))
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
            .read_text_for_paste(&info.session, || panic!("No other tab read"))
            .is_err()
    );
}

#[test]
fn clipboard_payload_limit_counts_utf8_bytes_and_keeps_valid_whitespace_at_the_boundary() {
    let mut editor = Editor::default();
    let info = editor
        .open_insert_text(&editor.interactive_owner(), Point::new(0, 0))
        .unwrap();
    let boundary = "Ω".repeat(MAX_TEXT_BYTES / 2);
    assert_eq!(
        editor
            .read_text_for_paste(&info.session, || Ok(Some(boundary.clone())))
            .unwrap(),
        Some(boundary)
    );
    let windows_lines = "\r\n".repeat(MAX_TEXT_BYTES);
    assert_eq!(
        editor
            .read_text_for_paste(&info.session, || Ok(Some(windows_lines.clone())))
            .unwrap(),
        Some(windows_lines)
    );
    assert_eq!(
        editor
            .read_text_for_paste(&info.session, || Ok(Some("\t\r\n ".into())))
            .unwrap()
            .as_deref(),
        Some("\t\r\n ")
    );
}
