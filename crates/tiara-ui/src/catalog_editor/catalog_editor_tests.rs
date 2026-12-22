use super::*;

fn catalog() -> SharedCatalogCollection {
    Rc::new(RefCell::new(CatalogCollection::new(
        vec![CatalogEntry {
            type_name: "Common".to_owned(),
            model_name: "Model A".to_owned(),
            grid_state: 3,
        }],
        CatalogData {
            models: vec![
                CatalogModel::new(
                    "Model A",
                    ["Resistance", "Tolerance"],
                    [
                        CatalogType::new("Common", ["10k", "5%"]),
                        CatalogType::new("A-only", ["20k", "1%"]),
                    ],
                ),
                CatalogModel::new(
                    "Model B",
                    ["Resistance", "Power"],
                    [
                        CatalogType::new("Common", ["30k", "0.5W"]),
                        CatalogType::new("B-only", ["40k", "1W"]),
                    ],
                )
                .with_parameter_kinds([CatalogParameterKind::Text, CatalogParameterKind::Derived]),
                CatalogModel::new(
                    "A model name longer than sixteen bytes",
                    ["Value"],
                    [CatalogType::new(
                        "A type name longer than twenty bytes",
                        ["value"],
                    )],
                ),
            ],
            help_context: 412,
        },
    )))
}

#[test]
fn constructor_keeps_the_caller_collection_and_builds_working_lists() {
    let collection = catalog();
    let window = Window::new(Rc::clone(&collection), 0, EditMode::Normal);

    assert!(Rc::ptr_eq(&window.collection, &collection));
    assert!(Rc::ptr_eq(&window.catalog_data, &collection.borrow().data));
    assert_eq!(window.model_names.len(), 3);
    assert_eq!(window.parameter_names, ["Resistance", "Tolerance"]);
    assert_eq!(window.selected_model_index(), 0);
    assert_eq!(window.selected_type_index(), 0);
}

#[test]
fn model_change_preserves_type_text_and_rebuilds_parameters() {
    let mut window = Window::new(catalog(), 0, EditMode::Normal);

    window.select_model(1);

    assert_eq!(window.selected_model_index(), 1);
    assert_eq!(window.selected_type_index(), 0);
    assert_eq!(window.parameter_names, ["Resistance", "Power"]);
    assert_eq!(window.parameter_rows[1].value, "0.5W");
    assert_eq!(window.parameter_rows[1].kind, CatalogParameterKind::Derived);
    assert!(window.timer_enabled());
}

#[test]
fn model_change_falls_back_to_first_type_and_restarts_even_when_repeated() {
    let mut window = Window::new(catalog(), 0, EditMode::Normal);
    window.selected_type_index = 1;
    window.staged_type_index = 1;

    window.select_model(1);
    assert_eq!(window.selected_type_index(), 0);
    let first_generation = window.timer_generation();
    window.select_model(1);

    assert_eq!(window.selected_type_index(), 1);
    assert!(window.timer_generation() > first_generation);
}

#[test]
fn selected_type_refresh_stages_index_and_updates_grid_without_committing() {
    let collection = catalog();
    let mut window = Window::new(Rc::clone(&collection), 0, EditMode::Normal);
    window.selected_type_index = 1;

    window.refresh_selected_type();

    assert_eq!(window.staged_type_index(), 1);
    assert_eq!(window.parameter_rows[0].value, "20k");
    assert_eq!(window.position_label(), "00002/00002");
    assert_eq!(collection.borrow().entries[0].type_name, "Common");
}

#[test]
fn type_click_restarts_the_generation_and_stale_ticks_do_nothing() {
    let mut window = Window::new(catalog(), 0, EditMode::Normal);
    window.restart_type_refresh();
    let stale_generation = window.timer_generation();
    window.selected_type_index = 1;
    window.restart_type_refresh();

    window.run_deferred_type_refresh(stale_generation);

    assert_eq!(window.staged_type_index(), 0);
    assert!(window.timer_enabled());
}

#[test]
fn timer_tick_is_one_shot_and_refreshes_the_latest_selection() {
    let mut window = Window::new(catalog(), 0, EditMode::Normal);
    window.selected_type_index = 1;
    window.restart_type_refresh();
    let generation = window.timer_generation();

    window.run_deferred_type_refresh(generation);

    assert!(!window.timer_enabled());
    assert_eq!(window.staged_type_index(), 1);
    assert_eq!(window.parameter_rows[0].value, "20k");
}

#[test]
fn type_key_prefix_selects_without_refreshing_and_resets_after_pause() {
    let mut window = Window::new(catalog(), 0, EditMode::Normal);

    assert!(window.handle_type_key_press(TypeListKey::Character('a'), Duration::from_millis(100),));
    assert_eq!(window.selected_type_index(), 1);
    assert_eq!(window.staged_type_index(), 0);
    assert_eq!(window.type_search_text(), "a");

    assert!(
        window.handle_type_key_press(TypeListKey::Character('c'), Duration::from_millis(2_100),)
    );
    assert_eq!(window.selected_type_index(), 1);
    assert_eq!(window.type_search_text(), "ac");

    assert!(
        window.handle_type_key_press(TypeListKey::Character('c'), Duration::from_millis(2_101),)
    );
    assert_eq!(window.type_search_text(), "acc");

    assert!(
        window.handle_type_key_press(TypeListKey::Character('c'), Duration::from_millis(4_102),)
    );
    assert_eq!(window.selected_type_index(), 0);
    assert_eq!(window.type_search_text(), "c");

    assert!(!window.handle_type_key_press(TypeListKey::Backspace, Duration::from_millis(4_103),));
    assert_eq!(window.type_search_text(), "");
}

#[test]
fn show_applies_normal_and_alternate_layout_rules() {
    let normal = Window::new(catalog(), 0, EditMode::Normal);
    assert!(normal.standard_selectors_visible());
    assert!(!normal.grid_validation_highlight_enabled());

    let alternate = Window::new(catalog(), 0, EditMode::Alternate);
    assert!(!alternate.standard_selectors_visible());
    assert!(!alternate.grid_validation_highlight_enabled());
}

#[test]
fn help_message_returns_the_catalog_context_to_the_host() {
    let mut window = Window::new(catalog(), 0, EditMode::Normal);

    assert_eq!(window.request_help(), HelpRequest { context: 412 });
    let _task = window.update(Message::HelpPressed);
    assert_eq!(
        window.last_help_request(),
        Some(HelpRequest { context: 412 })
    );
}

#[test]
fn validation_failure_writes_nothing_and_vetoes_one_close() {
    let collection = catalog();
    let original_entry = collection.borrow().entries[0].clone();
    let mut window = Window::new(Rc::clone(&collection), 0, EditMode::Normal);
    window.grid_commit_status = GridCommitStatus::Invalid;

    assert_eq!(window.accept(), AcceptOutcome::ValidationFailed);
    assert_eq!(collection.borrow().entries[0], original_entry);
    assert!(!window.can_close_after_validation());
    assert!(window.can_close_after_validation());
}

#[test]
fn accepted_commit_uses_staged_type_and_invalidates_changed_identity() {
    let collection = catalog();
    let mut window = Window::new(Rc::clone(&collection), 0, EditMode::Normal);
    window.selected_type_index = 1;
    window.set_grid_state(9);

    let outcome = window.accept();

    assert_eq!(
        outcome,
        AcceptOutcome::Committed {
            catalog_identity_changed: false,
        }
    );
    assert_eq!(collection.borrow().entries[0].type_name, "Common");
    assert_eq!(collection.borrow().entries[0].grid_state, 9);
    assert!(collection.borrow().manager_invalidations.is_empty());

    window.refresh_selected_type();
    let outcome = window.accept();
    assert_eq!(
        outcome,
        AcceptOutcome::Committed {
            catalog_identity_changed: true,
        }
    );
    assert_eq!(collection.borrow().entries[0].type_name, "A-only");
    assert_eq!(collection.borrow().derived_identity_revision, 1);
    assert_eq!(
        collection.borrow().manager_invalidations,
        [ManagerInvalidation {
            one_based_entry_index: 1,
        }]
    );
}

#[test]
fn accepted_commit_copies_parameter_edits_to_the_caller_catalog_data() {
    let collection = catalog();
    let mut window = Window::new(Rc::clone(&collection), 0, EditMode::Normal);
    window.parameter_rows[0].value = "22k".to_owned();

    assert_eq!(
        collection.borrow().data.models[0].types[0].parameter_values[0],
        "10k"
    );
    let _outcome = window.accept();
    assert_eq!(
        collection.borrow().data.models[0].types[0].parameter_values[0],
        "22k"
    );
    assert_eq!(
        collection.borrow().data().models[0].types[0].parameter_values[0],
        "22k"
    );
}

#[test]
fn accepted_strings_are_bounded_by_utf8_bytes() {
    let collection = catalog();
    let mut window = Window::new(Rc::clone(&collection), 0, EditMode::Normal);
    window.select_model(2);
    window.refresh_selected_type();

    let _outcome = window.accept();
    let collection_ref = collection.borrow();
    let entry = &collection_ref.entries[0];

    assert!(entry.type_name.len() <= 20);
    assert!(entry.model_name.len() <= 16);
    assert_eq!(entry.type_name, "A type name longer t");
    assert_eq!(entry.model_name, "A model name lon");
}

#[test]
fn alternate_mode_never_copies_the_normal_catalog_fields() {
    let collection = catalog();
    let original_entry = collection.borrow().entries[0].clone();
    let mut window = Window::new(Rc::clone(&collection), 0, EditMode::Alternate);

    assert_eq!(window.accept(), AcceptOutcome::AlternateEditorRejected);
    window.grid_commit_status = GridCommitStatus::AlternateCommitted;
    assert_eq!(window.accept(), AcceptOutcome::AlternateEditorCommitted);
    assert_eq!(collection.borrow().entries[0], original_entry);
}

#[test]
fn alternate_close_returns_catalog_field_count_and_bracketed_unit() {
    let mut window = Window::new(catalog(), 0, EditMode::Alternate);
    window.parameter_rows[1].name = "Tolerance [percent]".to_owned();

    assert_eq!(window.close(), None);
    window.grid_commit_status = GridCommitStatus::AlternateCommitted;
    assert_eq!(
        window.close(),
        Some(AlternateCatalogMetadata {
            field_count: 3,
            unit: "percent".to_owned(),
        })
    );
    assert_eq!(
        window.last_alternate_metadata(),
        Some(&AlternateCatalogMetadata {
            field_count: 3,
            unit: "percent".to_owned(),
        })
    );

    let mut normal = Window::new(catalog(), 0, EditMode::Normal);
    normal.grid_commit_status = GridCommitStatus::AlternateCommitted;
    assert_eq!(normal.close(), None);
}

#[test]
fn iced_update_routes_accept_and_cancel_without_a_live_window() {
    let mut valid = Window::new(catalog(), 0, EditMode::Normal);
    let _task = valid.update(Message::AcceptPressed);
    assert_eq!(valid.dialog_result(), Some(DialogResult::Accepted));

    let mut invalid = Window::new(catalog(), 0, EditMode::Normal);
    let _task = invalid.update(Message::GridCommitStatusChanged(GridCommitStatus::Invalid));
    let _task = invalid.update(Message::AcceptPressed);
    assert_eq!(invalid.dialog_result(), None);
    assert_eq!(
        invalid.last_accept_outcome(),
        Some(AcceptOutcome::ValidationFailed)
    );

    let _task = invalid.update(Message::GridCommitStatusChanged(GridCommitStatus::Valid));
    let _task = invalid.update(Message::AcceptPressed);
    assert_eq!(invalid.dialog_result(), Some(DialogResult::Accepted));

    let _task = invalid.update(Message::CancelPressed);
    assert_eq!(invalid.dialog_result(), Some(DialogResult::Cancelled));
}

#[test]
fn iced_update_routes_selection_edit_key_timer_and_help_messages() {
    let mut window = Window::new(catalog(), 0, EditMode::Normal);

    drop(window.update(Message::ModelSelected("missing".to_owned())));
    assert_eq!(window.selected_model_index(), 0);
    drop(window.update(Message::ModelSelected("Model B".to_owned())));
    assert_eq!(window.selected_model_index(), 1);

    drop(window.update(Message::TypeSelected(1)));
    let generation = window.timer_generation();
    drop(window.update(Message::ParameterChanged {
        row: 0,
        value: "47k".to_owned(),
    }));
    assert_eq!(window.parameter_rows[0].value, "47k");

    drop(window.update(Message::TypeKeyPressed {
        key: TypeListKey::Escape,
        elapsed: Duration::from_secs(1),
    }));
    drop(window.update(Message::TypeRefreshElapsed(generation)));
    assert!(!window.timer_enabled());

    drop(window.update(Message::HelpPressed));
    assert_eq!(
        window.last_help_request(),
        Some(HelpRequest { context: 412 })
    );
}
