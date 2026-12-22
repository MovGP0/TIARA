use super::*;

#[test]
fn update_routes_every_search_option_and_builds_the_view() {
    let mut dialog = SearchDialog::default();

    drop(dialog.update(Message::QueryChanged("needle".to_owned())));
    drop(dialog.update(Message::CaseSensitiveChanged(true)));
    drop(dialog.update(Message::FindAllChanged(true)));
    drop(dialog.update(Message::FromBeginningChanged(true)));
    drop(dialog.view());

    assert_eq!(dialog.query, "needle");
    assert!(dialog.case_sensitive);
    assert!(dialog.find_all);
    assert!(dialog.results_enabled);
    assert!(dialog.from_beginning);
}

fn pages() -> Vec<ReportPage> {
    vec![
        ReportPage {
            content: vec![SearchableText {
                text: "Alpha alpha".to_owned(),
                horizontal: 10,
                vertical: 20,
            }],
        },
        ReportPage {
            content: vec![SearchableText {
                text: "alpha beta".to_owned(),
                horizontal: 30,
                vertical: 40,
            }],
        },
    ]
}

#[test]
fn find_all_checkbox_only_changes_mode_and_result_control_state() {
    let mut dialog = SearchDialog {
        results: vec![SearchResultNode::PageHeading {
            page_index: 0,
            label: "Page 1".to_owned(),
        }],
        ..SearchDialog::default()
    };
    dialog.set_find_all(true);
    assert!(dialog.find_all);
    assert!(dialog.results_enabled);
    assert_eq!(dialog.results.len(), 1);
}

#[test]
fn enter_in_search_editor_runs_the_find_command() {
    let mut dialog = SearchDialog {
        query: "alpha".to_owned(),
        from_beginning: true,
        ..SearchDialog::default()
    };

    assert_eq!(
        dialog.find_key_down(ENTER_KEY_CODE, &pages()),
        Some(SearchOutcome::SingleMatch(MatchLocation {
            page_index: 0,
            content_index: 0,
            match_offset: 0,
            horizontal: 10,
            vertical: 20,
        }))
    );
}

#[test]
fn form_create_configures_the_hidden_result_tree() {
    let mut dialog = SearchDialog {
        results_enabled: true,
        ..SearchDialog::default()
    };

    dialog.form_create(183, 185);

    assert_eq!(
        dialog.result_tree_layout,
        Some(SearchResultTreeLayout {
            left: 0,
            top: 185,
            width: 183,
            height: 231,
            fill_remaining_space: true,
            auto_expand: true,
            indent: 19,
            tab_order: 1,
        })
    );
    assert!(!dialog.results_enabled);
}

#[test]
fn form_key_down_ignores_keys_without_control() {
    assert!(
        SearchDialog::form_key_down(u16::from(b'F'), keyboard::Modifiers::empty(), true,)
            .is_empty()
    );
}

#[test]
fn control_key_clears_preview_copy_and_paste_shortcuts() {
    assert_eq!(
        SearchDialog::form_key_down(u16::from(b'A'), keyboard::Modifiers::CTRL, true),
        vec![
            SearchFormKeyAction::ClearPreviewShortcut(PreviewShortcut::Copy),
            SearchFormKeyAction::ClearPreviewShortcut(PreviewShortcut::Paste),
        ]
    );
}

#[test]
fn control_f_closes_search_and_restores_preview_focus() {
    assert_eq!(
        SearchDialog::form_key_down(u16::from(b'F'), keyboard::Modifiers::CTRL, true),
        vec![
            SearchFormKeyAction::ClearPreviewShortcut(PreviewShortcut::Copy),
            SearchFormKeyAction::ClearPreviewShortcut(PreviewShortcut::Paste),
            SearchFormKeyAction::ReleasePreviewFindButton,
            SearchFormKeyAction::DisablePreviewSearch,
            SearchFormKeyAction::HideSearchForm,
            SearchFormKeyAction::FocusPreview,
        ]
    );
}

#[test]
fn control_f_without_preview_form_still_closes_search_view() {
    assert_eq!(
        SearchDialog::form_key_down(u16::from(b'F'), keyboard::Modifiers::CTRL, false),
        vec![
            SearchFormKeyAction::DisablePreviewSearch,
            SearchFormKeyAction::HideSearchForm,
            SearchFormKeyAction::FocusPreview,
        ]
    );
}

#[test]
fn form_show_focuses_query_and_selects_all_text() {
    let mut dialog = SearchDialog {
        query: "needle".to_owned(),
        ..SearchDialog::default()
    };

    drop(dialog.form_show());

    assert!(dialog.query_focused);
    assert_eq!(dialog.query_selection, Some((0, 6)));
}

#[test]
fn non_enter_key_in_search_editor_is_a_noop() {
    let mut dialog = SearchDialog {
        query: "alpha".to_owned(),
        highlighted: Some(MatchLocation {
            page_index: 1,
            content_index: 0,
            match_offset: 0,
            horizontal: 30,
            vertical: 40,
        }),
        ..SearchDialog::default()
    };
    let before = dialog.clone();

    assert_eq!(dialog.find_key_down(u16::from(b'A'), &pages()), None);
    assert_eq!(dialog, before);
}

#[test]
fn clear_results_removes_headings_and_owned_match_records() {
    let mut dialog = SearchDialog {
        query: "alpha".to_owned(),
        ..SearchDialog::default()
    };
    dialog.set_find_all(true);
    assert_eq!(dialog.find(&pages()), SearchOutcome::AllMatches(3));
    assert_eq!(dialog.results.len(), 5);
    dialog.clear_results();
    assert!(dialog.results.is_empty());
    assert!(!dialog.groups_expanded);
}

#[test]
fn all_match_search_groups_matches_by_page_and_repeated_request_is_noop() {
    let mut dialog = SearchDialog {
        query: "alpha".to_owned(),
        ..SearchDialog::default()
    };
    dialog.set_find_all(true);
    assert_eq!(dialog.find(&pages()), SearchOutcome::AllMatches(3));
    assert!(dialog.groups_expanded);
    assert_eq!(dialog.find(&pages()), SearchOutcome::RepeatedAllMatchNoOp);
    assert_eq!(dialog.results.len(), 5);
}

#[test]
fn case_option_controls_matching_and_single_search_advances() {
    let mut dialog = SearchDialog {
        query: "Alpha".to_owned(),
        case_sensitive: true,
        from_beginning: true,
        ..SearchDialog::default()
    };
    assert_eq!(
        dialog.find(&pages()),
        SearchOutcome::SingleMatch(MatchLocation {
            page_index: 0,
            content_index: 0,
            match_offset: 0,
            horizontal: 10,
            vertical: 20,
        })
    );
    dialog.from_beginning = false;
    dialog.case_sensitive = false;
    assert_eq!(
        dialog.find(&pages()),
        SearchOutcome::SingleMatch(MatchLocation {
            page_index: 0,
            content_index: 0,
            match_offset: 6,
            horizontal: 10,
            vertical: 20,
        })
    );
}

#[test]
fn result_activation_handles_heading_match_and_null_nodes() {
    let mut dialog = SearchDialog {
        query: "alpha".to_owned(),
        ..SearchDialog::default()
    };
    dialog.set_find_all(true);
    assert_eq!(dialog.find(&pages()), SearchOutcome::AllMatches(3));
    assert_eq!(dialog.activate_result(Some(0)), Navigation::Page(0));
    assert!(matches!(
        dialog.activate_result(Some(1)),
        Navigation::Match(MatchLocation { page_index: 0, .. })
    ));
    assert_eq!(dialog.activate_result(None), Navigation::NoOp);
    assert_eq!(dialog.activate_result(Some(999)), Navigation::NoOp);
}

#[test]
fn missing_single_match_sets_not_found_while_empty_query_is_noop() {
    let mut dialog = SearchDialog {
        query: "missing".to_owned(),
        ..SearchDialog::default()
    };
    assert_eq!(dialog.find(&pages()), SearchOutcome::NotFound);
    assert!(dialog.not_found_visible);

    dialog.query.clear();
    assert_eq!(dialog.find(&pages()), SearchOutcome::EmptyQuery);
}
