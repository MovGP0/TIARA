use super::*;

mod rename_grid_tests {
    use super::*;

    fn grid(selected_row: usize) -> RenameGrid {
        RenameGrid {
            rows: vec![
                vec!["Old".to_owned(), "New".to_owned()],
                vec!["a".to_owned(), "A".to_owned()],
                vec!["b".to_owned(), "B".to_owned()],
                vec!["c".to_owned(), String::new()],
            ],
            indices: vec![10, 20, 30],
            selected_row,
        }
    }

    #[test]
    fn moving_down_carries_the_catalog_index_and_the_selection() {
        let mut model = grid(1);

        assert!(model.move_selected_row_down());

        assert_eq!(model.rows[1][0], "b");
        assert_eq!(model.rows[2][0], "a");
        assert_eq!(model.indices, [20, 10, 30]);
        assert_eq!(model.selected_row, 2);
    }

    #[test]
    fn the_last_filled_row_cannot_be_pushed_into_the_blank_tail() {
        let mut model = grid(2);

        assert!(!model.move_selected_row_down());

        assert_eq!(model.rows[2][0], "b");
        assert_eq!(model.indices, [10, 20, 30]);
        assert_eq!(model.selected_row, 2);
    }

    #[test]
    fn moving_up_carries_the_index_and_stops_at_the_first_data_row() {
        let mut model = grid(2);

        assert!(model.move_selected_row_up());
        assert_eq!(model.rows[1][0], "b");
        assert_eq!(model.indices, [20, 10, 30]);
        assert_eq!(model.selected_row, 1);

        assert!(!model.move_selected_row_up());
        assert_eq!(model.selected_row, 1);
    }

    #[test]
    fn the_header_row_never_moves() {
        let mut model = grid(0);

        assert!(!model.move_selected_row_down());
        assert!(!model.move_selected_row_up());
        assert_eq!(model.rows[0][0], "Old");
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum DirStep {
        Cell(usize, usize, String),
        Index(usize, usize),
        Visible(bool),
        Refresh,
        Repaint,
        Restore,
    }

    #[derive(Debug, Default)]
    struct DirHost {
        selection: Option<(usize, String)>,
        cell: (usize, usize),
        steps: Vec<DirStep>,
    }

    impl RenameDirectoryHost for DirHost {
        fn combo_selection(&mut self) -> Option<(usize, String)> {
            self.selection.clone()
        }

        fn current_cell(&mut self) -> (usize, usize) {
            self.cell
        }

        fn set_cell(&mut self, column: usize, row: usize, text: &str) {
            self.steps.push(DirStep::Cell(column, row, text.to_owned()));
        }

        fn set_row_index(&mut self, data_row: usize, index: usize) {
            self.steps.push(DirStep::Index(data_row, index));
        }

        fn set_combo_visible(&mut self, visible: bool) {
            self.steps.push(DirStep::Visible(visible));
        }

        fn repaint_grid(&mut self) {
            self.steps.push(DirStep::Repaint);
        }

        fn restore_selection(&mut self) {
            self.steps.push(DirStep::Restore);
        }

        fn refresh_rename_page(&mut self) {
            self.steps.push(DirStep::Refresh);
        }
    }

    fn dir_host() -> DirHost {
        DirHost {
            selection: Some((4, r"C:\Macros".to_owned())),
            cell: (1, 3),
            steps: Vec::new(),
        }
    }

    #[test]
    fn choosing_a_directory_commits_it_and_rebuilds_the_page() {
        let mut host = dir_host();

        assert!(rename_directory_changed(&mut host));

        assert_eq!(
            host.steps,
            [
                DirStep::Cell(1, 3, r"C:\Macros".to_owned()),
                DirStep::Index(2, 4),
                DirStep::Visible(false),
                DirStep::Refresh,
                DirStep::Repaint,
                DirStep::Restore,
            ]
        );
    }

    #[test]
    fn leaving_the_combo_commits_without_rebuilding_the_page() {
        let mut host = dir_host();

        assert!(rename_directory_exited(&mut host));

        assert!(!host.steps.contains(&DirStep::Refresh));
        assert!(host.steps.contains(&DirStep::Index(2, 4)));
    }

    #[test]
    fn the_source_page_shrinks_and_fixes_the_window_after_remembering_its_height() {
        let layout = page_layout(WizardPage::Source);

        assert_eq!(layout.form_height, Some(SOURCE_PAGE_HEIGHT));
        assert_eq!(layout.mode, Some(WindowMode::Fixed));
        assert!(layout.remembers_height);
        assert!(!layout.restores_height);
    }

    #[test]
    fn the_sub_circuit_page_restores_the_remembered_height_and_resizability() {
        let layout = page_layout(WizardPage::SubCircuit);

        assert_eq!(layout.form_height, None);
        assert!(layout.restores_height);
        assert_eq!(layout.mode, Some(WindowMode::Resizable));
    }

    #[test]
    fn the_shape_page_sizes_its_inner_control_as_well_as_the_form() {
        let layout = page_layout(WizardPage::Shape);

        assert_eq!(layout.inner_height, Some(SHAPE_INNER_HEIGHT));
        assert_eq!(layout.form_height, Some(SHAPE_PAGE_HEIGHT));
        assert!(layout.remembers_height);
    }

    #[test]
    fn the_pair_page_never_shrinks_an_enlarged_window_and_refreshes_the_preview() {
        let layout = page_layout(WizardPage::Pair);

        assert_eq!(layout.form_height, Some(PAIR_MINIMUM_HEIGHT));
        assert!(layout.restores_height);
        assert!(layout.refreshes_preview);
        assert_eq!(layout.mode, Some(WindowMode::Resizable));
    }

    #[test]
    fn an_unnamed_page_keeps_whatever_layout_it_had() {
        let layout = page_layout(WizardPage::Other);

        assert_eq!(layout.form_height, None);
        assert_eq!(layout.mode, None);
        assert!(!layout.remembers_height);
        assert!(!layout.restores_height);
        assert!(!layout.refreshes_preview);
    }

    #[derive(Debug, Default)]
    struct HdlHost {
        shown: Vec<u64>,
    }

    impl HdlOptionsHost for HdlHost {
        fn show_hdl_options(&mut self, staged: u64) {
            self.shown.push(staged);
        }
    }

    #[derive(Debug, Default)]
    struct LibraryHost {
        refreshes: usize,
        filter: Option<String>,
        cleared: usize,
    }

    impl ShapeFilterHost for LibraryHost {
        fn refresh_shape_filter(&mut self) {
            self.refreshes += 1;
        }

        fn pin_filter_selection(&mut self) -> Option<usize> {
            None
        }

        fn pin_filter_text(&mut self) -> String {
            String::new()
        }

        fn pin_filter_index_of(&mut self, _text: &str) -> Option<usize> {
            None
        }

        fn set_pin_filter_selection(&mut self, _index: Option<usize>) {}

        fn set_pin_filter_text(&mut self, _text: &str) {}
    }

    impl ShapeLibraryHost for LibraryHost {
        fn clear_library_filter(&mut self) {
            self.filter = None;
            self.cleared += 1;
        }

        fn set_library_filter(&mut self, library: &str) {
            self.filter = Some(library.to_owned());
        }
    }

    #[test]
    fn the_first_shape_library_entry_clears_the_filter_and_the_others_set_it() {
        let items = vec!["All".to_owned(), "Analog".to_owned(), "Logic".to_owned()];
        let mut host = LibraryHost::default();

        choose_shape_library(2, &items, &mut host);
        assert_eq!(host.filter.as_deref(), Some("Logic"));

        choose_shape_library(ALL_SHAPE_LIBRARIES_INDEX, &items, &mut host);
        assert_eq!(host.filter, None);

        choose_shape_library(99, &items, &mut host);
        assert_eq!(host.filter, None);

        assert_eq!(host.refreshes, 3);
    }

    #[test]
    fn choosing_an_existing_shape_disables_every_shape_control() {
        assert_eq!(shape_mode_control_states(true), [Some(false); 7]);
    }

    #[test]
    fn the_generated_shape_mode_leaves_the_last_three_controls_to_the_follow_up() {
        let states = shape_mode_control_states(false);

        assert_eq!(&states[..4], [Some(true); 4]);
        assert_eq!(&states[4..], [None, None, None]);
    }

    #[derive(Debug, Default)]
    struct RenameEditRecorder {
        refreshes: usize,
    }

    impl RenameEditHost for RenameEditRecorder {
        fn refresh_rename_page(&mut self) {
            self.refreshes += 1;
        }
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum SelectStep {
        Show(i32, i32, i32, i32),
        Selection(usize),
    }

    #[derive(Debug, Default)]
    struct SelectHost {
        indices: Vec<usize>,
        steps: Vec<SelectStep>,
    }

    impl RenameSelectionHost for SelectHost {
        fn cell_rect(&mut self, _column: usize, _row: usize) -> RenameCellRect {
            RenameCellRect {
                left: 30,
                top: 40,
                right: 130,
                bottom: 60,
            }
        }

        fn show_combo(&mut self, left: i32, top: i32, width: i32, height: i32) {
            self.steps.push(SelectStep::Show(left, top, width, height));
        }

        fn row_index(&mut self, data_row: usize) -> usize {
            self.indices.get(data_row).copied().unwrap_or(0)
        }

        fn set_combo_selection(&mut self, index: usize) {
            self.steps.push(SelectStep::Selection(index));
        }
    }

    #[test]
    fn the_directory_column_gets_the_combo_inset_by_one_pixel() {
        let mut host = SelectHost {
            indices: vec![7, 9],
            steps: Vec::new(),
        };

        assert!(select_rename_cell(RENAME_DIRECTORY_COLUMN, 2, &mut host));

        assert_eq!(
            host.steps,
            [SelectStep::Show(31, 41, 101, 21), SelectStep::Selection(9)]
        );
    }

    #[test]
    fn other_columns_still_restore_the_stored_index_without_the_combo() {
        let mut host = SelectHost {
            indices: vec![7, 9],
            steps: Vec::new(),
        };

        assert!(!select_rename_cell(1, 1, &mut host));

        assert_eq!(host.steps, [SelectStep::Selection(7)]);
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum BrowseStep {
        Adopt(String),
        Reset,
        Stage(String),
        Available(bool),
        Error(String),
        Refresh,
    }

    #[derive(Debug, Default)]
    struct BrowseHost {
        chosen: Option<String>,
        transfer: Option<Vec<String>>,
        accessible: Vec<String>,
        steps: Vec<BrowseStep>,
    }

    impl SourceBrowseHost for BrowseHost {
        fn choose_source_file(&mut self) -> Option<String> {
            self.chosen.clone()
        }

        fn adopt_source(&mut self, path: &str) {
            self.steps.push(BrowseStep::Adopt(path.to_owned()));
        }

        fn reset_source_dependent_pages(&mut self) {
            self.steps.push(BrowseStep::Reset);
        }
    }

    impl WebSourceBrowseHost for BrowseHost {
        fn transfer_from_web(&mut self) -> Option<Vec<String>> {
            self.transfer.clone()
        }

        fn is_accessible_file(&mut self, path: &str) -> bool {
            self.accessible.iter().any(|known| known == path)
        }

        fn stage_source(&mut self, path: &str) {
            self.steps.push(BrowseStep::Stage(path.to_owned()));
        }

        fn set_source_available(&mut self, available: bool) {
            self.steps.push(BrowseStep::Available(available));
        }

        fn show_error(&mut self, message: &str) {
            self.steps.push(BrowseStep::Error(message.to_owned()));
        }

        fn refresh_wizard_state(&mut self) {
            self.steps.push(BrowseStep::Refresh);
        }
    }

    #[test]
    fn an_accepted_source_file_is_adopted_and_resets_the_downstream_pages() {
        let mut host = BrowseHost {
            chosen: Some("amp.tsc".to_owned()),
            ..BrowseHost::default()
        };

        assert_eq!(browse_for_source(&mut host), Some("amp.tsc".to_owned()));

        assert_eq!(
            host.steps,
            [BrowseStep::Adopt("amp.tsc".to_owned()), BrowseStep::Reset]
        );
    }

    #[test]
    fn cancelling_the_source_dialog_changes_nothing() {
        let mut host = BrowseHost::default();

        assert_eq!(browse_for_source(&mut host), None);

        assert!(host.steps.is_empty());
    }

    #[test]
    fn a_web_transfer_ends_on_the_last_path_it_returned() {
        let mut host = BrowseHost {
            transfer: Some(vec!["good.tsc".to_owned(), "missing.tsc".to_owned()]),
            accessible: vec!["good.tsc".to_owned()],
            ..BrowseHost::default()
        };

        assert!(!browse_for_web_source(&mut host));

        assert_eq!(
            host.steps,
            [
                BrowseStep::Reset,
                BrowseStep::Stage("good.tsc".to_owned()),
                BrowseStep::Available(true),
                BrowseStep::Stage("missing.tsc".to_owned()),
                BrowseStep::Available(false),
                BrowseStep::Error(LIBRARY_LOAD_ERROR.to_owned()),
                BrowseStep::Refresh,
            ]
        );
    }

    #[test]
    fn a_web_transfer_that_was_not_accepted_only_refreshes_the_wizard() {
        let mut host = BrowseHost::default();

        assert!(!browse_for_web_source(&mut host));

        assert_eq!(host.steps, [BrowseStep::Refresh]);
    }

    #[test]
    fn a_web_transfer_that_returned_nothing_still_reports_the_error() {
        let mut host = BrowseHost {
            transfer: Some(Vec::new()),
            ..BrowseHost::default()
        };

        assert!(!browse_for_web_source(&mut host));

        assert!(
            host.steps
                .contains(&BrowseStep::Error(LIBRARY_LOAD_ERROR.to_owned()))
        );
    }

    #[test]
    fn editing_a_rename_cell_only_rebuilds_the_page() {
        let mut host = RenameEditRecorder::default();

        rename_cell_edited(&mut host);
        rename_cell_edited(&mut host);

        assert_eq!(host.refreshes, 2);
    }

    #[test]
    fn the_hdl_options_button_passes_the_staged_value_and_reads_nothing_back() {
        let mut host = HdlHost::default();

        open_hdl_options(42, &mut host);

        assert_eq!(host.shown, [42]);
    }

    #[test]
    fn a_combo_without_a_selection_commits_nothing() {
        let mut host = DirHost {
            cell: (1, 3),
            ..DirHost::default()
        };

        assert!(!rename_directory_changed(&mut host));

        assert_eq!(host.steps, [DirStep::Repaint, DirStep::Restore]);
    }
}

mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct Host {
        steps: Vec<&'static str>,
    }

    impl MacroWizardTeardownHost for Host {
        fn restore_preview_parent(&mut self) {
            self.steps.push("reparent");
        }

        fn release_private_objects(&mut self) {
            self.steps.push("release");
        }
    }

    #[test]
    fn destroy_reparents_the_preview_before_releasing_anything() {
        let mut host = Host::default();

        destroy_macro_wizard(&mut host);

        assert_eq!(host.steps, ["reparent", "release"]);
    }

    #[derive(Debug, Default)]
    struct CancelHost {
        may_close: bool,
        selected_first: usize,
    }

    impl MacroWizardCancelHost for CancelHost {
        fn may_close(&mut self) -> bool {
            self.may_close
        }

        fn select_first_page(&mut self) {
            self.selected_first += 1;
        }
    }

    #[test]
    fn cancel_returns_to_the_first_page_only_once_the_close_check_agrees() {
        let mut refused = CancelHost::default();
        assert!(!cancel_macro_wizard(&mut refused));
        assert_eq!(refused.selected_first, 0);

        let mut allowed = CancelHost {
            may_close: true,
            selected_first: 0,
        };
        assert!(cancel_macro_wizard(&mut allowed));
        assert_eq!(allowed.selected_first, 1);
    }

    #[derive(Debug, Default)]
    struct HelpHost {
        resolved: Vec<PathBuf>,
        shown: Vec<(u32, PathBuf)>,
    }

    impl MacroWizardHelpHost for HelpHost {
        fn resolve_localized_help(&mut self, base_path: &Path) -> PathBuf {
            self.resolved.push(base_path.to_path_buf());
            base_path.with_extension("de.chm")
        }

        fn show_help_context(&mut self, context: u32, help_file: &Path) {
            self.shown.push((context, help_file.to_path_buf()));
        }
    }

    #[test]
    fn help_resolves_the_localized_file_and_shows_the_fixed_context() {
        let mut host = HelpHost::default();

        let resolved = open_macro_wizard_help(Path::new(r"C:\TINA\HELP"), &mut host);

        assert_eq!(host.resolved, [Path::new(r"C:\TINA\HELP").join(HELP_FILE)]);
        assert_eq!(host.shown, [(HELP_CONTEXT, resolved)]);
    }

    #[derive(Debug, Default)]
    struct FilterHost {
        refreshes: usize,
        selection: Option<usize>,
        text: String,
        entries: Vec<String>,
        selections: Vec<Option<usize>>,
        texts: Vec<String>,
        enabled: usize,
    }

    impl ShapeFilterHost for FilterHost {
        fn refresh_shape_filter(&mut self) {
            self.refreshes += 1;
        }

        fn pin_filter_selection(&mut self) -> Option<usize> {
            self.selection
        }

        fn pin_filter_text(&mut self) -> String {
            self.text.clone()
        }

        fn pin_filter_index_of(&mut self, text: &str) -> Option<usize> {
            self.entries.iter().position(|entry| entry == text)
        }

        fn set_pin_filter_selection(&mut self, index: Option<usize>) {
            self.selection = index;
            self.selections.push(index);
        }

        fn set_pin_filter_text(&mut self, text: &str) {
            self.text = text.to_owned();
            self.texts.push(text.to_owned());
        }
    }

    impl ShapeSourceHost for FilterHost {
        fn enable_shape_controls(&mut self) {
            self.enabled += 1;
        }
    }

    #[test]
    fn the_search_edit_and_type_combo_only_rebuild_the_shape_filter() {
        let mut host = FilterHost::default();

        refresh_shape_filter(&mut host);
        refresh_shape_filter(&mut host);

        assert_eq!(host.refreshes, 2);
        assert!(host.selections.is_empty());
    }

    #[test]
    fn an_edited_pin_filter_entry_drops_its_stale_selection() {
        let mut edited = FilterHost {
            selection: Some(1),
            text: "12 pins".to_owned(),
            entries: vec!["2".to_owned(), "4".to_owned()],
            ..FilterHost::default()
        };
        assert!(pin_filter_changed(&mut edited));
        assert_eq!(edited.selections, [None]);
        assert_eq!(edited.texts, ["12 pins".to_owned()]);
        assert_eq!(edited.refreshes, 1);

        let mut listed = FilterHost {
            selection: Some(1),
            text: "4".to_owned(),
            entries: vec!["2".to_owned(), "4".to_owned()],
            ..FilterHost::default()
        };
        assert!(!pin_filter_changed(&mut listed));
        assert!(listed.selections.is_empty());
        assert_eq!(listed.refreshes, 1);
    }

    #[test]
    fn enter_on_an_empty_pin_filter_restores_the_first_entry() {
        let mut empty = FilterHost {
            text: "   ".to_owned(),
            ..FilterHost::default()
        };
        assert!(pin_filter_key_pressed('\r', &mut empty));
        assert_eq!(empty.selections, [Some(0)]);

        let mut filled = FilterHost {
            text: "4".to_owned(),
            ..FilterHost::default()
        };
        assert!(!pin_filter_key_pressed('\r', &mut filled));
        assert!(filled.selections.is_empty());

        let mut other_key = FilterHost {
            text: String::new(),
            ..FilterHost::default()
        };
        assert!(!pin_filter_key_pressed('a', &mut other_key));
        assert!(other_key.selections.is_empty());
    }

    #[test]
    fn the_shape_source_click_always_re_enables_but_only_a_real_click_rebuilds() {
        let mut host = FilterHost::default();

        assert!(shape_source_clicked(true, &mut host));
        assert!(!shape_source_clicked(false, &mut host));

        assert_eq!(host.enabled, 2);
        assert_eq!(host.refreshes, 1);
    }

    #[test]
    fn the_generate_vhdl_click_is_a_proven_no_op() {
        generate_vhdl_clicked();
    }

    #[derive(Debug, Default)]
    struct SourceHost {
        steps: Vec<String>,
        text: String,
        accessible: Vec<String>,
    }

    impl MacroWizardStateHost for SourceHost {
        fn refresh_wizard_state(&mut self) {
            self.steps.push("state".to_owned());
        }
    }

    impl MacroSourceHost for SourceHost {
        fn apply_source_mode(&mut self) {
            self.steps.push("mode".to_owned());
        }

        fn source_text(&mut self) -> String {
            self.text.clone()
        }

        fn is_accessible_file(&mut self, path: &str) -> bool {
            self.accessible.iter().any(|known| known == path)
        }

        fn expand_path(&mut self, path: &str) -> String {
            format!(r"C:\Full\{path}")
        }

        fn adopt_source(&mut self, path: &str) {
            self.steps.push(format!("adopt:{path}"));
        }
    }

    #[test]
    fn typing_a_source_path_reapplies_the_mode_then_the_wizard_state() {
        let mut host = SourceHost::default();

        source_text_changed(&mut host);

        assert_eq!(host.steps, ["mode".to_owned(), "state".to_owned()]);
    }

    #[test]
    fn enter_adopts_only_a_path_that_already_resolves() {
        let mut resolving = SourceHost {
            text: "amp.tsc".to_owned(),
            accessible: vec!["amp.tsc".to_owned()],
            ..SourceHost::default()
        };
        assert_eq!(
            source_key_pressed('\r', &mut resolving),
            Some(r"C:\Full\amp.tsc".to_owned())
        );
        assert_eq!(resolving.steps, [r"adopt:C:\Full\amp.tsc".to_owned()]);

        let mut missing = SourceHost {
            text: "gone.tsc".to_owned(),
            ..SourceHost::default()
        };
        assert_eq!(source_key_pressed('\r', &mut missing), None);
        assert!(missing.steps.is_empty());

        let mut other_key = SourceHost {
            text: "amp.tsc".to_owned(),
            accessible: vec!["amp.tsc".to_owned()],
            ..SourceHost::default()
        };
        assert_eq!(source_key_pressed('a', &mut other_key), None);
        assert!(other_key.steps.is_empty());
    }
}

mod device_selection_tests {
    use super::*;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Step {
        States,
        Notify,
    }

    #[derive(Debug, Default)]
    struct Devices {
        steps: Vec<Step>,
    }

    impl DeviceSelectionHost for Devices {
        fn update_control_states(&mut self) {
            self.steps.push(Step::States);
        }

        fn notify_device_combo(&mut self) {
            self.steps.push(Step::Notify);
        }
    }

    #[test]
    fn choosing_a_device_refreshes_the_controls_before_notifying_the_combo() {
        let mut host = Devices::default();

        device_selection_changed(&mut host);

        assert_eq!(host.steps, [Step::States, Step::Notify]);
    }
}

mod macro_wizard_navigation_tests {
    use super::*;

    #[test]
    fn the_pages_step_back_in_the_recovered_order() {
        assert_eq!(page_before(WizardPage::Rename), Some(WizardPage::Pair));
        assert_eq!(page_before(WizardPage::Pair), Some(WizardPage::Shape));
        assert_eq!(page_before(WizardPage::Shape), Some(WizardPage::SubCircuit));
        assert_eq!(
            page_before(WizardPage::SubCircuit),
            Some(WizardPage::Source)
        );
    }

    #[test]
    fn the_first_page_has_nothing_before_it() {
        assert_eq!(page_before(WizardPage::Source), None);
        assert_eq!(page_before(WizardPage::Other), None);
    }

    #[derive(Debug)]
    struct Wizard {
        page: WizardPage,
        skipped: Vec<WizardPage>,
        shown: Vec<WizardPage>,
        refreshes: usize,
        forward_flag: bool,
    }

    impl Wizard {
        fn on(page: WizardPage) -> Self {
            Self {
                page,
                skipped: Vec::new(),
                shown: Vec::new(),
                refreshes: 0,
                forward_flag: true,
            }
        }
    }

    impl BackNavigationHost for Wizard {
        fn active_page(&mut self) -> WizardPage {
            self.page
        }

        fn show_page(&mut self, page: WizardPage) {
            self.page = page;
            self.shown.push(page);
        }

        fn page_is_skipped(&mut self, page: WizardPage) -> bool {
            self.skipped.contains(&page)
        }

        fn refresh_page(&mut self) {
            self.refreshes += 1;
        }

        fn refresh_buttons(&mut self) {
            self.refreshes += 1;
        }

        fn clear_forward_flag(&mut self) {
            self.forward_flag = false;
        }
    }

    #[test]
    fn back_steps_one_page_when_nothing_is_skipped() {
        let mut host = Wizard::on(WizardPage::Shape);

        assert_eq!(step_back(&mut host), WizardPage::SubCircuit);
        assert_eq!(host.shown, [WizardPage::SubCircuit]);
    }

    #[test]
    fn back_steps_over_a_page_that_does_not_apply() {
        let mut host = Wizard {
            skipped: vec![WizardPage::Pair, WizardPage::Shape],
            ..Wizard::on(WizardPage::Rename)
        };

        assert_eq!(step_back(&mut host), WizardPage::SubCircuit);
        assert_eq!(
            host.shown,
            [WizardPage::Pair, WizardPage::Shape, WizardPage::SubCircuit]
        );
    }

    #[test]
    fn skipping_several_pages_refreshes_only_the_one_finally_shown() {
        let mut host = Wizard {
            skipped: vec![WizardPage::Pair, WizardPage::Shape],
            ..Wizard::on(WizardPage::Rename)
        };

        step_back(&mut host);

        // One page refresh and one button refresh, however many hops.
        assert_eq!(host.refreshes, 2);
    }

    #[test]
    fn back_from_the_first_page_stays_there() {
        let mut host = Wizard::on(WizardPage::Source);

        assert_eq!(step_back(&mut host), WizardPage::Source);
        assert!(host.shown.is_empty());
    }

    #[test]
    fn a_skipped_first_page_still_ends_the_walk() {
        let mut host = Wizard {
            skipped: vec![WizardPage::Source, WizardPage::SubCircuit],
            ..Wizard::on(WizardPage::Shape)
        };

        assert_eq!(step_back(&mut host), WizardPage::Source);
    }

    #[test]
    fn stepping_back_clears_the_forward_flag() {
        let mut host = Wizard::on(WizardPage::Shape);
        step_back(&mut host);

        assert!(!host.forward_flag);
    }
}

mod macro_wizard_source_tests {
    use super::*;

    #[test]
    fn the_source_kinds_come_from_their_recovered_codes() {
        assert_eq!(SourceKind::from_code(1), SourceKind::First);
        assert_eq!(SourceKind::from_code(2), SourceKind::Second);
        assert_eq!(SourceKind::from_code(3), SourceKind::Third);
        assert_eq!(SourceKind::from_code(0), SourceKind::Other);
        assert_eq!(SourceKind::from_code(9), SourceKind::Other);
    }

    #[test]
    fn only_the_second_kind_sets_the_flag_and_only_the_third_resolves_a_name() {
        assert!(SourceKind::Second.sets_flag());
        assert!(!SourceKind::First.sets_flag());
        assert!(!SourceKind::Third.sets_flag());
        assert!(!SourceKind::Other.sets_flag());

        assert!(SourceKind::Third.resolves_name());
        assert!(!SourceKind::First.resolves_name());
        assert!(!SourceKind::Second.resolves_name());
    }

    #[test]
    fn an_unrecognised_kind_behaves_exactly_like_the_first() {
        assert_eq!(SourceKind::Other.sets_flag(), SourceKind::First.sets_flag());
        assert_eq!(
            SourceKind::Other.resolves_name(),
            SourceKind::First.resolves_name()
        );
    }

    #[test]
    fn the_accept_control_says_whether_a_choice_was_made_at_all() {
        assert!(source_control_states(true, false).accept);
        assert!(source_control_states(false, true).accept);
        assert!(!source_control_states(false, false).accept);
    }

    #[test]
    fn each_field_follows_its_own_radio() {
        let first = source_control_states(true, false);
        assert!(first.first_field);
        assert!(first.first_field_option);
        assert!(!first.second_field);

        let second = source_control_states(false, true);
        assert!(!second.first_field);
        assert!(!second.first_field_option);
        assert!(second.second_field);
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Step {
        States(SourceControlStates),
        Configure(bool, u32),
        Discard,
        PrepareNext,
        HideProgress,
        ClearSubcircuit,
        ResetDevice,
        RefreshButtons,
    }

    #[derive(Debug, Default)]
    struct Source {
        first: bool,
        second: bool,
        kind: Option<SourceKind>,
        resolved: u32,
        steps: Vec<Step>,
    }

    impl SourceChoiceHost for Source {
        fn first_source_chosen(&mut self) -> bool {
            self.first
        }

        fn second_source_chosen(&mut self) -> bool {
            self.second
        }

        fn apply_control_states(&mut self, states: SourceControlStates) {
            self.steps.push(Step::States(states));
        }

        fn source_kind(&mut self) -> SourceKind {
            self.kind.unwrap_or(SourceKind::Other)
        }

        fn resolve_source_name(&mut self) -> u32 {
            self.resolved
        }

        fn configure_source_page(&mut self, flag: bool, value: u32) {
            self.steps.push(Step::Configure(flag, value));
        }

        fn discard_parsed_source(&mut self) {
            self.steps.push(Step::Discard);
        }

        fn prepare_next_page(&mut self) {
            self.steps.push(Step::PrepareNext);
        }

        fn hide_progress(&mut self) {
            self.steps.push(Step::HideProgress);
        }

        fn clear_subcircuit_choice(&mut self) {
            self.steps.push(Step::ClearSubcircuit);
        }

        fn reset_device_choice(&mut self) {
            self.steps.push(Step::ResetDevice);
        }

        fn refresh_buttons(&mut self) {
            self.steps.push(Step::RefreshButtons);
        }
    }

    #[test]
    fn choosing_a_source_throws_away_everything_downstream_of_it() {
        let mut host = Source {
            first: true,
            kind: Some(SourceKind::First),
            ..Source::default()
        };

        assert_eq!(source_chosen(&mut host), SourceKind::First);

        for step in [
            Step::Discard,
            Step::PrepareNext,
            Step::ClearSubcircuit,
            Step::ResetDevice,
        ] {
            assert!(host.steps.contains(&step), "missing {step:?}");
        }
    }

    #[test]
    fn only_the_third_kind_resolves_a_name_before_configuring() {
        let mut host = Source {
            kind: Some(SourceKind::Third),
            resolved: 42,
            ..Source::default()
        };
        source_chosen(&mut host);
        assert!(host.steps.contains(&Step::Configure(false, 42)));

        let mut other = Source {
            kind: Some(SourceKind::First),
            resolved: 42,
            ..Source::default()
        };
        source_chosen(&mut other);
        assert!(other.steps.contains(&Step::Configure(false, 0)));
    }

    #[test]
    fn the_second_kind_configures_the_page_with_the_flag_set() {
        let mut host = Source {
            kind: Some(SourceKind::Second),
            ..Source::default()
        };
        source_chosen(&mut host);

        assert!(host.steps.contains(&Step::Configure(true, 0)));
    }

    #[test]
    fn the_control_states_are_applied_before_anything_is_torn_down() {
        let mut host = Source {
            first: true,
            kind: Some(SourceKind::First),
            ..Source::default()
        };
        source_chosen(&mut host);

        assert!(matches!(host.steps.first(), Some(Step::States(_))));
        assert_eq!(host.steps.last(), Some(&Step::RefreshButtons));
    }
}

mod macro_wizard_subcircuit_tests {
    use super::*;

    #[derive(Debug, Default)]
    struct SubCircuit {
        row: Option<usize>,
        range: (usize, usize),
        names: Vec<String>,
        cleared: usize,
        set: Option<Vec<String>>,
        scroll_reset: bool,
    }

    impl SubCircuitHost for SubCircuit {
        fn clear_nodes(&mut self) {
            self.cleared += 1;
        }

        fn chosen_row(&mut self) -> Option<usize> {
            self.row
        }

        fn node_range(&mut self, _row: usize) -> (usize, usize) {
            self.range
        }

        fn node_name(&mut self, index: usize) -> String {
            self.names.get(index).cloned().unwrap_or_default()
        }

        fn set_nodes(&mut self, names: Vec<String>) {
            self.set = Some(names);
        }

        fn reset_scroll_extent(&mut self) {
            self.scroll_reset = true;
        }

        fn refresh_buttons(&mut self) {}
    }

    fn parsed() -> SubCircuit {
        SubCircuit {
            names: vec![
                "IN".to_owned(),
                "OUT".to_owned(),
                "VCC".to_owned(),
                "GND".to_owned(),
            ],
            ..SubCircuit::default()
        }
    }

    #[test]
    fn the_chosen_subcircuit_takes_its_own_slice_of_the_shared_list() {
        let mut host = SubCircuit {
            row: Some(1),
            range: (1, 2),
            ..parsed()
        };

        assert_eq!(subcircuit_chosen(&mut host), ["OUT", "VCC"]);
        assert_eq!(host.set, Some(vec!["OUT".to_owned(), "VCC".to_owned()]));
    }

    #[test]
    fn the_range_bounds_are_both_inside_the_slice() {
        let mut host = SubCircuit {
            row: Some(0),
            range: (0, 3),
            ..parsed()
        };

        assert_eq!(subcircuit_chosen(&mut host).len(), 4);
    }

    #[test]
    fn a_single_node_subcircuit_is_a_range_of_one() {
        let mut host = SubCircuit {
            row: Some(0),
            range: (2, 2),
            ..parsed()
        };

        assert_eq!(subcircuit_chosen(&mut host), ["VCC"]);
    }

    #[test]
    fn an_empty_subcircuit_is_a_range_that_runs_backwards() {
        let mut host = SubCircuit {
            row: Some(0),
            range: (2, 1),
            ..parsed()
        };

        assert!(subcircuit_chosen(&mut host).is_empty());
    }

    #[test]
    fn clearing_the_choice_empties_the_list_rather_than_leaving_it_stale() {
        let mut host = SubCircuit {
            row: None,
            ..parsed()
        };

        assert!(subcircuit_chosen(&mut host).is_empty());
        assert_eq!(host.cleared, 1);
        assert_eq!(host.set, None);
        assert!(!host.scroll_reset);
    }

    #[test]
    fn the_list_is_emptied_before_the_choice_is_looked_at() {
        let mut host = SubCircuit {
            row: Some(0),
            range: (0, 1),
            ..parsed()
        };
        subcircuit_chosen(&mut host);

        assert_eq!(host.cleared, 1);
        assert!(host.scroll_reset);
    }
}

mod macro_wizard_device_draw_tests {
    use super::*;

    #[derive(Debug, Default)]
    struct Devices {
        items: Vec<String>,
        chosen: bool,
        autoshape: bool,
        backgrounds: usize,
        drawn: Option<(String, u32)>,
        symbols: Vec<(usize, bool)>,
        held_back: bool,
    }

    impl DeviceEntryHost for Devices {
        fn fill_background(&mut self) {
            self.backgrounds += 1;
        }

        fn entry_text(&mut self, index: usize) -> String {
            self.items.get(index).cloned().unwrap_or_default()
        }

        fn device_chosen(&mut self) -> bool {
            self.chosen
        }

        fn autoshape(&mut self) -> bool {
            self.autoshape
        }

        fn draw_text(&mut self, text: &str, color: u32, _indent: i32) {
            self.drawn = Some((text.to_owned(), color));
        }

        fn entry_count(&mut self) -> usize {
            self.items.len()
        }

        fn draw_symbol(&mut self, index: usize, past_end: bool) -> bool {
            self.symbols.push((index, past_end));
            !past_end || self.held_back
        }
    }

    fn devices() -> Devices {
        Devices {
            items: vec!["DIP8".to_owned(), "SOIC8".to_owned()],
            chosen: true,
            ..Devices::default()
        }
    }

    #[test]
    fn an_ordinary_entry_is_drawn_in_its_own_name_and_colour() {
        let mut host = devices();

        assert_eq!(
            draw_device_entry(&mut host, 1),
            DeviceEntryDraw::Painted {
                text: "SOIC8".to_owned(),
                color: DEVICE_COLOR,
                symbol: true,
            }
        );
    }

    #[test]
    fn autoshape_replaces_every_entrys_name_with_the_label_in_red() {
        let mut host = Devices {
            autoshape: true,
            ..devices()
        };

        assert_eq!(
            draw_device_entry(&mut host, 0),
            DeviceEntryDraw::Painted {
                text: AUTOSHAPE_LABEL.to_owned(),
                color: AUTOSHAPE_COLOR,
                symbol: true,
            }
        );
        assert_eq!(
            host.drawn,
            Some((AUTOSHAPE_LABEL.to_owned(), AUTOSHAPE_COLOR))
        );
    }

    #[test]
    fn the_autoshape_colour_is_red_in_the_recovered_byte_order() {
        // COLORREF runs blue, green, red.
        assert_eq!(AUTOSHAPE_COLOR & 0x00_00ff, 0xff);
        assert_eq!(AUTOSHAPE_COLOR & 0xff_ff00, 0);
    }

    #[test]
    fn nothing_is_drawn_until_a_device_is_chosen() {
        let mut host = Devices {
            chosen: false,
            ..devices()
        };

        assert_eq!(
            draw_device_entry(&mut host, 0),
            DeviceEntryDraw::BackgroundOnly
        );
        assert_eq!(host.backgrounds, 1);
        assert!(host.drawn.is_none());
        assert!(host.symbols.is_empty());
    }

    #[test]
    fn the_background_is_filled_before_anything_is_decided() {
        let mut host = Devices {
            chosen: false,
            ..devices()
        };
        draw_device_entry(&mut host, 0);

        assert_eq!(host.backgrounds, 1);
    }

    #[test]
    fn a_row_past_the_end_draws_the_symbol_the_wizard_held_back() {
        let mut host = Devices {
            held_back: true,
            ..devices()
        };

        let drawn = draw_device_entry(&mut host, 5);

        assert_eq!(host.symbols, [(5, true)]);
        assert!(matches!(
            drawn,
            DeviceEntryDraw::Painted { symbol: true, .. }
        ));
    }

    #[test]
    fn a_row_past_the_end_with_nothing_held_back_draws_no_symbol() {
        let mut host = devices();

        let drawn = draw_device_entry(&mut host, 5);

        assert!(matches!(
            drawn,
            DeviceEntryDraw::Painted { symbol: false, .. }
        ));
    }
}

mod macro_wizard_create_tests {
    use super::*;

    #[test]
    fn the_layout_scale_is_the_screens_resolution_over_the_reference() {
        assert!((layout_scale(96) - 1.0).abs() <= f64::EPSILON);
        assert!((layout_scale(192) - 2.0).abs() <= f64::EPSILON);
        assert!((layout_scale(144) - 1.5).abs() <= f64::EPSILON);
    }

    #[test]
    fn the_filter_offers_nine_kinds_before_the_feature_is_considered() {
        let filter = open_filter(false);

        assert_eq!(filter.last_ordinary, 9);
        assert_eq!(filter.tensorflow, None);
        assert!(
            filter
                .text
                .starts_with("Schematics (*.TSC;*.SCH)|*.TSC;*.SCH|")
        );
        assert!(filter.text.ends_with("VHDL-AMS file (*.AMS)|*.AMS"));
    }

    #[test]
    fn the_machine_learning_filter_is_appended_after_the_remembered_index() {
        let filter = open_filter(true);

        assert_eq!(filter.last_ordinary, 9);
        assert_eq!(filter.tensorflow, Some(10));
        assert!(
            filter
                .text
                .ends_with("Tensorflow model file (*.TFLITE)|*.TFLITE")
        );
    }

    #[test]
    fn a_chosen_index_above_the_last_ordinary_one_is_the_machine_learning_file() {
        let filter = open_filter(true);

        assert!(filter.tensorflow > Some(filter.last_ordinary));
    }

    #[test]
    fn every_filter_entry_names_a_label_and_its_patterns() {
        let filter = open_filter(true);
        // Ten entries means twenty bar-separated fields, so nineteen bars.
        assert_eq!(filter.text.matches('|').count(), 19);
    }

    #[test]
    fn the_hardware_description_languages_are_all_offered() {
        let text = open_filter(false).text;

        for extension in ["*.VHD", "*.V", "*.VA", "*.VAMS", "*.SV", "*.AMS"] {
            assert!(text.contains(extension), "missing {extension}");
        }
    }

    #[test]
    fn the_open_dialog_insists_on_the_file_and_the_save_dialog_does_not() {
        // Bit 9 is the file-must-exist flag; only the open word carries it.
        assert_ne!(OPEN_DIALOG_OPTIONS & (1 << 9), 0);
        assert_eq!(SAVE_DIALOG_OPTIONS & (1 << 9), 0);
        // Both allow resizing and hide the read-only box.
        for word in [OPEN_DIALOG_OPTIONS, SAVE_DIALOG_OPTIONS] {
            assert_ne!(word & (1 << 19), 0);
            assert_ne!(word & (1 << 2), 0);
        }
    }

    #[test]
    fn the_open_dialog_offers_four_places_and_the_save_dialog_two() {
        let shortcuts = dialog_shortcuts(r"C:\Priv", r"\\srv\Shared", r"C:\Tina", r"C:\Users\Me");

        assert_eq!(
            shortcuts.open,
            [
                r"Private catalog folder|C:\Priv\MacroLib".to_owned(),
                r"Shared catalog folder|\\srv\Shared\MacroLib".to_owned(),
                r"Main Tina folder|C:\Tina\MacroLib".to_owned(),
                r"Tina examples|C:\Tina\EXAMPLES\SPICE".to_owned(),
            ]
        );
        assert_eq!(
            shortcuts.save,
            [
                r"User Macros|C:\Users\Me\Macrolib".to_owned(),
                r"Tina Macros|C:\Tina\Macrolib".to_owned(),
            ]
        );
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Step {
        PinOptions(usize),
        Preview,
        HideTabs,
        Reset,
        EmbeddingVisible(bool),
        FirstPage(WizardPage),
    }

    #[derive(Debug, Default)]
    struct Form {
        dpi: i32,
        machine_learning: bool,
        embedding: bool,
        embedding_default_seen: Option<bool>,
        steps: Vec<Step>,
    }

    impl MacroWizardCreateHost for Form {
        fn screen_dpi(&mut self) -> i32 {
            self.dpi
        }

        fn machine_learning_enabled(&mut self) -> bool {
            self.machine_learning
        }

        fn load_pin_options(&mut self, count: usize) {
            self.steps.push(Step::PinOptions(count));
        }

        fn create_preview(&mut self, _zoom: f64) {
            self.steps.push(Step::Preview);
        }

        fn hide_page_tabs(&mut self) {
            self.steps.push(Step::HideTabs);
        }

        fn reset_state(&mut self) {
            self.steps.push(Step::Reset);
        }

        fn folders(&mut self) -> (String, String, String, String) {
            (
                "P".to_owned(),
                "S".to_owned(),
                "T".to_owned(),
                "U".to_owned(),
            )
        }

        fn macro_embedding_enabled(&mut self, default: bool) -> bool {
            self.embedding_default_seen = Some(default);
            self.embedding
        }

        fn set_macro_embedding_visible(&mut self, visible: bool) {
            self.steps.push(Step::EmbeddingVisible(visible));
        }

        fn show_first_page(&mut self, page: WizardPage) {
            self.steps.push(Step::FirstPage(page));
        }
    }

    #[test]
    fn the_wizard_starts_on_the_first_page_with_its_tabs_hidden() {
        let mut host = Form {
            dpi: 96,
            ..Form::default()
        };

        let started = create_macro_wizard(&mut host);

        assert_eq!(started.page, WizardPage::Source);
        assert!(host.steps.contains(&Step::HideTabs));
        assert_eq!(
            host.steps.last(),
            Some(&Step::FirstPage(WizardPage::Source))
        );
    }

    #[test]
    fn the_pin_list_is_loaded_with_the_recovered_number_of_entries() {
        let mut host = Form::default();
        create_macro_wizard(&mut host);

        assert!(host.steps.contains(&Step::PinOptions(0x10)));
    }

    #[test]
    fn macro_embedding_is_off_unless_the_settings_file_turns_it_on() {
        let mut off = Form::default();
        create_macro_wizard(&mut off);
        assert_eq!(off.embedding_default_seen, Some(false));
        assert!(off.steps.contains(&Step::EmbeddingVisible(false)));

        let mut on = Form {
            embedding: true,
            ..Form::default()
        };
        let started = create_macro_wizard(&mut on);
        assert!(started.macro_embedding);
        assert!(on.steps.contains(&Step::EmbeddingVisible(true)));
    }

    #[test]
    fn the_feature_flag_decides_the_filter_the_wizard_ends_up_with() {
        let mut off = Form::default();
        assert_eq!(create_macro_wizard(&mut off).filter.tensorflow, None);

        let mut on = Form {
            machine_learning: true,
            ..Form::default()
        };
        assert_eq!(create_macro_wizard(&mut on).filter.tensorflow, Some(10));
    }

    #[test]
    fn the_state_is_cleared_before_the_first_page_is_shown() {
        let mut host = Form::default();
        create_macro_wizard(&mut host);

        let reset = host
            .steps
            .iter()
            .position(|step| *step == Step::Reset)
            .expect("the state is reset");
        let shown = host
            .steps
            .iter()
            .position(|step| matches!(step, Step::FirstPage(_)))
            .expect("a page is shown");
        assert!(reset < shown);
    }
}

mod macro_wizard_forward_tests {
    use super::*;

    #[test]
    fn the_pages_step_forward_in_the_recovered_order() {
        assert_eq!(page_after(WizardPage::Source), Some(WizardPage::SubCircuit));
        assert_eq!(page_after(WizardPage::SubCircuit), Some(WizardPage::Shape));
        assert_eq!(page_after(WizardPage::Shape), Some(WizardPage::Pair));
        assert_eq!(page_after(WizardPage::Pair), Some(WizardPage::Rename));
        assert_eq!(page_after(WizardPage::Rename), None);
    }

    #[test]
    fn forward_and_back_are_inverses_across_the_whole_order() {
        for page in PAGE_ORDER {
            if let Some(next) = page_after(page) {
                assert_eq!(page_before(next), Some(page));
            }
        }
    }

    #[test]
    fn only_the_working_pages_put_a_banner_up() {
        assert_eq!(banner_for(WizardPage::Source), Some(LOADING_BANNER));
        assert_eq!(banner_for(WizardPage::SubCircuit), Some(WORKING_BANNER));
        assert_eq!(banner_for(WizardPage::Shape), Some(WORKING_BANNER));
        assert_eq!(banner_for(WizardPage::Pair), None);
        assert_eq!(banner_for(WizardPage::Rename), None);
    }

    #[test]
    fn a_schematic_source_is_recognised_whatever_its_casing() {
        assert!(source_is_schematic(r"C:\work\amp.TSC"));
        assert!(source_is_schematic("amp.tsc"));
        assert!(!source_is_schematic("amp.cir"));
        assert!(!source_is_schematic("amp"));
        assert!(!source_is_schematic(""));
    }

    #[test]
    fn a_model_is_marked_in_the_list_rather_than_kept_out_of_it() {
        assert_eq!(subcircuit_label("LM741", true), "LM741 [model]");
        assert_eq!(subcircuit_label("LM741", false), "LM741");
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum Step {
        Banner(String),
        Commit(WizardPage),
        Prepare(WizardPage),
        Work(WizardPage),
        Show(WizardPage),
        HideSourcePanel,
        Finish,
    }

    #[derive(Debug)]
    struct Wizard {
        page: WizardPage,
        commits: bool,
        panel_showing: bool,
        skipped: Vec<WizardPage>,
        steps: Vec<Step>,
    }

    impl Wizard {
        fn on(page: WizardPage) -> Self {
            Self {
                page,
                commits: true,
                panel_showing: false,
                skipped: Vec::new(),
                steps: Vec::new(),
            }
        }
    }

    impl ForwardNavigationHost for Wizard {
        fn active_page(&mut self) -> WizardPage {
            self.page
        }

        fn show_banner(&mut self, text: &str, _range: i32) {
            self.steps.push(Step::Banner(text.to_owned()));
        }

        fn source_panel_showing(&mut self) -> bool {
            self.panel_showing
        }

        fn commit_page(&mut self, page: WizardPage) -> bool {
            self.steps.push(Step::Commit(page));
            self.commits
        }

        fn prepare_page(&mut self, page: WizardPage) {
            self.steps.push(Step::Prepare(page));
        }

        fn run_page_work(&mut self, page: WizardPage) {
            self.steps.push(Step::Work(page));
        }

        fn show_page(&mut self, page: WizardPage) {
            self.page = page;
            self.steps.push(Step::Show(page));
        }

        fn page_is_skipped(&mut self, page: WizardPage) -> bool {
            self.skipped.contains(&page)
        }

        fn hide_source_panel(&mut self) {
            self.steps.push(Step::HideSourcePanel);
        }

        fn finish(&mut self) {
            self.steps.push(Step::Finish);
        }
    }

    #[test]
    fn a_page_commits_prepares_works_and_moves_in_that_order() {
        let mut host = Wizard::on(WizardPage::Shape);

        assert_eq!(step_forward(&mut host), WizardPage::Pair);
        assert_eq!(
            host.steps,
            [
                Step::Banner(WORKING_BANNER.to_owned()),
                Step::Commit(WizardPage::Shape),
                Step::Prepare(WizardPage::Pair),
                Step::Work(WizardPage::Shape),
                Step::Show(WizardPage::Pair),
            ]
        );
    }

    #[test]
    fn a_page_that_declines_to_commit_is_still_left_behind() {
        let mut host = Wizard {
            commits: false,
            ..Wizard::on(WizardPage::Shape)
        };

        assert_eq!(step_forward(&mut host), WizardPage::Pair);
        assert!(host.steps.contains(&Step::Show(WizardPage::Pair)));
        // But its work does not run.
        assert!(!host.steps.contains(&Step::Work(WizardPage::Shape)));
        assert!(!host.steps.contains(&Step::Prepare(WizardPage::Pair)));
    }

    #[test]
    fn the_first_page_always_hides_the_source_panel_on_the_way_out() {
        let mut host = Wizard::on(WizardPage::Source);
        step_forward(&mut host);

        assert!(host.steps.contains(&Step::HideSourcePanel));
    }

    #[test]
    fn the_source_panel_suppresses_the_banner_on_the_later_pages_only() {
        let mut later = Wizard {
            panel_showing: true,
            ..Wizard::on(WizardPage::SubCircuit)
        };
        step_forward(&mut later);
        assert!(
            !later
                .steps
                .iter()
                .any(|step| matches!(step, Step::Banner(_)))
        );

        let mut first = Wizard {
            panel_showing: true,
            ..Wizard::on(WizardPage::Source)
        };
        step_forward(&mut first);
        assert!(
            first
                .steps
                .contains(&Step::Banner(LOADING_BANNER.to_owned()))
        );
    }

    #[test]
    fn forward_steps_over_a_page_that_does_not_apply() {
        let mut host = Wizard {
            skipped: vec![WizardPage::SubCircuit, WizardPage::Shape],
            ..Wizard::on(WizardPage::Source)
        };

        assert_eq!(step_forward(&mut host), WizardPage::Pair);
        assert_eq!(
            host.steps
                .iter()
                .filter(|step| matches!(step, Step::Show(_)))
                .count(),
            3
        );
    }

    #[test]
    fn each_hop_does_its_own_pages_work() {
        let mut host = Wizard {
            skipped: vec![WizardPage::SubCircuit],
            ..Wizard::on(WizardPage::Source)
        };
        step_forward(&mut host);

        assert!(host.steps.contains(&Step::Work(WizardPage::Source)));
        assert!(host.steps.contains(&Step::Work(WizardPage::SubCircuit)));
    }

    #[test]
    fn next_on_the_last_page_finishes_rather_than_moving() {
        let mut host = Wizard::on(WizardPage::Rename);

        assert_eq!(step_forward(&mut host), WizardPage::Rename);
        assert_eq!(host.steps, [Step::Finish]);
    }

    #[test]
    fn a_page_the_order_does_not_name_finishes_too() {
        let mut host = Wizard::on(WizardPage::Other);

        assert_eq!(step_forward(&mut host), WizardPage::Other);
        assert_eq!(host.steps, [Step::Finish]);
    }

    #[test]
    fn the_wizard_opens_on_the_first_page_with_nowhere_to_go_back_to() {
        let window = Window::default();
        assert_eq!(window.page(), 0);
        assert_eq!(window.wizard_page(), WizardPage::Source);
        assert!(!window.can_go_back());
        assert!(!window.on_the_last_page());
        assert_eq!(window.finished(), None);
    }

    #[test]
    fn the_first_page_waits_for_a_name() {
        let mut window = Window::default();
        assert!(!window.can_go_on());

        window.update(Message::NameChanged("  ".to_owned()));
        assert!(!window.can_go_on(), "a name of spaces is no name");

        window.update(Message::NameChanged("Divider".to_owned()));
        assert!(window.can_go_on());
    }

    #[test]
    fn a_macro_read_from_a_file_waits_for_the_file() {
        let mut window = Window::default();
        window.update(Message::NameChanged("Divider".to_owned()));
        window.update(Message::SourceChosen(MacroSource::FromFile));
        assert!(!window.can_go_on());

        window.update(Message::SourceFileChanged("divider.tsc".to_owned()));
        assert!(window.can_go_on());
    }

    #[test]
    fn the_source_from_the_web_cannot_go_on_because_nothing_fetches_it_yet() {
        let mut window = Window::default();
        window.update(Message::NameChanged("Divider".to_owned()));
        window.update(Message::SourceChosen(MacroSource::FromWeb));

        assert!(!window.can_go_on());
        // And the recovered kinds say which one this is.
        assert_eq!(MacroSource::FromWeb.kind(), SourceKind::Third);
        assert!(SourceKind::Third.resolves_name());
    }

    #[test]
    fn the_control_states_on_the_first_page_are_the_recovered_ones() {
        let mut window = Window::default();
        // Nothing chosen that the recovered rule counts, so nothing accepts.
        assert!(!window.source_controls().accept);

        window.update(Message::SourceChosen(MacroSource::FromFile));
        let states = window.source_controls();
        assert!(states.first_field);
        assert!(states.first_field_option);
        assert!(!states.second_field);
        assert!(states.accept);

        window.update(Message::SourceChosen(MacroSource::CurrentCircuit));
        let states = window.source_controls();
        assert!(!states.first_field);
        assert!(states.second_field);
        assert!(states.accept);
    }

    #[test]
    fn walking_forward_and_back_stays_inside_the_pages() {
        let mut window = Window::default();
        window.update(Message::NameChanged("Divider".to_owned()));

        // One Next per step between pages lands on the last one.
        for _ in 0..PAGES.len() - 1 {
            window.update(Message::Next);
        }
        assert!(window.on_the_last_page());
        assert_eq!(window.finished(), None);

        // One more sees it through.
        window.update(Message::Next);
        assert_eq!(window.finished(), Some(true));

        for _ in 0..PAGES.len() + 2 {
            window.update(Message::Back);
        }
        assert_eq!(window.page(), 0);
    }

    #[test]
    fn a_page_the_walk_cannot_leave_does_not_move() {
        let mut window = Window::default();
        window.update(Message::Next);
        assert_eq!(window.page(), 0, "no name, so nowhere to go");
    }

    #[test]
    fn the_subcircuit_page_waits_for_one_where_there_is_a_choice() {
        let mut window =
            Window::offering(vec!["First".to_owned(), "Second".to_owned()], Vec::new());
        window.update(Message::NameChanged("Divider".to_owned()));
        window.update(Message::Next);
        assert_eq!(window.page(), 1);
        assert!(!window.can_go_on());

        window.update(Message::SubcircuitChosen("Second".to_owned()));
        assert!(window.can_go_on());
    }

    #[test]
    fn a_source_with_one_subcircuit_passes_that_page_straight_through() {
        let mut window = Window::default();
        window.update(Message::NameChanged("Divider".to_owned()));
        window.update(Message::Next);

        assert_eq!(window.page(), 1);
        assert!(window.can_go_on());
    }

    #[test]
    fn each_page_lays_the_form_out_the_recovered_way() {
        let mut window = Window::default();
        assert_eq!(window.layout(), page_layout(WizardPage::Source));

        window.update(Message::PageChosen(2));
        assert_eq!(window.wizard_page(), WizardPage::Shape);
        assert_eq!(window.layout(), page_layout(WizardPage::Shape));

        // A page that is not there is ignored.
        window.update(Message::PageChosen(9));
        assert_eq!(window.page(), 2);
    }

    #[test]
    fn the_shape_controls_follow_the_recovered_rule() {
        let mut window = Window::default();
        assert_eq!(
            window.shape_controls(),
            shape_mode_control_states(false),
            "a generated shape"
        );

        window.update(Message::ShapeSourceChosen(ShapeSource::FromLibrary));
        assert_eq!(
            window.shape_controls(),
            shape_mode_control_states(true),
            "one taken from a library"
        );
    }

    #[test]
    fn giving_up_ends_the_wizard_without_seeing_it_through() {
        let mut window = Window::default();
        window.update(Message::Cancel);
        assert_eq!(window.finished(), Some(false));
    }

    #[test]
    fn update_routes_remaining_fields_filters_toggles_and_help() {
        let mut window =
            Window::offering(Vec::new(), vec!["Analog".to_owned(), "Digital".to_owned()]);

        window.update(Message::Help);
        window.update(Message::DefaultLabelChanged("U".to_owned()));
        window.update(Message::DefaultParametersChanged("MODEL=OPAMP".to_owned()));
        window.update(Message::GenerateHdlToggled(true));
        window.update(Message::ShapeLibraryChosen(99));
        assert_eq!(window.chosen_library, 0);
        window.update(Message::ShapeLibraryChosen(1));
        window.update(Message::ShapeSearchChanged("DIP".to_owned()));
        window.update(Message::SuggestedOnlyToggled(true));
        window.update(Message::EmbedToggled(true));

        assert_eq!(window.default_label, "U");
        assert_eq!(window.default_parameters, "MODEL=OPAMP");
        assert!(window.generate_hdl);
        assert_eq!(window.chosen_library, 1);
        assert_eq!(window.shape_search, "DIP");
        assert!(window.suggested_only);
        assert!(window.embed);
    }

    #[test]
    fn view_covers_all_pages_and_enabled_control_states() {
        let mut window = Window::offering(
            vec!["First".to_owned(), "Second".to_owned()],
            vec!["Analog".to_owned(), "Digital".to_owned()],
        );
        drop(window.view());

        window.update(Message::NameChanged("Divider".to_owned()));
        drop(window.view());

        window.update(Message::PageChosen(1));
        drop(window.view());
        window.update(Message::SubcircuitChosen("Second".to_owned()));
        drop(window.view());

        window.update(Message::PageChosen(2));
        drop(window.view());
        window.update(Message::ShapeSourceChosen(ShapeSource::FromLibrary));
        window.update(Message::ShapeLibraryChosen(1));
        drop(window.view());

        for page in 3..PAGES.len() {
            window.update(Message::PageChosen(page));
            drop(window.view());
        }
    }
}
