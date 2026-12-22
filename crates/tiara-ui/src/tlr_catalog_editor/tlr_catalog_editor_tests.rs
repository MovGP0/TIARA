use super::*;

fn entry(
    type_name: &str,
    model_name: &str,
    manufacturer: &str,
    supports_general_tolerance: bool,
) -> CatalogEntry {
    CatalogEntry {
        type_name: type_name.to_owned(),
        model_name: model_name.to_owned(),
        manufacturer: manufacturer.to_owned(),
        supports_general_tolerance,
        parameter_rows: vec![("Value".to_owned(), type_name.to_owned())],
        memo_lines: vec![format!("{type_name} line one"), "line two".to_owned()],
    }
}

fn window_at(now: Instant) -> Window {
    let inventory = CatalogInventory {
        entries: vec![
            entry("A", "Model 1", "Maker A", true),
            entry("B", "Model 1", "Maker B", true),
            entry("C", "Model 2", "Maker A", false),
        ],
    };
    Window::new_at(
        inventory,
        CatalogRecord {
            type_name: "A".to_owned(),
            model_name: "Model 1".to_owned(),
            ..CatalogRecord::default()
        },
        now,
    )
}

#[test]
fn library_and_model_selection_rebuild_types_and_control_availability() {
    let now = Instant::now();
    let mut window = window_at(now);

    assert_eq!(window.type_items, ["A", "B"]);
    assert!(window.tolerance_enabled());
    window.select_library_at(CatalogLibrary::Manufacturer("Maker A".to_owned()), now);
    assert_eq!(window.type_items, ["A", "C"]);
    assert!(!window.model_enabled());
    assert!(!window.tolerance_enabled());

    window.select_library_at(CatalogLibrary::Tina, now);
    window.select_model_at("Model 2", now);
    assert_eq!(window.type_items, ["C"]);
    assert_eq!(window.selected_type.as_deref(), Some("C"));
    assert!(!window.general_tolerance_supported());
}

#[test]
fn repeated_type_click_restarts_the_two_hundred_millisecond_delay() {
    let start = Instant::now();
    let mut window = window_at(start);

    window.select_type_at("B", start + Duration::from_millis(100));
    assert!(!window.timer_tick(start + Duration::from_millis(250)));
    assert!(window.parameter_rows.is_empty());
    assert!(window.timer_tick(start + Duration::from_millis(300)));
    assert_eq!(
        window.parameter_rows,
        [("Value".to_owned(), "B".to_owned())]
    );
    assert_eq!(window.count_label, "2/2");
}

#[test]
fn tolerance_layout_changes_once_for_each_required_column_count() {
    let mut window = window_at(Instant::now());

    assert_eq!(
        window.select_tolerance_model(ToleranceModel::General),
        LayoutChange::SwitchedToGeneral
    );
    let expanded_height = window.form_height;
    assert_eq!(window.parameter_column_count, GENERAL_COLUMN_COUNT);
    assert_eq!(
        window.select_tolerance_model(ToleranceModel::General),
        LayoutChange::None
    );
    assert!((window.form_height - expanded_height).abs() < f32::EPSILON);
    assert_eq!(
        window.select_tolerance_model(ToleranceModel::None),
        LayoutChange::SwitchedToNone
    );
    assert!(window.general_tolerance_fields.is_none());
}

#[test]
fn failed_grid_commit_preserves_record_and_blocks_only_one_close_attempt() {
    let mut window = window_at(Instant::now());
    let original = window.record.clone();

    assert_eq!(window.accept(false), AcceptOutcome::Blocked);
    assert_eq!(window.record, original);
    assert!(!window.close_query());
    assert!(window.close_query());
}

#[test]
fn successful_manufacturer_save_copies_memo_and_refreshes_changed_identity() {
    let now = Instant::now();
    let mut window = window_at(now);
    window.select_library_at(CatalogLibrary::Manufacturer("Maker A".to_owned()), now);
    window.select_type_at("C", now);
    assert!(window.timer_tick(now + TYPE_REFRESH_DELAY));
    window.option_flags = [true, false];

    assert_eq!(
        window.accept(true),
        AcceptOutcome::Saved {
            collection_refreshed: true
        }
    );
    assert_eq!(window.record.type_name, "C");
    assert_eq!(window.record.model_name, "Model 2");
    assert_eq!(window.record.option_flags, [true, false]);
    assert_eq!(
        window
            .record
            .manufacturer_parameters
            .as_ref()
            .and_then(|parameters| parameters.library_filter.as_deref()),
        Some("Maker A")
    );
    assert_eq!(
        window
            .record
            .manufacturer_parameters
            .as_ref()
            .map(|parameters| parameters.memo_lines.as_slice()),
        Some(["C line one".to_owned(), "line two".to_owned()].as_slice())
    );
}

#[test]
fn external_editor_accepts_only_a_successful_active_cell_commit() {
    let mut window = window_at(Instant::now());
    window.set_mode(CatalogEditorMode::ExternalGridEdit);

    assert_eq!(window.accept(false), AcceptOutcome::Blocked);
    assert_eq!(window.accept(true), AcceptOutcome::ExternalAccepted);
    assert!(window.modal_accepted());
}

#[test]
fn memo_click_updates_one_based_line_and_column_without_changing_text() {
    let mut window = window_at(Instant::now());
    window.memo_text = "first\nsecond".to_owned();
    let original = window.memo_text.clone();

    window.memo_clicked(9);

    assert_eq!(window.cursor_position, (2, 4));
    assert_eq!(window.memo_text, original);
}

#[test]
fn create_restores_record_selection_and_schedules_detail_refresh() {
    let now = Instant::now();
    let window = window_at(now);

    assert_eq!(window.selected_library, CatalogLibrary::Tina);
    assert_eq!(window.selected_model.as_deref(), Some("Model 1"));
    assert_eq!(window.selected_type.as_deref(), Some("A"));
    assert_eq!(window.timer.deadline, Some(now + TYPE_REFRESH_DELAY));
}

#[test]
fn show_read_only_forces_none_and_ignores_editor_messages() {
    let mut window = window_at(Instant::now());
    assert_eq!(
        window.select_tolerance_model(ToleranceModel::General),
        LayoutChange::SwitchedToGeneral
    );
    let memo = window.memo_text.clone();

    window.show(EditorAccess::ReadOnly);
    window.update(Message::MemoChanged("changed".to_owned()));
    window.update(Message::Accept);

    assert_eq!(window.access(), EditorAccess::ReadOnly);
    assert_eq!(window.tolerance_model, ToleranceModel::None);
    assert_eq!(window.memo_text, memo);
    assert!(!window.modal_accepted());
}

#[test]
fn update_routes_every_message_category() {
    let mut window = window_at(Instant::now());

    window.update(Message::LibrarySelected(CatalogLibrary::Manufacturer(
        "Maker A".to_owned(),
    )));
    window.update(Message::LibrarySelected(CatalogLibrary::Tina));
    window.update(Message::ModelSelected("Model 1".to_owned()));
    window.update(Message::TypeSelected("B".to_owned()));
    window.update(Message::ToleranceModelSelected(ToleranceModel::General));
    window.update(Message::OptionChanged(0, true));
    window.update(Message::OptionChanged(usize::MAX, true));
    window.update(Message::MemoChanged("first\nsecond".to_owned()));
    window.update(Message::MemoClicked(9));
    window.update(Message::PageSelected(CatalogPage::Memo));
    window.update(Message::TimerTick(
        Instant::now() + TYPE_REFRESH_DELAY + Duration::from_secs(1),
    ));
    window.update(Message::Accept);

    assert_eq!(window.selected_library, CatalogLibrary::Tina);
    assert_eq!(window.selected_model.as_deref(), Some("Model 1"));
    assert_eq!(window.selected_type.as_deref(), Some("B"));
    assert_eq!(window.tolerance_model, ToleranceModel::General);
    assert_eq!(window.option_flags, [true, false]);
    assert_eq!(window.cursor_position, (2, 4));
    assert_eq!(window.active_page(), CatalogPage::Memo);
    assert!(window.timer.deadline.is_none());
    assert!(window.modal_accepted());
}

#[test]
fn view_builds_parameter_and_memo_pages() {
    let mut window = window_at(Instant::now());

    let _: Element<'_, Message> = window.view();
    window.update(Message::PageSelected(CatalogPage::Memo));
    let _: Element<'_, Message> = window.view();
}

#[test]
fn type_key_press_selects_prefix_resets_after_timeout_and_clears_on_escape() {
    let start = Instant::now();
    let mut window = window_at(start);
    window.select_library_at(CatalogLibrary::Manufacturer("Maker A".to_owned()), start);

    assert_eq!(
        window.type_key_press('c', start + Duration::from_millis(10)),
        TypeKeyOutcome::Consumed
    );
    assert_eq!(window.selected_type.as_deref(), Some("C"));
    assert_eq!(
        window.type_key_press('a', start + Duration::from_millis(2_100)),
        TypeKeyOutcome::Consumed
    );
    assert_eq!(window.selected_type.as_deref(), Some("A"));
    assert_eq!(
        window.type_key_press('\u{1b}', start + Duration::from_millis(2_200)),
        TypeKeyOutcome::PassedThrough
    );
    assert!(window.type_search_buffer.is_empty());
}

#[derive(Default)]
struct Close {
    snapshots: Vec<CatalogCloseSnapshot>,
}

impl CatalogCloseAdapter for Close {
    fn persist_selection(&mut self, snapshot: CatalogCloseSnapshot) {
        self.snapshots.push(snapshot);
    }
}

#[test]
fn close_persists_only_synchronized_grid_selection() {
    let start = Instant::now();
    let mut window = window_at(start);
    assert!(window.timer_tick(start + TYPE_REFRESH_DELAY));
    window.set_parameter_selection(0, 1);
    let mut close = Close::default();

    window.close(CatalogCloseSession::Standard, &mut close);
    window.close(
        CatalogCloseSession::Synchronize {
            collection: CatalogCloseCollection::Primary,
            allow_catalog_insert: true,
        },
        &mut close,
    );

    assert_eq!(
        close.snapshots,
        [CatalogCloseSnapshot {
            collection: CatalogCloseCollection::Primary,
            row: 1,
            column: 2,
            selected_value: Some("Value".to_owned()),
            allow_catalog_insert: true,
        }]
    );
}

#[derive(Default)]
struct Help {
    resolved: Vec<String>,
    opened: Vec<(PathBuf, u32)>,
}

impl HelpAdapter for Help {
    fn resolve_localized_help(&mut self, form_resource: &str) -> PathBuf {
        self.resolved.push(form_resource.to_owned());
        PathBuf::from("TINA-DE.chm")
    }

    fn open_help(&mut self, file: PathBuf, context: u32) {
        self.opened.push((file, context));
    }
}

#[test]
fn help_is_handled_with_localized_catalog_context() {
    let window = window_at(Instant::now());
    let mut help = Help::default();

    assert_eq!(window.open_help(&mut help), HelpOutcome::Handled);
    assert_eq!(help.resolved, [FORM_RESOURCE]);
    assert_eq!(help.opened, [(PathBuf::from("TINA-DE.chm"), HELP_CONTEXT)]);
}

#[test]
fn memo_key_up_and_page_change_refresh_status_without_editing_text() {
    let mut window = window_at(Instant::now());
    window.memo_text = "first\nsecond".to_owned();

    window.memo_key_up(9);
    window.page_changed(CatalogPage::Memo);

    assert_eq!(window.cursor_position, (2, 4));
    assert_eq!(window.active_page(), CatalogPage::Memo);
    assert!((window.page_content_width() - PAGE_CONTENT_WIDTH).abs() < f32::EPSILON);
    assert_eq!(window.memo_text, "first\nsecond");
}
