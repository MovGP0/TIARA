use std::path::PathBuf;

use super::*;
use crate::netlist_editor::{NetlistEditorAction, NetlistEditorCommand};

pub(super) fn draft() -> (NetlistEditorState, NetlistEditorInfo) {
    let mut state = NetlistEditorState::default();
    let info = state
        .handle(NetlistEditorAction::Open, Some("original source"))
        .unwrap()
        .unwrap();
    let info = state
        .handle(
            NetlistEditorAction::Change {
                session: info.session,
                revision: info.revision,
                command: NetlistEditorCommand::Text {
                    selection: None,
                    text: "* edited Ω\nR1 1 0 1k\n.END\n".into(),
                },
            },
            None,
        )
        .unwrap()
        .unwrap();
    (state, info)
}

#[test]
fn netlist_save_as_cancel_preserves_the_entire_document_and_never_writes() {
    let (mut state, info) = draft();
    let before = state.document.clone();
    let prepared = state.prepare_save_as(&info.session, info.revision).unwrap();
    assert_eq!(prepared.request.path, Path::new("noname.cir"));
    assert_eq!(prepared.request.text, info.text);
    let reply = state
        .finish_save(prepared, None, |_| panic!("Cancel must not write"))
        .unwrap()
        .unwrap();
    assert_eq!(state.document, before);
    assert!(matches!(reply.file_outcome, Some(FileOutcome::Cancelled)));
    assert!(reply.modified);
    assert!(
        state
            .prepare_save_as(&reply.session, reply.revision)
            .is_ok()
    );
}

#[test]
fn netlist_save_as_blocks_replacement_edits_and_duplicate_pickers() {
    let (mut state, info) = draft();
    let prepared = state.prepare_save_as(&info.session, info.revision).unwrap();
    assert!(state.prepare_save_as(&info.session, info.revision).is_err());
    assert!(
        state
            .handle(NetlistEditorAction::Open, Some("replacement"))
            .is_err()
    );
    assert!(
        state
            .handle(
                NetlistEditorAction::Change {
                    session: info.session,
                    revision: info.revision,
                    command: NetlistEditorCommand::Text {
                        selection: None,
                        text: "late edit".into()
                    },
                },
                None
            )
            .is_err()
    );
    assert_eq!(state.document.editor.text, info.text);
    state.finish_save(prepared, None, |_| Ok(())).unwrap();
}

#[test]
fn netlist_save_as_failure_keeps_path_recent_files_and_revision_and_allows_retry() {
    let (mut state, info) = draft();
    let before = state.document.clone();
    let prepared = state.prepare_save_as(&info.session, info.revision).unwrap();
    let error = state
        .finish_save(prepared, Some(Path::new("selected.cir")), |_| {
            Err("injected write failure".into())
        })
        .unwrap_err();
    assert_eq!(error, "injected write failure");
    assert_eq!(state.document, before);
    assert_eq!(state.revision, info.revision);
    let prepared = state.prepare_save_as(&info.session, info.revision).unwrap();
    let result = state
        .finish_save(prepared, Some(Path::new("selected.cir")), |request| {
            assert_eq!(request.text, info.text);
            assert_eq!(request.path, Path::new("selected.cir"));
            assert!(request.update_path);
            Ok(())
        })
        .unwrap()
        .unwrap();
    assert!(!result.modified);
    assert_eq!(state.document.recent_files, [PathBuf::from("selected.cir")]);
    assert!(matches!(result.file_outcome, Some(FileOutcome::Saved)));
}

#[test]
fn netlist_save_as_stale_completions_do_not_write_or_release_the_current_request() {
    let (mut state, info) = draft();
    let prepared = state.prepare_save_as(&info.session, info.revision).unwrap();
    let obsolete = PreparedNetlistSave {
        session: prepared.session.clone(),
        revision: prepared.revision,
        operation: prepared.operation.wrapping_sub(1),
        after_save: None,
        request: prepared.request.clone(),
    };
    assert!(
        state
            .finish_save(obsolete, Some(Path::new("wrong.cir")), |_| panic!(
                "Stale completion must not write"
            ))
            .is_err()
    );
    assert_eq!(state.pending_operation, Some(prepared.operation));
    state.finish_save(prepared, None, |_| Ok(())).unwrap();
    assert!(state.prepare_save_as(&info.session, info.revision).is_err());
}

#[test]
fn netlist_save_as_does_not_mark_later_text_saved_when_it_writes_the_captured_source() {
    let (mut state, info) = draft();
    let prepared = state.prepare_save_as(&info.session, info.revision).unwrap();
    // Public edits are blocked while pending. Also retain the core comparison
    // if a future internal producer changes text without going through that guard.
    state
        .document
        .editor
        .record_editor_text("later internal text".into());
    let reply = state
        .finish_save(prepared, Some(Path::new("captured.cir")), |request| {
            assert_eq!(request.text, info.text);
            Ok(())
        })
        .unwrap()
        .unwrap();
    assert_eq!(reply.text, "later internal text");
    assert!(reply.modified);
    assert_eq!(reply.file_name, "captured.cir");
}
