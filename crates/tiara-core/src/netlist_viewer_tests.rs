use super::{
    ClipboardPayload, Diagnostic, GuardDecision, NetlistDocument, ReplaceMode, SavePromptChoice,
    SearchOptions, SearchOutcome, SelectionMode, SpecialTextTarget, ViewerMode,
    evaluate_unsaved_guard, find_next, navigate_diagnostic, plan_close, plan_save_as,
    replace_matches, reveal_special_text_target,
};

#[test]
fn unsaved_guard_continues_after_yes_without_waiting_for_save_result() {
    assert_eq!(
        evaluate_unsaved_guard(true, Some(SavePromptChoice::Yes)),
        GuardDecision::Continue { request_save: true }
    );
    assert_eq!(
        evaluate_unsaved_guard(true, Some(SavePromptChoice::Cancel)),
        GuardDecision::Cancel
    );
}

#[test]
fn new_and_loaded_documents_remain_modified_as_recovered() {
    let mut document = NetlistDocument::default();
    document.create_new();
    assert!(document.modified);
    document.load("R1 1 0 1k".to_owned());
    assert!(document.modified);
}

#[test]
fn cut_copies_before_one_grouped_delete_and_undo_restores_state() {
    let mut document = NetlistDocument::default();
    document.record_editor_text("abcdef".to_owned());
    document.set_selection(1..4, SelectionMode::Column);
    let payload = document.cut_selection().expect("selection");
    assert_eq!(
        payload,
        ClipboardPayload {
            text: "bcd".to_owned(),
            selection_mode: SelectionMode::Column,
        }
    );
    assert_eq!(document.text, "aef");
    assert!(document.undo());
    assert_eq!(document.text, "abcdef");
    assert_eq!(document.selection, 1..4);
}

#[test]
fn read_only_and_empty_selection_operations_are_no_ops() {
    let mut document = NetlistDocument {
        text: "abc".to_owned(),
        read_only: true,
        ..NetlistDocument::default()
    };
    document.set_selection(0..2, SelectionMode::Normal);
    assert!(document.cut_selection().is_none());
    assert!(!document.delete_selection());
    assert!(!document.paste(&ClipboardPayload {
        text: "x".to_owned(),
        selection_mode: SelectionMode::Normal,
    }));
    assert_eq!(document.text, "abc");
}

#[test]
fn find_and_replace_honor_case_whole_word_and_repeat_position() {
    let mut document = NetlistDocument {
        text: "R1 r10 r1".to_owned(),
        ..NetlistDocument::default()
    };
    let options = SearchOptions {
        query: "r1".to_owned(),
        replacement: "X".to_owned(),
        case_sensitive: false,
        whole_word: true,
        ..SearchOptions::default()
    };
    assert_eq!(find_next(&mut document, &options), SearchOutcome::Found);
    assert_eq!(document.selection, 0..2);
    assert_eq!(find_next(&mut document, &options), SearchOutcome::Found);
    assert_eq!(document.selection, 7..9);
    let all = SearchOptions {
        replace_mode: ReplaceMode::All,
        ..options
    };
    document.selection = 0..0;
    assert_eq!(
        replace_matches(&mut document, &all),
        SearchOutcome::Replaced(2)
    );
    assert_eq!(document.text, "X r10 X");
}

#[test]
fn mode_dependent_save_and_close_routes_remain_typed() {
    assert!(matches!(
        plan_save_as(ViewerMode::Standalone, "text"),
        super::SaveAsRoute::SelectFile
    ));
    assert!(matches!(
        plan_save_as(ViewerMode::Integrated, "text"),
        super::SaveAsRoute::Host(_)
    ));
    assert!(matches!(
        plan_close(ViewerMode::Integrated, "text"),
        super::CloseRequest::CloseIntegratedEditor { .. }
    ));
}

#[test]
fn diagnostic_navigation_and_special_text_reveal_are_safe_no_ops() {
    let diagnostic = Diagnostic {
        message: "line 4".to_owned(),
        source_line: Some(4),
        source_identifier: None,
    };
    assert_eq!(
        navigate_diagnostic(&diagnostic).expect("navigation").line,
        4
    );
    let target = SpecialTextTarget {
        document_identifier: "macro-a".to_owned(),
        needle: "R1".to_owned(),
    };
    assert!(reveal_special_text_target("macro-b", "R1", &target).is_none());
    let reveal = reveal_special_text_target("macro-a", "xx R1", &target).expect("reveal");
    assert_eq!(reveal.caret, 3);
    assert_eq!(reveal.selection, 3..4);
}
