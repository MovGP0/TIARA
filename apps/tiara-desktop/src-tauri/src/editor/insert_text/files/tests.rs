use super::*;
use crate::TextInsertionAction;
use tiara_circuit::schematic_document::Point;

fn entry(editor: &mut Editor) -> String {
    editor
        .open_insert_text(&editor.interactive_owner(), Point::new(2, 3))
        .unwrap()
        .session
}

#[test]
fn opening_resets_the_native_dialog_and_reads_complete_source_without_changing_the_sheet() {
    let mut editor = Editor::default();
    editor.sheet.place("R", Point::new(0, 0));
    editor.sheet.mark_saved();
    let session = entry(&mut editor);
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    for source in [r"\f(n,d)", "", r"\a(Link,http://www.)"] {
        let request = editor.prepare_text_file_open(&session).unwrap();
        assert_eq!(request.dialog().file_name, "tinaequ.teq");
        editor.validate_text_file_open(&request).unwrap();
        let loaded = request.read_with(
            |dialog| {
                assert_eq!(dialog.file_name, "tinaequ.teq");
                assert_eq!(dialog.filter_name, "Tina equation (*.teq)");
                assert_eq!(dialog.extension, "teq");
                Ok(Some(PathBuf::from("chosen.teq")))
            },
            |path| {
                assert_eq!(path, Path::new("chosen.teq"));
                Ok(source.into())
            },
        );
        assert_eq!(
            editor.finish_text_file_open(loaded).unwrap(),
            Some(source.into())
        );
        assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
        assert!(!editor.sheet.is_modified());
    }
}

#[test]
fn canceled_and_empty_successful_paths_never_call_the_reader_or_consume_the_entry() {
    let mut editor = Editor::default();
    let session = entry(&mut editor);
    for selected in [None, Some(PathBuf::new())] {
        let request = editor.prepare_text_file_open(&session).unwrap();
        let loaded = request.read_with(|_| Ok(selected), |_| panic!("No selected file"));
        assert_eq!(editor.finish_text_file_open(loaded).unwrap(), None);
        assert!(editor.prepare_text_file_open(&session).is_ok());
    }
    editor
        .change_insert_text(&session, TextInsertionAction::Cancel)
        .unwrap();
    assert!(editor.prepare_text_file_open(&session).is_err());
    assert!(editor.sheet.document().notes().is_empty());
}

#[test]
fn failed_or_invalid_reads_preserve_the_document_redo_and_retry_token() {
    let mut editor = Editor::default();
    editor.sheet.place("R", Point::new(0, 0));
    editor.sheet.undo();
    let session = entry(&mut editor);
    let before = editor.sheet.document().clone();
    for result in [
        Err("read failed".into()),
        Ok("bad\0source".into()),
        Ok("x".repeat(65_537)),
    ] {
        let loaded = editor
            .prepare_text_file_open(&session)
            .unwrap()
            .read_with(|_| Ok(Some(PathBuf::from("source.teq"))), |_| result);
        assert!(editor.finish_text_file_open(loaded).is_err());
        assert_eq!(editor.sheet.document(), &before);
        assert!(editor.sheet.can_redo());
        assert!(editor.prepare_text_file_open(&session).is_ok());
    }
    let loaded = editor.prepare_text_file_open(&session).unwrap().read_with(
        |_| Err("dialog failed".into()),
        |_| panic!("No read after dialog error"),
    );
    assert_eq!(
        editor.finish_text_file_open(loaded).unwrap_err(),
        "dialog failed"
    );
}

#[test]
fn stale_selection_and_read_requests_cannot_cross_entry_or_document_ownership() {
    let mut editor = Editor::default();
    let session = entry(&mut editor);
    let request = editor.prepare_text_file_open(&session).unwrap();
    let replacement = entry(&mut editor);
    assert!(editor.validate_text_file_open(&request).is_err());
    let loaded = request.read_with(|_| Ok(None), |_| panic!("Canceled"));
    assert!(editor.finish_text_file_open(loaded).is_err());

    let request = editor.prepare_text_file_open(&replacement).unwrap();
    let loaded = request.read_with(
        |_| Ok(Some(PathBuf::from("source.teq"))),
        |_| Ok("loaded".into()),
    );
    editor.sheet.place("C", Point::new(1, 2));
    assert!(
        editor
            .finish_text_file_open(loaded)
            .unwrap_err()
            .contains("scope changed")
    );
    assert!(editor.sheet.document().notes().is_empty());
}

#[test]
fn unsupported_native_storage_is_refused_before_selection_and_after_read() {
    let mut editor = Editor::default();
    let session = entry(&mut editor);
    let request = editor.prepare_text_file_open(&session).unwrap();
    editor.native_file = true;
    assert!(
        editor
            .prepare_text_file_open(&session)
            .unwrap_err()
            .contains("Native TSC")
    );
    assert!(
        editor
            .validate_text_file_open(&request)
            .unwrap_err()
            .contains("Native TSC")
    );
    let loaded = request.read_with(|_| Ok(None), |_| panic!("Canceled"));
    assert!(
        editor
            .finish_text_file_open(loaded)
            .unwrap_err()
            .contains("Native TSC")
    );
}
