use std::path::PathBuf;

use super::{NetlistEditorDocument, SavePlan};
use crate::netlist_viewer::{
    ClipboardPayload, NetlistDocument, ReplaceMode, SearchOptions, SearchOutcome, SelectionMode,
    replace_matches,
};

#[test]
fn saved_state_undo_before_latest_save_is_modified_even_if_the_snapshot_was_once_clean() {
    let mut document = NetlistDocument::default();
    document.record_editor_text("original Ω".into());
    document.mark_saved();
    document.set_selection(1..4, SelectionMode::Column);
    document.record_editor_text("written Ω".into());
    document.mark_saved();
    assert!(document.undo());
    assert_eq!(document.text, "original Ω");
    assert!(
        document.modified,
        "Restored text differs from the latest confirmed write"
    );
    assert_eq!(document.selection, 1..4);
    assert_eq!(document.selection_mode, SelectionMode::Column);
}

#[test]
fn saved_state_undo_back_to_a_new_checkpoint_is_clean_even_if_its_snapshot_was_modified() {
    let mut document = NetlistDocument::default();
    document.record_editor_text("original".into());
    document.mark_saved();
    document.record_editor_text("written".into());
    document.record_editor_text("later".into());
    document.record_editor_text("written".into());
    document.mark_saved();
    assert!(document.undo());
    assert_eq!(document.text, "later");
    assert!(document.modified);
    assert!(document.undo());
    assert_eq!(document.text, "written");
    assert!(!document.modified);
    assert!(document.undo());
    assert_eq!(document.text, "original");
    assert!(document.modified);
}

#[test]
fn saved_state_typing_back_to_the_confirmed_text_is_clean_without_saving_again() {
    let mut document = NetlistDocument::default();
    document.record_editor_text("saved Ω".into());
    document.mark_saved();
    document.record_editor_text("temporary".into());
    document.record_editor_text("saved Ω".into());
    assert!(!document.modified);
    assert!(document.undo());
    assert_eq!(document.text, "temporary");
    assert!(document.modified);
}

#[test]
fn saved_state_grouped_replace_compares_against_the_current_saved_text() {
    let mut document = NetlistDocument::default();
    document.record_editor_text("R1 1 0 1k\nR2 1 0 1k".into());
    document.mark_saved();
    let original = document.text.clone();
    let mut options = SearchOptions {
        query: "1k".into(),
        replacement: "2k".into(),
        replace_mode: ReplaceMode::All,
        ..SearchOptions::default()
    };
    assert_eq!(
        replace_matches(&mut document, &options),
        SearchOutcome::Replaced(2)
    );
    assert!(document.modified);
    options.query = "2k".into();
    options.replacement = "1k".into();
    document.set_selection(0..0, SelectionMode::Normal);
    assert_eq!(
        replace_matches(&mut document, &options),
        SearchOutcome::Replaced(2)
    );
    assert_eq!(document.text, original);
    assert!(!document.modified);
    assert!(document.undo());
    assert_eq!(document.text, "R1 1 0 2k\nR2 1 0 2k");
    assert!(document.modified);
    assert!(document.undo());
    assert_eq!(document.text, original);
    assert!(!document.modified);
}

#[test]
fn saved_state_pasting_the_confirmed_source_over_a_changed_document_is_clean() {
    let mut document = NetlistDocument::default();
    document.record_editor_text("saved".into());
    document.mark_saved();
    document.record_editor_text("changed".into());
    document.select_all();
    assert!(document.paste(&ClipboardPayload {
        text: "saved".into(),
        selection_mode: SelectionMode::Normal
    }));
    assert!(!document.modified);
}

#[test]
fn saved_state_async_write_keeps_later_text_modified_but_undo_to_written_text_is_clean() {
    let mut document = NetlistEditorDocument::default();
    document.load(PathBuf::from("owned.cir"), "original".into());
    document.editor.record_editor_text("captured Ω".into());
    let SavePlan::Write(request) = document.plan_save() else {
        panic!("Expected owned file write");
    };
    document.editor.record_editor_text("later Ω".into());
    document.complete_save(&request);
    assert_eq!(document.editor.text, "later Ω");
    assert!(document.editor.modified);
    assert!(document.editor.undo());
    assert_eq!(document.editor.text, request.text);
    assert!(
        !document.editor.modified,
        "Undo restored the bytes confirmed by the write"
    );
    assert_eq!(document.plan_save(), SavePlan::Noop);
    assert!(document.editor.undo());
    assert_eq!(document.editor.text, "original");
    assert!(document.editor.modified);
    assert!(matches!(document.plan_save(), SavePlan::Write(_)));
}

#[test]
fn saved_state_async_write_invalidates_the_previous_saved_baseline_after_user_undo() {
    let mut document = NetlistEditorDocument::default();
    document.load(PathBuf::from("owned.cir"), "original".into());
    document.editor.record_editor_text("captured".into());
    let SavePlan::Write(request) = document.plan_save() else {
        panic!("Expected owned file write");
    };
    assert!(document.editor.undo());
    assert_eq!(document.editor.text, "original");
    assert!(!document.editor.modified);
    document.complete_save(&request);
    assert_eq!(document.editor.text, "original");
    assert!(
        document.editor.modified,
        "The file now holds captured, not original"
    );
    assert!(matches!(document.plan_save(), SavePlan::Write(_)));
    document.editor.record_editor_text(request.text.clone());
    assert!(!document.editor.modified);
}
