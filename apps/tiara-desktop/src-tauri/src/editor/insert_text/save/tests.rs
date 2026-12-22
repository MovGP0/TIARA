use super::*;
use crate::TextInsertionAction;
use tiara_circuit::schematic_document::Point;

fn entry(workspace: &mut Workspace) -> String {
    let editor = workspace.active_mut();
    editor
        .open_insert_text(&editor.interactive_owner(), Point::new(2, 3))
        .unwrap()
        .session
}

#[test]
fn save_as_captures_raw_live_source_and_keeps_document_history_and_entry_unchanged() {
    let mut workspace = Workspace::default();
    workspace.active_mut().sheet.place("R", Point::new(0, 0));
    workspace.active_mut().sheet.undo();
    let session = entry(&mut workspace);
    let before = serde_json::to_value(workspace.snapshot()).unwrap();
    let source = "Ω \\q(unknown) \\s(😀)\n\tend\n";
    let request = workspace
        .active_mut()
        .prepare_text_file_save(&session, source.into())
        .unwrap();
    assert_eq!(request.dialog().file_name, "tinaequ.teq");
    assert_eq!(request.dialog().filter_name, "Tina equation (*.teq)");
    assert_eq!(request.dialog().extension, "teq");
    let token = workspace
        .stage_text_file_save(&request, Some(Path::new(".temp/unused-save.teq")))
        .unwrap()
        .unwrap();
    let mut writes = 0;
    workspace
        .write_text_file_save(&session, &token, |path, body| {
            assert_eq!(path, Path::new(".temp/unused-save.teq"));
            assert_eq!(body, source);
            writes += 1;
            Ok(())
        })
        .unwrap();
    assert_eq!(writes, 1);
    assert_eq!(serde_json::to_value(workspace.snapshot()).unwrap(), before);
    assert!(workspace.active().sheet.can_redo());
    assert!(
        workspace
            .write_text_file_save(&session, &token, |_, _| panic!(
                "Successful handle cannot replay"
            ))
            .is_err()
    );
    workspace
        .active_mut()
        .change_insert_text(&session, TextInsertionAction::Cancel)
        .unwrap();
    assert!(workspace.active().sheet.document().notes().is_empty());
}

#[test]
fn cancel_and_empty_paths_invalidate_the_pending_handle_without_writing() {
    let mut workspace = Workspace::default();
    let session = entry(&mut workspace);
    for destination in [None, Some(Path::new(""))] {
        let request = workspace
            .active_mut()
            .prepare_text_file_save(&session, String::new())
            .unwrap();
        assert_eq!(
            workspace
                .stage_text_file_save(&request, destination)
                .unwrap(),
            None
        );
        assert!(
            workspace
                .write_text_file_save(&session, &request.token, |_, _| panic!("Canceled"))
                .is_err()
        );
    }
}

#[test]
fn a_new_attempt_invalidates_older_selection_and_write_handles_and_requires_a_destination() {
    let mut workspace = Workspace::default();
    let session = entry(&mut workspace);
    let old = workspace
        .active_mut()
        .prepare_text_file_save(&session, "old".into())
        .unwrap();
    let old_token = workspace
        .stage_text_file_save(&old, Some(Path::new(".temp/unused-old.teq")))
        .unwrap()
        .unwrap();
    let current = workspace
        .active_mut()
        .prepare_text_file_save(&session, "current".into())
        .unwrap();
    assert!(
        workspace
            .stage_text_file_save(&old, Some(Path::new(".temp/unused-old.teq")))
            .is_err()
    );
    assert!(
        workspace
            .write_text_file_save(&session, &old_token, |_, _| panic!("Replaced handle"))
            .is_err()
    );
    assert!(
        workspace
            .write_text_file_save(&session, &current.token, |_, _| panic!("No destination"))
            .is_err()
    );
    let token = workspace
        .stage_text_file_save(&current, Some(Path::new(".temp/unused-new.teq")))
        .unwrap()
        .unwrap();
    workspace
        .write_text_file_save(&session, &token, |_, body| {
            assert_eq!(body, "current");
            Ok(())
        })
        .unwrap();
}

#[test]
fn invalid_source_and_write_failure_preserve_the_sheet_and_retry_owner() {
    let mut workspace = Workspace::default();
    let session = entry(&mut workspace);
    let before = serde_json::to_value(workspace.snapshot()).unwrap();
    for body in ["bad\0source".into(), "x".repeat(65_537)] {
        assert!(
            workspace
                .active_mut()
                .prepare_text_file_save(&session, body)
                .is_err()
        );
    }
    let request = workspace
        .active_mut()
        .prepare_text_file_save(&session, "source".into())
        .unwrap();
    let token = workspace
        .stage_text_file_save(&request, Some(Path::new(".temp/unused-error.teq")))
        .unwrap()
        .unwrap();
    assert_eq!(
        workspace
            .write_text_file_save(&session, &token, |_, _| Err("write failed".into()))
            .unwrap_err(),
        "write failed"
    );
    assert_eq!(serde_json::to_value(workspace.snapshot()).unwrap(), before);
    workspace
        .write_text_file_save(&session, &token, |_, body| {
            assert_eq!(body, "source");
            Ok(())
        })
        .unwrap();
}

#[test]
fn changed_source_tab_storage_or_entry_cannot_stage_or_write_a_prepared_save() {
    for change in 0..5 {
        let mut workspace = Workspace::default();
        let session = entry(&mut workspace);
        let request = workspace
            .active_mut()
            .prepare_text_file_save(&session, "source".into())
            .unwrap();
        let token = workspace
            .stage_text_file_save(&request, Some(Path::new(".temp/unused-stale.teq")))
            .unwrap()
            .unwrap();
        match change {
            0 => {
                workspace.active_mut().sheet.place("R", Point::new(1, 2));
            }
            1 => {
                workspace.new_document(false);
            }
            2 => {
                workspace.active_mut().native_file = true;
            }
            3 => {
                entry(&mut workspace);
            }
            _ => {
                workspace
                    .active_mut()
                    .change_insert_text(&session, TextInsertionAction::Cancel)
                    .unwrap();
            }
        }
        assert!(
            workspace
                .stage_text_file_save(&request, Some(Path::new(".temp/unused-stale.teq")))
                .is_err()
        );
        assert!(
            workspace
                .write_text_file_save(&session, &token, |_, _| panic!("Stale save must not write"))
                .is_err()
        );
        assert!(workspace.active().sheet.document().notes().is_empty());
    }
}
