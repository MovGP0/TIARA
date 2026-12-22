use super::*;

mod tests {
    use super::*;

    const FLAGS: DrawFlags = DrawFlags {
        labels: true,
        values: true,
        tolerances: false,
        units: false,
        node_numbers: true,
        package_numbers: false,
    };

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum PaintStep {
        Begin,
        Document(DrawFlags),
        Command,
    }

    #[derive(Debug, Default)]
    struct Painter {
        view: bool,
        command: bool,
        steps: Vec<PaintStep>,
    }

    impl EditorPaintHost for Painter {
        fn view_ready(&mut self) -> bool {
            self.view
        }

        fn draw_flags(&mut self) -> DrawFlags {
            FLAGS
        }

        fn begin_paint(&mut self) {
            self.steps.push(PaintStep::Begin);
        }

        fn draw_document(&mut self, flags: DrawFlags) {
            self.steps.push(PaintStep::Document(flags));
        }

        fn command_running(&mut self) -> bool {
            self.command
        }

        fn draw_command(&mut self) {
            self.steps.push(PaintStep::Command);
        }
    }

    #[test]
    fn painting_draws_the_document_then_the_command() {
        let mut host = Painter {
            view: true,
            command: true,
            ..Painter::default()
        };

        paint_editor(&mut host);

        assert_eq!(
            host.steps,
            [
                PaintStep::Begin,
                PaintStep::Document(FLAGS),
                PaintStep::Command
            ]
        );
    }

    #[test]
    fn a_command_still_draws_over_an_empty_editor() {
        let mut host = Painter {
            command: true,
            ..Painter::default()
        };

        paint_editor(&mut host);

        assert_eq!(host.steps, [PaintStep::Command]);
    }

    #[derive(Debug, Default)]
    struct Zoom {
        view: bool,
        measured: Vec<DrawFlags>,
        zoomed: Vec<(i32, i32, i32, i32)>,
    }

    impl ZoomAllHost for Zoom {
        fn view_ready(&mut self) -> bool {
            self.view
        }

        fn draw_flags(&mut self) -> DrawFlags {
            FLAGS
        }

        fn measure_document(&mut self, flags: DrawFlags) -> (i32, i32, i32, i32) {
            self.measured.push(flags);
            (0, 0, 800, 600)
        }

        fn zoom_to_rect(&mut self, rect: (i32, i32, i32, i32)) {
            self.zoomed.push(rect);
        }
    }

    #[test]
    fn zoom_all_measures_with_the_same_flags_the_paint_uses() {
        let mut host = Zoom {
            view: true,
            ..Zoom::default()
        };

        assert!(zoom_all(&mut host));

        assert_eq!(host.measured, [FLAGS]);
        assert_eq!(host.zoomed, [(0, 0, 800, 600)]);
    }

    #[test]
    fn zoom_all_with_no_document_does_nothing() {
        let mut host = Zoom::default();

        assert!(!zoom_all(&mut host));
        assert!(host.zoomed.is_empty());
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum CutStep {
        CodeCut,
        Copy,
        Delete,
    }

    #[derive(Debug, Default)]
    struct Cutter {
        code_target: bool,
        blocked: bool,
        steps: Vec<CutStep>,
    }

    impl CutHost for Cutter {
        fn code_editor_target(&mut self) -> bool {
            self.code_target
        }

        fn cut_from_code_editor(&mut self) {
            self.steps.push(CutStep::CodeCut);
        }

        fn copy_schematic_selection(&mut self) {
            self.steps.push(CutStep::Copy);
        }

        fn editing_blocked(&mut self) -> bool {
            self.blocked
        }

        fn delete_schematic_selection(&mut self) {
            self.steps.push(CutStep::Delete);
        }
    }

    #[test]
    fn cutting_the_schematic_copies_then_deletes() {
        let mut host = Cutter::default();

        assert!(!cut_selection(&mut host));

        assert_eq!(host.steps, [CutStep::Copy, CutStep::Delete]);
    }

    #[test]
    fn a_blocked_editor_leaves_cut_behaving_as_copy() {
        let mut host = Cutter {
            blocked: true,
            ..Cutter::default()
        };

        assert!(!cut_selection(&mut host));

        assert_eq!(host.steps, [CutStep::Copy]);
    }

    #[test]
    fn cut_follows_an_open_code_editor() {
        let mut host = Cutter {
            code_target: true,
            ..Cutter::default()
        };

        assert!(cut_selection(&mut host));

        assert_eq!(host.steps, [CutStep::CodeCut]);
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum CloseStep {
        Changed,
        Store,
        Close,
        New,
    }

    #[derive(Debug, Default)]
    struct Closer {
        unchanged: bool,
        remaining: i32,
        steps: Vec<CloseStep>,
    }

    impl CloseDocumentHost for Closer {
        fn settings_unchanged(&mut self) -> bool {
            self.unchanged
        }

        fn mark_document_changed(&mut self) {
            self.steps.push(CloseStep::Changed);
        }

        fn store_settings(&mut self) {
            self.steps.push(CloseStep::Store);
        }

        fn close_document(&mut self) {
            self.steps.push(CloseStep::Close);
        }

        fn open_document_count(&mut self) -> i32 {
            self.remaining
        }

        fn new_schematic(&mut self) {
            self.steps.push(CloseStep::New);
        }
    }

    #[test]
    fn closing_the_last_document_starts_a_fresh_one() {
        let mut host = Closer {
            unchanged: true,
            ..Closer::default()
        };

        assert!(close_document(&mut host));

        assert_eq!(
            host.steps,
            [CloseStep::Store, CloseStep::Close, CloseStep::New]
        );
    }

    #[test]
    fn changed_settings_mark_the_document_before_it_closes() {
        let mut host = Closer {
            remaining: 2,
            ..Closer::default()
        };

        assert!(!close_document(&mut host));

        assert_eq!(
            host.steps,
            [CloseStep::Changed, CloseStep::Store, CloseStep::Close]
        );
    }

    #[derive(Debug, Default)]
    struct Macros {
        blocked: bool,
        chosen: Option<String>,
        read_only: bool,
        paths: Vec<String>,
        inserts: Vec<bool>,
    }

    impl MacroInsertHost for Macros {
        fn editing_blocked(&mut self) -> bool {
            self.blocked
        }

        fn choose_macro_file(&mut self) -> Option<String> {
            self.chosen.clone()
        }

        fn read_only_requested(&mut self) -> bool {
            self.read_only
        }

        fn set_pending_macro_path(&mut self, path: &str) {
            self.paths.push(path.to_owned());
        }

        fn insert_macro(&mut self, read_only: bool) {
            self.inserts.push(read_only);
        }
    }

    #[test]
    fn a_chosen_macro_carries_its_read_only_box_into_the_insertion() {
        let mut host = Macros {
            chosen: Some(r"C:\macros\opamp.tsm".to_owned()),
            read_only: true,
            ..Macros::default()
        };

        assert!(insert_macro(&mut host));

        assert_eq!(host.paths, [r"C:\macros\opamp.tsm".to_owned()]);
        assert_eq!(host.inserts, [true]);
    }

    #[test]
    fn a_cancelled_macro_chooser_arms_nothing() {
        let mut host = Macros::default();

        assert!(!insert_macro(&mut host));
        assert!(host.inserts.is_empty());
    }

    #[derive(Debug, Default)]
    struct Entry {
        selected: bool,
        is_macro: bool,
        enterable: bool,
        entered: usize,
    }

    impl MacroEntryHost for Entry {
        fn selected_object(&mut self) -> bool {
            self.selected
        }

        fn selection_is_macro(&mut self) -> bool {
            self.is_macro
        }

        fn macro_can_be_entered(&mut self) -> bool {
            self.enterable
        }

        fn enter_macro(&mut self) {
            self.entered += 1;
        }
    }

    #[test]
    fn entering_a_macro_needs_all_three_conditions() {
        let mut ready = Entry {
            selected: true,
            is_macro: true,
            enterable: true,
            ..Entry::default()
        };
        assert!(enter_macro(&mut ready));
        assert_eq!(ready.entered, 1);

        for host in [
            &mut Entry {
                is_macro: true,
                enterable: true,
                ..Entry::default()
            },
            &mut Entry {
                selected: true,
                enterable: true,
                ..Entry::default()
            },
            &mut Entry {
                selected: true,
                is_macro: true,
                ..Entry::default()
            },
        ] {
            assert!(!enter_macro(host));
            assert_eq!(host.entered, 0);
        }
    }

    #[derive(Debug, Default)]
    struct Deferred {
        ready: bool,
        retries: usize,
        runs: usize,
    }

    impl DeferredCommandHost for Deferred {
        fn ready(&mut self) -> bool {
            self.ready
        }

        fn retry_later(&mut self) {
            self.retries += 1;
        }

        fn run(&mut self) {
            self.runs += 1;
        }
    }

    #[test]
    fn a_busy_editor_queues_the_formula_window_instead_of_refusing() {
        let mut busy = Deferred::default();
        assert!(!open_formula(&mut busy));
        assert_eq!(busy.retries, 1);
        assert_eq!(busy.runs, 0);

        let mut ready = Deferred {
            ready: true,
            ..Deferred::default()
        };
        assert!(open_formula(&mut ready));
        assert_eq!(ready.runs, 1);
    }

    #[derive(Debug, Default)]
    struct Upload {
        allowed: bool,
        resolved: bool,
        uploads: usize,
    }

    impl CloudUploadHost for Upload {
        fn upload_allowed(&mut self) -> bool {
            self.allowed
        }

        fn resolve_blocker(&mut self) -> bool {
            self.resolved
        }

        fn upload(&mut self) {
            self.uploads += 1;
        }
    }

    #[test]
    fn the_recovered_upload_check_runs_the_other_way_round() {
        let mut straight_through = Upload::default();
        assert!(upload_to_cloud(&mut straight_through));
        assert_eq!(straight_through.uploads, 1);

        let mut blocked = Upload {
            allowed: true,
            ..Upload::default()
        };
        assert!(!upload_to_cloud(&mut blocked));
        assert_eq!(blocked.uploads, 0);

        let mut resolved = Upload {
            allowed: true,
            resolved: true,
            ..Upload::default()
        };
        assert!(upload_to_cloud(&mut resolved));
        assert_eq!(resolved.uploads, 1);
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum ToolCloseStep {
        Transfer,
        Close,
    }

    #[derive(Debug, Default)]
    struct ToolClose {
        pending: bool,
        steps: Vec<ToolCloseStep>,
    }

    impl ToolCloseHost for ToolClose {
        fn has_pending_transfer(&mut self) -> bool {
            self.pending
        }

        fn transfer_pending_state(&mut self) {
            self.steps.push(ToolCloseStep::Transfer);
        }

        fn close_document(&mut self) {
            self.steps.push(ToolCloseStep::Close);
        }
    }

    #[test]
    fn the_toolbar_close_hands_back_pending_state_first() {
        let mut host = ToolClose {
            pending: true,
            ..ToolClose::default()
        };

        close_from_toolbar(&mut host);

        assert_eq!(host.steps, [ToolCloseStep::Transfer, ToolCloseStep::Close]);
    }

    #[test]
    fn with_nothing_pending_the_toolbar_close_only_closes() {
        let mut host = ToolClose::default();

        close_from_toolbar(&mut host);

        assert_eq!(host.steps, [ToolCloseStep::Close]);
    }

    #[derive(Debug, Default)]
    struct NetlistDock {
        checked: bool,
        has_netlist: bool,
        docks: Vec<(bool, bool)>,
        layouts: Vec<bool>,
    }

    impl NetlistDockHost for NetlistDock {
        fn menu_checked(&mut self) -> bool {
            self.checked
        }

        fn set_menu_checked(&mut self, checked: bool) {
            self.checked = checked;
        }

        fn circuit_has_netlist(&mut self) -> bool {
            self.has_netlist
        }

        fn apply_dock(&mut self, docked: bool, has_netlist: bool) {
            self.docks.push((docked, has_netlist));
        }

        fn relayout(&mut self, docked: bool) {
            self.layouts.push(docked);
        }
    }

    #[test]
    fn the_dock_follows_the_new_check_mark_not_the_old_one() {
        let mut host = NetlistDock {
            has_netlist: true,
            ..NetlistDock::default()
        };

        assert!(toggle_netlist_editor_dock(&mut host));
        assert!(!toggle_netlist_editor_dock(&mut host));

        assert_eq!(host.docks, [(true, true), (false, true)]);
        assert_eq!(host.layouts, [true, false]);
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum ButtonStep {
        Clear(MenuButton),
        Popup(MenuButton, (i32, i32)),
    }

    #[derive(Debug, Default)]
    struct Buttons {
        steps: Vec<ButtonStep>,
    }

    impl MenuButtonHost for Buttons {
        fn clear_auto_popup(&mut self, button: MenuButton) {
            self.steps.push(ButtonStep::Clear(button));
        }

        fn tool_row_height(&mut self) -> i32 {
            24
        }

        fn drop_point(&mut self, _button: MenuButton, offset_y: i32) -> (i32, i32) {
            (100, 200 + offset_y)
        }

        fn popup_at(&mut self, button: MenuButton, at: (i32, i32)) {
            self.steps.push(ButtonStep::Popup(button, at));
        }
    }

    #[test]
    fn every_menu_button_drops_below_the_same_tool_row() {
        for button in [
            MenuButton::Power,
            MenuButton::ElectronicBooks,
            MenuButton::InteractiveMode,
        ] {
            let mut host = Buttons::default();

            show_button_menu(button, &mut host);

            assert_eq!(
                host.steps,
                [
                    ButtonStep::Clear(button),
                    ButtonStep::Popup(button, (100, 226)),
                ]
            );
        }
    }

    #[derive(Debug, Default)]
    struct DetailedDc {
        run: Vec<DetailedDcMode>,
    }

    impl DetailedDcHost for DetailedDc {
        fn run_detailed_dc(&mut self, mode: DetailedDcMode) {
            self.run.push(mode);
        }
    }

    #[test]
    fn the_two_detailed_dc_entries_differ_only_in_their_flag() {
        let mut host = DetailedDc::default();

        run_detailed_dc(DetailedDcMode::All, &mut host);
        run_detailed_dc(DetailedDcMode::Autotest, &mut host);

        assert_eq!(host.run, [DetailedDcMode::All, DetailedDcMode::Autotest]);
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum SpiceStep {
        Snapshot,
        Apply,
        Restore,
    }

    #[derive(Debug, Default)]
    struct Spice {
        result: i32,
        steps: Vec<SpiceStep>,
    }

    impl SpiceCommandHost for Spice {
        fn snapshot_settings(&mut self) {
            self.steps.push(SpiceStep::Snapshot);
        }

        fn show_spice_dialog(&mut self) -> i32 {
            self.result
        }

        fn apply_spice_commands(&mut self) {
            self.steps.push(SpiceStep::Apply);
        }

        fn restore_settings(&mut self) {
            self.steps.push(SpiceStep::Restore);
        }
    }

    #[test]
    fn the_spice_dialog_restores_the_settings_either_way() {
        let mut confirmed = Spice {
            result: CONFIRMED_RESULT,
            ..Spice::default()
        };
        assert!(add_spice_commands(&mut confirmed));
        assert_eq!(
            confirmed.steps,
            [SpiceStep::Snapshot, SpiceStep::Apply, SpiceStep::Restore]
        );

        let mut cancelled = Spice::default();
        assert!(!add_spice_commands(&mut cancelled));
        assert_eq!(cancelled.steps, [SpiceStep::Snapshot, SpiceStep::Restore]);
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum WizardStep {
        Path,
        Insert,
        Release,
    }

    #[derive(Debug, Default)]
    struct Wizard {
        result: i32,
        steps: Vec<WizardStep>,
    }

    impl MacroWizardHost for Wizard {
        fn show_macro_wizard(&mut self) -> i32 {
            self.result
        }

        fn wizard_result_path(&mut self) -> String {
            r"C:\macros\new.tsm".to_owned()
        }

        fn set_pending_macro_path(&mut self, _path: &str) {
            self.steps.push(WizardStep::Path);
        }

        fn insert_macro(&mut self) {
            self.steps.push(WizardStep::Insert);
        }

        fn release_wizard(&mut self) {
            self.steps.push(WizardStep::Release);
        }
    }

    #[test]
    fn a_confirmed_wizard_arms_the_macro_it_built() {
        let mut host = Wizard {
            result: CONFIRMED_RESULT,
            ..Wizard::default()
        };

        assert!(open_macro_wizard(&mut host));

        assert_eq!(
            host.steps,
            [WizardStep::Path, WizardStep::Insert, WizardStep::Release]
        );
    }

    #[test]
    fn the_wizard_window_is_released_even_when_cancelled() {
        let mut host = Wizard::default();

        assert!(!open_macro_wizard(&mut host));

        assert_eq!(host.steps, [WizardStep::Release]);
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum FootprintStep {
        Create,
        Destroy,
        Show,
    }

    #[derive(Debug, Default)]
    struct Footprint {
        exists: bool,
        loads: bool,
        steps: Vec<FootprintStep>,
    }

    impl FootprintEditorHost for Footprint {
        fn window_exists(&mut self) -> bool {
            self.exists
        }

        fn create_window(&mut self) {
            self.exists = true;
            self.steps.push(FootprintStep::Create);
        }

        fn load_document(&mut self) -> bool {
            self.loads
        }

        fn destroy_window(&mut self) {
            self.exists = false;
            self.steps.push(FootprintStep::Destroy);
        }

        fn show_window(&mut self) {
            self.steps.push(FootprintStep::Show);
        }
    }

    #[test]
    fn a_footprint_editor_that_cannot_load_is_destroyed_again() {
        let mut host = Footprint::default();

        assert!(!open_footprint_editor(&mut host));

        assert_eq!(host.steps, [FootprintStep::Create, FootprintStep::Destroy]);
        assert!(!host.exists);
    }

    #[test]
    fn a_footprint_editor_is_created_once_then_reshown() {
        let mut host = Footprint {
            loads: true,
            ..Footprint::default()
        };

        assert!(open_footprint_editor(&mut host));
        assert!(open_footprint_editor(&mut host));

        assert_eq!(
            host.steps,
            [
                FootprintStep::Create,
                FootprintStep::Show,
                FootprintStep::Show
            ]
        );
    }

    #[derive(Debug, Default)]
    struct DockPreview {
        rects: Vec<(i32, i32, i32, i32)>,
    }

    impl DockPreviewHost for DockPreview {
        fn panel_bounds(&mut self) -> (i32, i32, i32) {
            (10, 20, 11)
        }

        fn panel_height(&mut self) -> i32 {
            400
        }

        fn set_preview_rect(&mut self, rect: (i32, i32, i32, i32)) {
            self.rects.push(rect);
        }
    }

    #[test]
    fn the_dock_preview_is_wider_than_the_collapsed_panel() {
        let mut host = DockPreview::default();

        dock_over(&mut host);

        assert_eq!(host.rects, [(10, 20, 111, 420)]);
    }

    #[derive(Debug, Default)]
    struct TaskBar {
        hit: Option<i32>,
        count: i32,
        shown: Vec<(i32, i32)>,
        notified: Vec<i32>,
    }

    impl TaskBarHost for TaskBar {
        fn item_at(&mut self, _x: i32, _y: i32) -> Option<i32> {
            self.hit
        }

        fn item_count(&mut self) -> i32 {
            self.count
        }

        fn show_window(&mut self, index: i32, show_command: i32) {
            self.shown.push((index, show_command));
        }

        fn notify_window(&mut self, index: i32) {
            self.notified.push(index);
        }
    }

    #[test]
    fn clicking_a_task_bar_icon_restores_that_window() {
        let mut host = TaskBar {
            hit: Some(2),
            count: 4,
            ..TaskBar::default()
        };

        assert_eq!(taskbar_clicked(30, 8, &mut host), Some(2));

        assert_eq!(host.shown, [(2, RESTORE_SHOW_COMMAND)]);
        assert_eq!(host.notified, [2]);
    }

    #[test]
    fn a_click_between_icons_restores_nothing() {
        let mut host = TaskBar {
            count: 4,
            ..TaskBar::default()
        };

        assert_eq!(taskbar_clicked(30, 8, &mut host), None);
        assert!(host.shown.is_empty());
    }

    #[test]
    fn an_index_past_the_end_is_refused() {
        let mut host = TaskBar {
            hit: Some(9),
            count: 4,
            ..TaskBar::default()
        };

        assert_eq!(taskbar_clicked(30, 8, &mut host), None);
        assert!(host.shown.is_empty());
    }

    #[derive(Debug, Default)]
    struct Minimize {
        visible: bool,
        minimized: usize,
        restore: Vec<bool>,
    }

    impl MinimizeHost for Minimize {
        fn set_minimized(&mut self) {
            self.minimized += 1;
        }

        fn companion_visible(&mut self) -> bool {
            self.visible
        }

        fn set_restore_companion(&mut self, restore: bool) {
            self.restore.push(restore);
        }
    }

    #[test]
    fn only_a_visible_companion_is_remembered() {
        let mut shown = Minimize {
            visible: true,
            ..Minimize::default()
        };
        editor_minimized(&mut shown);
        assert_eq!(shown.restore, [true]);

        let mut hidden = Minimize::default();
        editor_minimized(&mut hidden);
        assert_eq!(hidden.restore, [false]);
        assert_eq!(hidden.minimized, 1);
    }

    #[derive(Debug, Default)]
    struct Tabs {
        design_tool: bool,
        posted: Vec<String>,
    }

    impl CircuitTabHost for Tabs {
        fn design_tool_active(&mut self) -> bool {
            self.design_tool
        }

        fn post_tab_message(&mut self, message: &str) {
            self.posted.push(message.to_owned());
        }
    }

    #[test]
    fn the_design_tool_takes_the_tab_change_for_itself() {
        let mut driven = Tabs {
            design_tool: true,
            ..Tabs::default()
        };
        assert!(!circuit_tab_changing(&mut driven));
        assert_eq!(driven.posted, [DESIGN_TOOL_TAB_MESSAGE.to_owned()]);

        let mut free = Tabs::default();
        assert!(circuit_tab_changing(&mut free));
        assert!(free.posted.is_empty());
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum RestartStep {
        Button(bool),
        Apply,
        Stop,
    }

    #[derive(Debug, Default)]
    struct Restart {
        step: i32,
        steps: Vec<RestartStep>,
    }

    impl DebuggerRestartHost for Restart {
        fn step(&mut self) -> i32 {
            self.step
        }

        fn set_step(&mut self, step: i32) {
            self.step = step;
        }

        fn set_interactive_button(&mut self, pressed: bool) {
            self.steps.push(RestartStep::Button(pressed));
        }

        fn apply_interactive_state(&mut self) {
            self.steps.push(RestartStep::Apply);
        }

        fn stop_timer(&mut self) {
            self.steps.push(RestartStep::Stop);
        }
    }

    #[test]
    fn the_restart_sequence_stops_then_starts_four_ticks_apart() {
        let mut host = Restart {
            step: DEBUGGER_RESTART_BEGIN,
            ..Restart::default()
        };

        assert_eq!(restart_debugger_tick(&mut host), 2);
        assert_eq!(restart_debugger_tick(&mut host), 3);
        assert_eq!(restart_debugger_tick(&mut host), 4);
        assert_eq!(restart_debugger_tick(&mut host), 0);

        assert_eq!(
            host.steps,
            [
                RestartStep::Button(false),
                RestartStep::Apply,
                RestartStep::Button(true),
                RestartStep::Apply,
                RestartStep::Stop,
            ]
        );
    }

    #[test]
    fn an_idle_timer_changes_nothing() {
        let mut host = Restart::default();

        assert_eq!(restart_debugger_tick(&mut host), 0);
        assert!(host.steps.is_empty());
    }
}

mod pcb_and_misc_tests {
    use super::*;

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum PcbStep {
        CloseLibrary,
        Current(String, String),
        Create(String),
        Check(PcbToolchain),
        Setting(String, String, String),
        Reload,
    }

    #[derive(Debug, Default)]
    struct Pcb {
        exists: bool,
        steps: Vec<PcbStep>,
    }

    impl PcbDirectoryHost for Pcb {
        fn close_current_library(&mut self) {
            self.steps.push(PcbStep::CloseLibrary);
        }

        fn set_current_toolchain(&mut self, marker_file: &str, name: &str) {
            self.steps
                .push(PcbStep::Current(marker_file.to_owned(), name.to_owned()));
        }

        fn marker_exists(&mut self, _marker_file: &str) -> bool {
            self.exists
        }

        fn create_directory(&mut self, marker_file: &str) {
            self.steps.push(PcbStep::Create(marker_file.to_owned()));
        }

        fn check_menu_entry(&mut self, toolchain: PcbToolchain) {
            self.steps.push(PcbStep::Check(toolchain));
        }

        fn write_setting(&mut self, section: &str, key: &str, value: &str) {
            self.steps.push(PcbStep::Setting(
                section.to_owned(),
                key.to_owned(),
                value.to_owned(),
            ));
        }

        fn reload_library(&mut self) {
            self.steps.push(PcbStep::Reload);
        }
    }

    #[test]
    fn the_three_toolchains_carry_their_own_literals() {
        assert_eq!(PcbToolchain::Orcad.name(), "ORCAD");
        assert_eq!(PcbToolchain::Orcad.marker_file(), r"\ORCAD.PCB");
        assert_eq!(PcbToolchain::Pcad.marker_file(), r"\PCAD.PCB");
        assert_eq!(PcbToolchain::Protel.marker_file(), r"\PROTEL.PCB");
    }

    #[test]
    fn a_missing_directory_is_created_rather_than_reported() {
        let mut host = Pcb::default();

        select_pcb_toolchain(PcbToolchain::Pcad, &mut host);

        assert_eq!(
            host.steps,
            [
                PcbStep::CloseLibrary,
                PcbStep::Current(r"\PCAD.PCB".to_owned(), "PCAD".to_owned()),
                PcbStep::Create(r"\PCAD.PCB".to_owned()),
                PcbStep::Check(PcbToolchain::Pcad),
                PcbStep::Setting(
                    PCB_SETTINGS_SECTION.to_owned(),
                    PCB_SETTINGS_KEY.to_owned(),
                    "PCAD".to_owned()
                ),
                PcbStep::Reload,
            ]
        );
    }

    #[test]
    fn an_existing_directory_is_left_alone() {
        let mut host = Pcb {
            exists: true,
            ..Pcb::default()
        };

        select_pcb_toolchain(PcbToolchain::Protel, &mut host);

        assert!(
            !host
                .steps
                .iter()
                .any(|step| matches!(step, PcbStep::Create(_)))
        );
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum RackStep {
        Invalidate,
        Busy(bool),
        Reload,
        Rebuild,
    }

    #[derive(Debug, Default)]
    struct Rack {
        accept: bool,
        steps: Vec<RackStep>,
    }

    impl RackEditorHost for Rack {
        fn show_editor(&mut self, _editor: RackEditor) -> bool {
            self.accept
        }

        fn invalidate_canvas(&mut self) {
            self.steps.push(RackStep::Invalidate);
        }

        fn set_busy_cursor(&mut self, busy: bool) {
            self.steps.push(RackStep::Busy(busy));
        }

        fn reload_symbol_images(&mut self) {
            self.steps.push(RackStep::Reload);
        }

        fn rebuild_rack(&mut self) {
            self.steps.push(RackStep::Rebuild);
        }
    }

    #[test]
    fn an_accepted_editor_reloads_the_images_before_rebuilding() {
        for editor in [RackEditor::ComponentBar, RackEditor::PcbComponentWizard] {
            let mut host = Rack {
                accept: true,
                ..Rack::default()
            };

            assert!(run_rack_editor(editor, &mut host));

            assert_eq!(
                host.steps,
                [
                    RackStep::Invalidate,
                    RackStep::Busy(true),
                    RackStep::Reload,
                    RackStep::Rebuild,
                    RackStep::Busy(false),
                ]
            );
        }
    }

    #[test]
    fn a_cancelled_editor_rebuilds_nothing() {
        let mut host = Rack::default();

        assert!(!run_rack_editor(RackEditor::ComponentBar, &mut host));
        assert!(host.steps.is_empty());
    }

    #[derive(Debug, Default)]
    struct CloseAll {
        unchanged: bool,
        remaining: i32,
        cancel_at: i32,
        closes: i32,
        news: usize,
    }

    impl CloseAllHost for CloseAll {
        fn settings_unchanged(&mut self) -> bool {
            self.unchanged
        }

        fn mark_document_changed(&mut self) {}

        fn store_settings(&mut self) {}

        fn open_document_count(&mut self) -> i32 {
            self.remaining
        }

        fn close_next(&mut self) -> bool {
            self.closes += 1;
            if self.closes == self.cancel_at {
                return true;
            }
            self.remaining -= 1;
            false
        }

        fn new_schematic(&mut self) {
            self.news += 1;
        }
    }

    #[test]
    fn closing_all_walks_the_list_and_starts_a_fresh_sheet() {
        let mut host = CloseAll {
            unchanged: true,
            remaining: 3,
            ..CloseAll::default()
        };

        assert!(close_all_documents(&mut host));

        assert_eq!(host.closes, 3);
        assert_eq!(host.news, 1);
    }

    #[test]
    fn a_cancelled_close_stops_the_loop_and_leaves_the_rest_open() {
        let mut host = CloseAll {
            unchanged: true,
            remaining: 3,
            cancel_at: 2,
            ..CloseAll::default()
        };

        assert!(!close_all_documents(&mut host));

        assert_eq!(host.closes, 2);
        assert_eq!(host.news, 0);
    }

    #[derive(Debug, Default)]
    struct Lock {
        locked: bool,
        result: i32,
        cleared: usize,
        marked: usize,
        prompts: Vec<String>,
    }

    impl ClearLockHost for Lock {
        fn selection_is_locked_block(&mut self) -> bool {
            self.locked
        }

        fn confirm(&mut self, prompt: &str) -> i32 {
            self.prompts.push(prompt.to_owned());
            self.result
        }

        fn clear_lock(&mut self) {
            self.cleared += 1;
        }

        fn mark_document_changed(&mut self) {
            self.marked += 1;
        }
    }

    #[test]
    fn the_lock_prompt_keeps_its_carriage_return() {
        assert!(CLEAR_LOCK_PROMPT.contains('\r'));
        assert!(!CLEAR_LOCK_PROMPT.contains('\n'));
    }

    #[test]
    fn a_confirmed_prompt_clears_the_lock() {
        let mut host = Lock {
            locked: true,
            result: CONFIRMED_RESULT,
            ..Lock::default()
        };

        assert!(clear_block_lock(&mut host));

        assert_eq!(host.prompts, [CLEAR_LOCK_PROMPT.to_owned()]);
        assert_eq!(host.cleared, 1);
        assert_eq!(host.marked, 1);
    }

    #[test]
    fn a_refused_prompt_leaves_the_lock_alone() {
        let mut host = Lock {
            locked: true,
            ..Lock::default()
        };

        assert!(!clear_block_lock(&mut host));
        assert_eq!(host.cleared, 0);
    }

    #[test]
    fn an_unlocked_selection_is_never_asked_about() {
        let mut host = Lock::default();

        assert!(!clear_block_lock(&mut host));
        assert!(host.prompts.is_empty());
    }

    #[derive(Debug, Default)]
    struct Interactive {
        view: bool,
        count: i32,
        stepped: Vec<i32>,
    }

    impl InteractiveTimerHost for Interactive {
        fn view_ready(&mut self) -> bool {
            self.view
        }

        fn object_count(&mut self) -> i32 {
            self.count
        }

        fn step_object(&mut self, index: i32) {
            self.stepped.push(index);
        }
    }

    #[test]
    fn the_interactive_timer_walks_the_whole_document() {
        let mut host = Interactive {
            view: true,
            count: 3,
            ..Interactive::default()
        };

        assert_eq!(interactive_timer_tick(&mut host), 3);
        assert_eq!(host.stepped, [0, 1, 2]);
    }

    #[test]
    fn the_interactive_timer_needs_a_document() {
        let mut host = Interactive {
            count: 3,
            ..Interactive::default()
        };

        assert_eq!(interactive_timer_tick(&mut host), 0);
        assert!(host.stepped.is_empty());
    }

    #[derive(Debug, Default)]
    struct SelectAll {
        code_target: bool,
        count: i32,
        code_selects: usize,
        selected: Vec<i32>,
    }

    impl SelectAllHost for SelectAll {
        fn code_editor_target(&mut self) -> bool {
            self.code_target
        }

        fn select_all_in_code_editor(&mut self) {
            self.code_selects += 1;
        }

        fn object_count(&mut self) -> i32 {
            self.count
        }

        fn select_object(&mut self, index: i32) {
            self.selected.push(index);
        }
    }

    #[test]
    fn select_all_follows_an_open_code_editor() {
        let mut host = SelectAll {
            code_target: true,
            count: 3,
            ..SelectAll::default()
        };

        assert!(select_all(&mut host));

        assert_eq!(host.code_selects, 1);
        assert!(host.selected.is_empty());
    }

    #[test]
    fn select_all_otherwise_selects_every_object() {
        let mut host = SelectAll {
            count: 3,
            ..SelectAll::default()
        };

        assert!(!select_all(&mut host));

        assert_eq!(host.selected, [0, 1, 2]);
    }

    #[derive(Debug, Default)]
    struct ZoomNormal {
        view: bool,
        zoomed: Vec<(i32, i32, i32, i32)>,
    }

    impl ZoomNormalHost for ZoomNormal {
        fn view_ready(&mut self) -> bool {
            self.view
        }

        fn viewport_size(&mut self) -> (i32, i32) {
            (800, 600)
        }

        fn document_origin(&mut self) -> (i32, i32) {
            (1000, 500)
        }

        fn zoom_to_rect(&mut self, rect: (i32, i32, i32, i32)) {
            self.zoomed.push(rect);
        }
    }

    #[test]
    fn zoom_normal_centres_on_what_was_already_showing() {
        let mut host = ZoomNormal {
            view: true,
            ..ZoomNormal::default()
        };

        assert!(zoom_normal(&mut host));

        assert_eq!(host.zoomed, [(600, 200, 1400, 800)]);
    }

    #[test]
    fn zoom_normal_needs_a_document() {
        let mut host = ZoomNormal::default();

        assert!(!zoom_normal(&mut host));
        assert!(host.zoomed.is_empty());
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum ProbeStep {
        Create,
        Mode(u8),
        Show,
        Cancel,
        Install,
    }

    #[derive(Debug, Default)]
    struct Probe {
        running: bool,
        mode: u8,
        steps: Vec<ProbeStep>,
    }

    impl InteractiveProbeHost for Probe {
        fn command_running(&mut self) -> bool {
            self.running
        }

        fn create_probe_window(&mut self) {
            self.steps.push(ProbeStep::Create);
        }

        fn set_probe_mode(&mut self, mode: u8) {
            self.steps.push(ProbeStep::Mode(mode));
        }

        fn show_probe_window(&mut self) {
            self.steps.push(ProbeStep::Show);
        }

        fn cancel_active_command(&mut self) {
            self.steps.push(ProbeStep::Cancel);
        }

        fn install_probe_command(&mut self) {
            self.steps.push(ProbeStep::Install);
        }

        fn interactive_mode(&mut self) -> u8 {
            self.mode
        }
    }

    #[test]
    fn the_probe_refuses_while_a_command_is_running() {
        let mut host = Probe {
            running: true,
            ..Probe::default()
        };

        assert!(!open_interactive_probe(&mut host));
        assert!(host.steps.is_empty());
    }

    #[test]
    fn only_the_first_two_interactive_modes_map_one_to_one() {
        for (mode, expected) in [
            (0, 0),
            (1, 1),
            (2, PROBE_MODE_DEFAULT),
            (4, PROBE_MODE_DEFAULT),
        ] {
            let mut host = Probe {
                mode,
                ..Probe::default()
            };

            assert!(open_interactive_probe(&mut host));
            assert!(host.steps.contains(&ProbeStep::Mode(expected)));
        }
    }

    #[test]
    fn the_probe_arms_its_tool_after_showing_the_window() {
        let mut host = Probe::default();

        assert!(open_interactive_probe(&mut host));

        assert_eq!(
            host.steps,
            [
                ProbeStep::Create,
                ProbeStep::Mode(0),
                ProbeStep::Show,
                ProbeStep::Cancel,
                ProbeStep::Install,
            ]
        );
    }

    #[derive(Debug, Default)]
    struct RackRelease {
        running: bool,
        posted: Vec<(u16, (i32, i32))>,
    }

    impl RackReleaseHost for RackRelease {
        fn rack_command_running(&mut self) -> bool {
            self.running
        }

        fn to_canvas_point(&mut self, x: i32, y: i32) -> (i32, i32) {
            (x + 5, y + 7)
        }

        fn post_canvas_release(&mut self, button: u16, at: (i32, i32)) {
            self.posted.push((button, at));
        }
    }

    #[test]
    fn a_left_release_over_the_rack_is_forwarded_to_the_canvas() {
        let mut host = RackRelease {
            running: true,
            ..RackRelease::default()
        };

        assert!(part_grid_released(true, 10, 20, &mut host));

        assert_eq!(host.posted, [(CANVAS_RELEASE_MESSAGE, (15, 27))]);
    }

    #[test]
    fn a_right_release_or_an_idle_rack_forwards_nothing() {
        let mut right = RackRelease {
            running: true,
            ..RackRelease::default()
        };
        assert!(!part_grid_released(false, 10, 20, &mut right));

        let mut idle = RackRelease::default();
        assert!(!part_grid_released(true, 10, 20, &mut idle));

        assert!(right.posted.is_empty());
        assert!(idle.posted.is_empty());
    }

    #[test]
    fn the_show_handler_is_read_but_attributes_nothing() {
        editor_shown();
    }

    #[derive(Debug, Default)]
    struct Dialogs {
        accept: bool,
        shown: Vec<ResultDialog>,
        applied: Vec<ResultDialog>,
    }

    impl ResultDialogHost for Dialogs {
        fn show_dialog(&mut self, dialog: ResultDialog) -> bool {
            self.shown.push(dialog);
            self.accept
        }

        fn apply_result(&mut self, dialog: ResultDialog) {
            self.applied.push(dialog);
        }
    }

    #[test]
    fn an_accepted_dialog_applies_its_result() {
        let mut host = Dialogs {
            accept: true,
            ..Dialogs::default()
        };

        for dialog in [
            ResultDialog::AnalysisParameters,
            ResultDialog::MacroProperties,
            ResultDialog::HarmonicBalance,
            ResultDialog::FlowchartEditor,
            ResultDialog::Backannotate,
        ] {
            assert!(run_result_dialog(dialog, &mut host));
        }

        assert_eq!(host.applied.len(), 5);
    }

    #[test]
    fn a_cancelled_dialog_writes_nothing_back() {
        let mut host = Dialogs::default();

        assert!(!run_result_dialog(ResultDialog::MacroProperties, &mut host));

        assert_eq!(host.shown, [ResultDialog::MacroProperties]);
        assert!(host.applied.is_empty());
    }

    #[derive(Debug, Default)]
    struct Links {
        host_name: String,
        opened: Vec<(String, String)>,
    }

    impl WebLinkHost for Links {
        fn entry_host(&mut self) -> String {
            self.host_name.clone()
        }

        fn open_url(&mut self, verb: &str, url: &str) {
            self.opened.push((verb.to_owned(), url.to_owned()));
        }
    }

    #[test]
    fn the_address_is_built_from_the_entry_itself() {
        let mut host = Links {
            host_name: "www.tina.com".to_owned(),
            ..Links::default()
        };

        assert_eq!(open_web_link(&mut host), "http://www.tina.com");

        assert_eq!(
            host.opened,
            [(
                crate::schematic_editor_help::SHELL_OPEN_VERB.to_owned(),
                "http://www.tina.com".to_owned()
            )]
        );
    }
}

mod tab_and_menu_tests {
    use super::*;

    #[test]
    fn all_eight_toolchains_name_their_own_marker_file() {
        for toolchain in [
            PcbToolchain::Orcad,
            PcbToolchain::Pcad,
            PcbToolchain::Protel,
            PcbToolchain::Redac,
            PcbToolchain::Tango,
            PcbToolchain::Eds,
            PcbToolchain::Tina,
            PcbToolchain::Altium,
        ] {
            assert_eq!(
                toolchain.marker_file(),
                format!(r"\{}.PCB", toolchain.name())
            );
        }
    }

    #[test]
    fn only_altium_exports_as_a_project() {
        assert_eq!(export_caption("ALTIUM"), "PCB Project (ALTIUM)...");
        assert_eq!(export_caption("ORCAD"), "PCB Netlist (ORCAD)...");
        assert_eq!(export_caption("TINA"), "PCB Netlist (TINA)...");
    }

    #[derive(Debug, Default)]
    struct ExportMenu {
        name: String,
        captions: Vec<String>,
    }

    impl ExportMenuHost for ExportMenu {
        fn current_toolchain_name(&mut self) -> String {
            self.name.clone()
        }

        fn set_export_caption(&mut self, caption: &str) {
            self.captions.push(caption.to_owned());
        }
    }

    #[test]
    fn the_export_caption_is_rebuilt_each_time_the_menu_opens() {
        let mut host = ExportMenu {
            name: "PCAD".to_owned(),
            ..ExportMenu::default()
        };

        export_menu_opening(&mut host);
        host.name = "ALTIUM".to_owned();
        export_menu_opening(&mut host);

        assert_eq!(
            host.captions,
            ["PCB Netlist (PCAD)...", "PCB Project (ALTIUM)..."]
        );
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum PasteStep {
        Forward,
        Code,
        Schematic,
    }

    #[derive(Debug, Default)]
    struct Paste {
        elsewhere: bool,
        code_target: bool,
        blocked: bool,
        steps: Vec<PasteStep>,
    }

    impl PasteHost for Paste {
        fn focus_elsewhere(&mut self) -> bool {
            self.elsewhere
        }

        fn forward_paste(&mut self) {
            self.steps.push(PasteStep::Forward);
        }

        fn code_editor_target(&mut self) -> bool {
            self.code_target
        }

        fn paste_into_code_editor(&mut self) {
            self.steps.push(PasteStep::Code);
        }

        fn editing_blocked(&mut self) -> bool {
            self.blocked
        }

        fn paste_into_schematic(&mut self) {
            self.steps.push(PasteStep::Schematic);
        }
    }

    #[test]
    fn paste_goes_to_whatever_else_holds_the_focus() {
        let mut host = Paste {
            elsewhere: true,
            ..Paste::default()
        };

        assert!(!paste(&mut host));

        assert_eq!(host.steps, [PasteStep::Forward]);
    }

    #[test]
    fn paste_reaches_the_code_editor_and_the_schematic_in_turn() {
        let mut code = Paste {
            code_target: true,
            ..Paste::default()
        };
        assert!(paste(&mut code));
        assert_eq!(code.steps, [PasteStep::Code]);

        let mut schematic = Paste::default();
        assert!(paste(&mut schematic));
        assert_eq!(schematic.steps, [PasteStep::Schematic]);
    }

    #[test]
    fn a_blocked_editor_pastes_nothing_into_the_schematic() {
        let mut host = Paste {
            blocked: true,
            ..Paste::default()
        };

        assert!(!paste(&mut host));
        assert!(host.steps.is_empty());
    }

    #[test]
    fn a_tab_caption_is_centred_with_truncating_halves() {
        let placed = tab_label((10, 20, 51, 60), (20, 11), false);

        assert_eq!(placed.fill, UNSELECTED_TAB_FILL);
        assert_eq!(placed.text_x, 20);
        assert_eq!(placed.text_y, 34);
    }

    #[test]
    fn the_selected_tab_uses_the_recovered_tint() {
        assert_eq!(
            tab_label((0, 0, 10, 10), (0, 0), true).fill,
            SELECTED_TAB_FILL
        );
    }

    #[derive(Debug, Default)]
    struct Tabs {
        fills: Vec<(u32,)>,
        drawn: Vec<((i32, i32), String)>,
    }

    impl TabPainterHost for Tabs {
        fn tab_caption(&mut self, index: i32) -> String {
            format!("tab {index}")
        }

        fn measure_text(&mut self, _text: &str) -> (i32, i32) {
            (40, 12)
        }

        fn fill_tab(&mut self, _bounds: (i32, i32, i32, i32), fill: u32) {
            self.fills.push((fill,));
        }

        fn draw_text(&mut self, at: (i32, i32), text: &str) {
            self.drawn.push((at, text.to_owned()));
        }
    }

    #[test]
    fn drawing_a_tab_fills_it_and_centres_its_caption() {
        let mut host = Tabs::default();

        draw_tab(2, (0, 0, 100, 30), true, &mut host);

        assert_eq!(host.fills, [(SELECTED_TAB_FILL,)]);
        assert_eq!(host.drawn, [((30, 9), "tab 2".to_owned())]);
    }

    #[derive(Debug, Default)]
    struct Lock {
        lockable: bool,
        typed: Option<String>,
        prompts: Vec<(String, String)>,
        set: Vec<String>,
    }

    impl BlockLockHost for Lock {
        fn selection_can_be_locked(&mut self) -> bool {
            self.lockable
        }

        fn ask_password(&mut self, caption: &str, prompt: &str) -> Option<String> {
            self.prompts.push((caption.to_owned(), prompt.to_owned()));
            self.typed.clone()
        }

        fn set_lock(&mut self, password: &str) {
            self.set.push(password.to_owned());
        }

        fn mark_document_changed(&mut self) {}
    }

    #[test]
    fn a_blank_password_is_refused_silently() {
        for typed in ["", "   ", "\t "] {
            let mut host = Lock {
                lockable: true,
                typed: Some(typed.to_owned()),
                ..Lock::default()
            };

            assert!(!lock_block(&mut host));
            assert!(host.set.is_empty());
        }
    }

    #[test]
    fn the_untrimmed_password_is_what_gets_stored() {
        let mut host = Lock {
            lockable: true,
            typed: Some("  secret".to_owned()),
            ..Lock::default()
        };

        assert!(lock_block(&mut host));

        assert_eq!(host.set, ["  secret".to_owned()]);
        assert_eq!(
            host.prompts,
            [(
                LOCK_PASSWORD_CAPTION.to_owned(),
                LOCK_PASSWORD_PROMPT.to_owned()
            )]
        );
    }

    #[derive(Debug, Default)]
    struct Ibis {
        chosen: Option<String>,
        parses: bool,
        filters: Vec<String>,
        applied: usize,
    }

    impl IbisImportHost for Ibis {
        fn choose_ibis_file(&mut self, filter: &str) -> Option<String> {
            self.filters.push(filter.to_owned());
            self.chosen.clone()
        }

        fn parse_ibis(&mut self, _path: &str) -> bool {
            self.parses
        }

        fn apply_ibis(&mut self) {
            self.applied += 1;
        }
    }

    #[test]
    fn an_unreadable_ibis_file_is_dropped_without_a_message() {
        let mut host = Ibis {
            chosen: Some("model.ibs".to_owned()),
            ..Ibis::default()
        };

        assert!(!import_ibis(&mut host));

        assert_eq!(host.filters, [IBIS_FILE_FILTER.to_owned()]);
        assert_eq!(host.applied, 0);
    }

    #[test]
    fn a_readable_ibis_file_is_applied() {
        let mut host = Ibis {
            chosen: Some("model.ibs".to_owned()),
            parses: true,
            ..Ibis::default()
        };

        assert!(import_ibis(&mut host));
        assert_eq!(host.applied, 1);
    }

    #[derive(Debug, Default)]
    struct TabChange {
        ready: bool,
        in_progress: bool,
        circuit: i32,
        document: Option<i32>,
        directs: usize,
        shown: Vec<i32>,
    }

    impl CircuitTabChangeHost for TabChange {
        fn ready(&mut self) -> bool {
            self.ready
        }

        fn switch_directly(&mut self) {
            self.directs += 1;
        }

        fn switch_in_progress(&mut self) -> bool {
            self.in_progress
        }

        fn selected_circuit(&mut self) -> i32 {
            self.circuit
        }

        fn document_for(&mut self, _circuit: i32) -> Option<i32> {
            self.document
        }

        fn show_document(&mut self, document: i32) {
            self.shown.push(document);
        }
    }

    #[test]
    fn a_tab_change_shows_the_matching_document() {
        let mut host = TabChange {
            ready: true,
            circuit: 3,
            document: Some(7),
            ..TabChange::default()
        };

        assert!(circuit_tab_changed(&mut host));

        assert_eq!(host.shown, [7]);
    }

    #[test]
    fn a_switch_already_running_suppresses_the_tab_change() {
        let mut host = TabChange {
            ready: true,
            in_progress: true,
            document: Some(7),
            ..TabChange::default()
        };

        assert!(!circuit_tab_changed(&mut host));
        assert!(host.shown.is_empty());
    }

    #[test]
    fn an_editor_that_is_not_ready_switches_directly() {
        let mut host = TabChange::default();

        assert!(!circuit_tab_changed(&mut host));

        assert_eq!(host.directs, 1);
    }

    #[derive(Debug, Default)]
    struct Arduino {
        pending: Vec<String>,
        sent: Vec<String>,
    }

    impl ArduinoInputHost for Arduino {
        fn pending_lines(&mut self) -> Vec<String> {
            self.pending.clone()
        }

        fn send_line(&mut self, line: &str) {
            self.sent.push(line.to_owned());
        }
    }

    #[test]
    fn the_whole_queue_is_drained_on_one_tick() {
        let mut host = Arduino {
            pending: vec!["one".to_owned(), "two".to_owned()],
            ..Arduino::default()
        };

        assert_eq!(arduino_input_tick(&mut host), 2);
        assert_eq!(host.sent, ["one".to_owned(), "two".to_owned()]);
    }

    #[derive(Debug, Default)]
    struct Interpreter {
        kind: Option<u8>,
        opens: usize,
        states: Vec<TaskState>,
    }

    impl InterpreterButtonHost for Interpreter {
        fn open_interpreter(&mut self) {
            self.opens += 1;
        }

        fn current_task_kind(&mut self) -> Option<u8> {
            self.kind
        }

        fn set_task_state(&mut self, state: TaskState) {
            self.states.push(state);
        }
    }

    #[test]
    fn the_interpreter_reports_the_task_kind_it_recognizes() {
        // 0x22 = kinds 1 and 5; 0x26 also admits kind 2.
        let mut primary = Interpreter {
            kind: Some(1),
            ..Interpreter::default()
        };
        assert_eq!(
            open_interpreter_for_task(&mut primary),
            Some(TaskState::Primary)
        );

        let mut secondary = Interpreter {
            kind: Some(2),
            ..Interpreter::default()
        };
        assert_eq!(
            open_interpreter_for_task(&mut secondary),
            Some(TaskState::Secondary)
        );
    }

    #[test]
    fn an_unrecognized_task_leaves_the_state_as_it_was() {
        let mut host = Interpreter {
            kind: Some(3),
            ..Interpreter::default()
        };

        assert_eq!(open_interpreter_for_task(&mut host), None);
        assert_eq!(host.opens, 1);
        assert!(host.states.is_empty());
    }

    #[test]
    fn no_task_clears_the_state() {
        let mut host = Interpreter::default();

        assert_eq!(open_interpreter_for_task(&mut host), Some(TaskState::None));
        assert_eq!(host.states, [TaskState::None]);
    }

    #[derive(Debug, Default)]
    struct NextAdvice {
        index: i32,
        count: i32,
        penalty: i16,
        paid: i32,
        accept: bool,
        prompts: usize,
        shown: Vec<i32>,
    }

    impl NextAdviceHost for NextAdvice {
        fn advice_index(&mut self) -> i32 {
            self.index
        }

        fn advice_count(&mut self) -> i32 {
            self.count
        }

        fn next_advice_penalty(&mut self) -> i16 {
            self.penalty
        }

        fn paid_up_to(&mut self) -> i32 {
            self.paid
        }

        fn confirm_penalty(&mut self, _penalty: i16, _remaining_score: i32) -> bool {
            self.prompts += 1;
            self.accept
        }

        fn remaining_score(&mut self, _index: i32) -> i32 {
            30
        }

        fn show_advice(&mut self, index: i32) {
            self.index = index;
            self.shown.push(index);
        }
    }

    #[test]
    fn advice_with_no_penalty_is_never_prompted_for() {
        let mut host = NextAdvice {
            count: 4,
            ..NextAdvice::default()
        };

        assert!(next_advice_with_penalty(&mut host));

        assert_eq!(host.prompts, 0);
        assert_eq!(host.shown, [1]);
    }

    #[test]
    fn a_refused_penalty_leaves_the_advisor_where_it_was() {
        let mut host = NextAdvice {
            count: 4,
            penalty: 10,
            ..NextAdvice::default()
        };

        assert!(!next_advice_with_penalty(&mut host));

        assert_eq!(host.prompts, 1);
        assert!(host.shown.is_empty());
    }

    #[test]
    fn advice_already_paid_for_is_shown_again_without_charge() {
        let mut host = NextAdvice {
            count: 4,
            penalty: 10,
            paid: 3,
            ..NextAdvice::default()
        };

        assert!(next_advice_with_penalty(&mut host));

        assert_eq!(host.prompts, 0);
        assert_eq!(host.shown, [1]);
    }

    #[test]
    fn the_last_piece_of_advice_is_where_stepping_forward_stops() {
        let mut host = NextAdvice {
            index: 3,
            count: 4,
            ..NextAdvice::default()
        };

        assert!(!next_advice_with_penalty(&mut host));
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum FilterStep {
        Ensure,
        Show,
        Stop,
        Reset,
    }

    #[derive(Debug, Default)]
    struct Filter {
        reset_needed: bool,
        steps: Vec<FilterStep>,
    }

    impl FilterDesignHost for Filter {
        fn ensure_windows(&mut self) {
            self.steps.push(FilterStep::Ensure);
        }

        fn show_window(&mut self) {
            self.steps.push(FilterStep::Show);
        }

        fn stop_timer(&mut self) {
            self.steps.push(FilterStep::Stop);
        }

        fn needs_reset(&mut self) -> bool {
            self.reset_needed
        }

        fn reset(&mut self) {
            self.steps.push(FilterStep::Reset);
        }
    }

    #[test]
    fn the_filter_designer_stops_its_timer_as_it_opens() {
        let mut host = Filter::default();

        assert!(!open_filter_design(&mut host));

        assert_eq!(
            host.steps,
            [FilterStep::Ensure, FilterStep::Show, FilterStep::Stop]
        );
    }

    #[test]
    fn the_filter_designer_resets_when_it_has_to() {
        let mut host = Filter {
            reset_needed: true,
            ..Filter::default()
        };

        assert!(open_filter_design(&mut host));
        assert!(host.steps.contains(&FilterStep::Reset));
    }

    #[derive(Debug, Default)]
    struct DetailedSingle {
        notices: Vec<(String, u16, u16)>,
    }

    impl DetailedDcSingleHost for DetailedSingle {
        fn run_single(&mut self) -> String {
            "R1".to_owned()
        }

        fn notify(&mut self, message: &str, kind: u16, duration: u16) {
            self.notices.push((message.to_owned(), kind, duration));
        }
    }

    #[test]
    fn the_single_pass_reports_what_it_finished_with() {
        let mut host = DetailedSingle::default();

        assert_eq!(run_detailed_dc_single(&mut host), "Finished: <R1>");

        assert_eq!(host.notices, [("Finished: <R1>".to_owned(), 2, 4)]);
        assert!(DETAILED_DC_RESULT_FORMAT.contains("%s"));
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum FastStep {
        Mode(bool),
        Run,
        Repaint,
    }

    #[derive(Debug, Default)]
    struct Fast {
        steps: Vec<FastStep>,
    }

    impl FastAnalyticHost for Fast {
        fn set_fast_mode(&mut self, enabled: bool) {
            self.steps.push(FastStep::Mode(enabled));
        }

        fn run(&mut self) {
            self.steps.push(FastStep::Run);
        }

        fn repaint_canvas(&mut self) {
            self.steps.push(FastStep::Repaint);
        }
    }

    #[test]
    fn the_fast_mode_is_always_switched_back_off() {
        let mut host = Fast::default();

        run_fast_analytic(&mut host);

        assert_eq!(
            host.steps,
            [
                FastStep::Mode(true),
                FastStep::Run,
                FastStep::Repaint,
                FastStep::Mode(false),
            ]
        );
    }

    #[derive(Debug, Default)]
    struct ThreeD {
        pressed: bool,
        enabled: Vec<bool>,
        swaps: Vec<bool>,
        settings: Vec<(String, String, bool)>,
        repaints: usize,
    }

    impl ThreeDShapeHost for ThreeD {
        fn button_pressed(&mut self) -> bool {
            self.pressed
        }

        fn set_three_d_enabled(&mut self, enabled: bool) {
            self.enabled.push(enabled);
        }

        fn swap_menu_entries(&mut self, show_three_d: bool) {
            self.swaps.push(show_three_d);
        }

        fn write_setting(&mut self, section: &str, key: &str, enabled: bool) {
            self.settings
                .push((section.to_owned(), key.to_owned(), enabled));
        }

        fn repaint_canvas(&mut self) {
            self.repaints += 1;
        }
    }

    #[test]
    fn the_three_d_setting_follows_the_button_and_is_written_at_once() {
        let mut host = ThreeD {
            pressed: true,
            ..ThreeD::default()
        };

        assert!(toggle_three_d_shapes(&mut host));

        assert_eq!(host.enabled, [true]);
        assert_eq!(host.swaps, [true]);
        assert_eq!(
            host.settings,
            [(
                THREE_D_SETTINGS_SECTION.to_owned(),
                THREE_D_SETTINGS_KEY.to_owned(),
                true
            )]
        );
        assert_eq!(host.repaints, 1);
        assert_eq!(THREE_D_SETTINGS_FILE, "TINA.INI");
    }
}

mod suite_and_document_tests {
    use super::*;

    #[derive(Debug, Default)]
    struct Statistics {
        exists: bool,
        opened: Vec<(String, String)>,
    }

    impl TransientStatisticsHost for Statistics {
        fn statistics_path(&mut self) -> String {
            format!(r"C:\TINA\{TRANSIENT_STATISTICS_FILE}")
        }

        fn file_exists(&mut self, _path: &str) -> bool {
            self.exists
        }

        fn open_in_viewer(&mut self, viewer: &str, path: &str) {
            self.opened.push((viewer.to_owned(), path.to_owned()));
        }
    }

    #[test]
    fn the_statistics_file_always_opens_in_notepad() {
        let mut host = Statistics {
            exists: true,
            ..Statistics::default()
        };

        assert!(open_transient_statistics(&mut host));

        assert_eq!(host.opened.len(), 1);
        assert_eq!(host.opened[0].0, STATISTICS_VIEWER);
        assert!(host.opened[0].1.ends_with(STATISTICS_EXTENSION));
    }

    #[test]
    fn a_missing_statistics_file_is_not_reported() {
        let mut host = Statistics::default();

        assert!(!open_transient_statistics(&mut host));
        assert!(host.opened.is_empty());
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum SuiteStep {
        Ensure,
        Show,
        New,
        Build,
        Save,
        Repaint,
    }

    #[derive(Debug, Default)]
    struct Suite {
        accept: bool,
        steps: Vec<SuiteStep>,
    }

    impl ToolSuiteHost for Suite {
        fn ensure_windows(&mut self, _suite: ToolSuite) {
            self.steps.push(SuiteStep::Ensure);
        }

        fn show_main_window(&mut self, _suite: ToolSuite) -> bool {
            self.steps.push(SuiteStep::Show);
            self.accept
        }

        fn new_schematic(&mut self) {
            self.steps.push(SuiteStep::New);
        }

        fn build_result(&mut self) {
            self.steps.push(SuiteStep::Build);
        }

        fn save_settings(&mut self) {
            self.steps.push(SuiteStep::Save);
        }

        fn repaint_canvas(&mut self) {
            self.steps.push(SuiteStep::Repaint);
        }
    }

    #[test]
    fn the_logic_designer_only_opens_its_windows() {
        let mut host = Suite {
            accept: true,
            ..Suite::default()
        };

        assert!(!open_tool_suite(ToolSuite::LogicDesign, &mut host));

        assert_eq!(host.steps, [SuiteStep::Ensure, SuiteStep::Show]);
    }

    #[test]
    fn the_new_filter_designer_starts_a_fresh_sheet_before_building() {
        let mut host = Suite {
            accept: true,
            ..Suite::default()
        };

        assert!(open_tool_suite(ToolSuite::FilterDesignNew, &mut host));

        assert_eq!(
            host.steps,
            [
                SuiteStep::Ensure,
                SuiteStep::Show,
                SuiteStep::New,
                SuiteStep::Build,
                SuiteStep::Save,
                SuiteStep::Repaint,
            ]
        );
    }

    #[test]
    fn a_cancelled_filter_designer_still_repaints() {
        let mut host = Suite::default();

        assert!(!open_tool_suite(ToolSuite::FilterDesignNew, &mut host));

        assert_eq!(
            host.steps,
            [SuiteStep::Ensure, SuiteStep::Show, SuiteStep::Repaint]
        );
    }

    #[derive(Debug, Default)]
    struct Fpga {
        chosen: Option<String>,
        remembered: Vec<String>,
        downloaded: Vec<String>,
    }

    impl FpgaConfigHost for Fpga {
        fn choose_bitstream(&mut self) -> Option<String> {
            self.chosen.clone()
        }

        fn directory_of(&mut self, path: &str) -> String {
            path.rsplit_once('\\')
                .map_or_else(String::new, |(dir, _)| dir.to_owned())
        }

        fn remember_directory(&mut self, directory: &str) {
            self.remembered.push(directory.to_owned());
        }

        fn download(&mut self, path: &str) {
            self.downloaded.push(path.to_owned());
        }
    }

    #[test]
    fn the_chooser_directory_is_remembered_before_the_download() {
        let mut host = Fpga {
            chosen: Some(r"C:\fpga\top.bit".to_owned()),
            ..Fpga::default()
        };

        assert!(configure_fpga(&mut host));

        assert_eq!(host.remembered, [r"C:\fpga".to_owned()]);
        assert_eq!(host.downloaded, [r"C:\fpga\top.bit".to_owned()]);
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum TitleStep {
        Create,
        Add,
        Changed,
        Select,
        Place,
        Draw,
    }

    #[derive(Debug, Default)]
    struct TitleBlock {
        chosen: Option<String>,
        steps: Vec<TitleStep>,
    }

    impl TitleBlockHost for TitleBlock {
        fn choose_title_block(&mut self) -> Option<String> {
            self.chosen.clone()
        }

        fn create_title_block(&mut self, _path: &str) -> ObjectHandle {
            self.steps.push(TitleStep::Create);
            ObjectHandle(1)
        }

        fn add_to_document(&mut self, _object: ObjectHandle) {
            self.steps.push(TitleStep::Add);
        }

        fn mark_document_changed(&mut self) {
            self.steps.push(TitleStep::Changed);
        }

        fn select_only(&mut self, _object: ObjectHandle) {
            self.steps.push(TitleStep::Select);
        }

        fn place_at_origin(&mut self, _object: ObjectHandle) {
            self.steps.push(TitleStep::Place);
        }

        fn draw_and_finish(&mut self, _object: ObjectHandle) {
            self.steps.push(TitleStep::Draw);
        }
    }

    #[test]
    fn a_title_block_goes_straight_to_the_origin() {
        let mut host = TitleBlock {
            chosen: Some("frame.tsm".to_owned()),
            ..TitleBlock::default()
        };

        assert!(insert_title_block(&mut host));

        assert_eq!(
            host.steps,
            [
                TitleStep::Create,
                TitleStep::Add,
                TitleStep::Changed,
                TitleStep::Select,
                TitleStep::Place,
                TitleStep::Draw,
            ]
        );
    }

    #[derive(Debug, Default)]
    struct CloudDownload {
        chosen: Option<String>,
        opens: bool,
        failures: Vec<String>,
        local: Vec<String>,
    }

    impl CloudDownloadHost for CloudDownload {
        fn choose_cloud_document(&mut self) -> Option<String> {
            self.chosen.clone()
        }

        fn open_downloaded(&mut self, _name: &str) -> bool {
            self.opens
        }

        fn report_failure(&mut self, name: &str) {
            self.failures.push(name.to_owned());
        }

        fn mark_document_changed(&mut self) {}

        fn adopt_document(&mut self) {}

        fn set_local_name(&mut self, name: &str) {
            self.local.push(name.to_owned());
        }

        fn refresh_editor(&mut self) {}
    }

    #[test]
    fn a_downloaded_circuit_is_named_with_the_recovered_extension() {
        let mut host = CloudDownload {
            chosen: Some("Amplifier".to_owned()),
            opens: true,
            ..CloudDownload::default()
        };

        assert!(download_from_cloud(&mut host));

        assert_eq!(host.local, ["Amplifier.CLOUDTSC".to_owned()]);
        assert!(host.failures.is_empty());
    }

    #[test]
    fn a_download_that_cannot_be_opened_is_reported() {
        let mut host = CloudDownload {
            chosen: Some("Amplifier".to_owned()),
            ..CloudDownload::default()
        };

        assert!(!download_from_cloud(&mut host));

        assert_eq!(host.failures, ["Amplifier".to_owned()]);
    }

    #[derive(Debug, Default)]
    struct SaveAll {
        unchanged: bool,
        count: i32,
        seen: Vec<i32>,
        dirty: Vec<i32>,
        saved: Vec<i32>,
        restores: usize,
    }

    impl SaveAllHost for SaveAll {
        fn settings_unchanged(&mut self) -> bool {
            self.unchanged
        }

        fn mark_document_changed(&mut self) {}

        fn store_settings(&mut self) {}

        fn document_count(&mut self) -> i32 {
            self.count
        }

        fn already_saved(&mut self, index: i32) -> bool {
            self.seen.contains(&index)
        }

        fn mark_saved(&mut self, index: i32) {
            self.seen.push(index);
        }

        fn needs_saving(&mut self, index: i32) -> bool {
            self.dirty.contains(&index)
        }

        fn save_document(&mut self, index: i32) {
            self.saved.push(index);
        }

        fn restore_settings(&mut self) {
            self.restores += 1;
        }
    }

    #[test]
    fn save_all_saves_only_the_documents_that_need_it() {
        let mut host = SaveAll {
            unchanged: true,
            count: 4,
            dirty: vec![1, 3],
            ..SaveAll::default()
        };

        assert_eq!(save_all(&mut host), 2);

        assert_eq!(host.saved, [1, 3]);
        assert_eq!(host.restores, 1);
    }

    #[test]
    fn save_all_restores_the_editor_settings_even_with_nothing_to_save() {
        let mut host = SaveAll {
            unchanged: true,
            count: 2,
            ..SaveAll::default()
        };

        assert_eq!(save_all(&mut host), 0);
        assert_eq!(host.restores, 1);
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum LanguageStep {
        Check,
        Set(String),
        Load,
        Captions,
        Setting(String, String),
        Script(String),
    }

    #[derive(Debug, Default)]
    struct Language {
        code: String,
        steps: Vec<LanguageStep>,
    }

    impl LanguageHost for Language {
        fn check_entry(&mut self) {
            self.steps.push(LanguageStep::Check);
        }

        fn entry_language_code(&mut self) -> String {
            self.code.clone()
        }

        fn set_language_code(&mut self, code: &str) {
            self.steps.push(LanguageStep::Set(code.to_owned()));
        }

        fn load_language(&mut self) {
            self.steps.push(LanguageStep::Load);
        }

        fn reapply_captions(&mut self) {
            self.steps.push(LanguageStep::Captions);
        }

        fn write_setting(&mut self, _section: &str, key: &str, value: &str) {
            self.steps
                .push(LanguageStep::Setting(key.to_owned(), value.to_owned()));
        }

        fn record_script(&mut self, call: &str) {
            self.steps.push(LanguageStep::Script(call.to_owned()));
        }
    }

    #[test]
    fn a_language_change_is_applied_written_and_recorded() {
        let mut host = Language {
            code: "DEU".to_owned(),
            ..Language::default()
        };

        assert_eq!(select_language(&mut host), "DEU");

        assert_eq!(
            host.steps,
            [
                LanguageStep::Check,
                LanguageStep::Set("DEU".to_owned()),
                LanguageStep::Load,
                LanguageStep::Captions,
                LanguageStep::Setting(LANGUAGE_SETTINGS_KEY.to_owned(), "DEU".to_owned()),
                LanguageStep::Script("SetLanguage(DEU".to_owned()),
            ]
        );
    }

    #[derive(Debug, Default)]
    struct Unlock {
        locked: bool,
        stored: String,
        typed: Option<String>,
        cleared: usize,
        failures: Vec<String>,
    }

    impl BlockUnlockHost for Unlock {
        fn selection_is_locked(&mut self) -> bool {
            self.locked
        }

        fn stored_password(&mut self) -> String {
            self.stored.clone()
        }

        fn ask_password(&mut self, _caption: &str, _prompt: &str) -> Option<String> {
            self.typed.clone()
        }

        fn clear_lock(&mut self) {
            self.cleared += 1;
        }

        fn mark_document_changed(&mut self) {}

        fn report_failure(&mut self, message: &str) {
            self.failures.push(message.to_owned());
        }
    }

    #[test]
    fn the_unlock_password_is_compared_case_insensitively() {
        let mut host = Unlock {
            locked: true,
            stored: "Secret".to_owned(),
            typed: Some("sECRET".to_owned()),
            ..Unlock::default()
        };

        assert!(unlock_block(&mut host));

        assert_eq!(host.cleared, 1);
        assert!(host.failures.is_empty());
    }

    #[test]
    fn a_wrong_password_is_reported_but_a_blank_one_is_not() {
        let mut wrong = Unlock {
            locked: true,
            stored: "Secret".to_owned(),
            typed: Some("other".to_owned()),
            ..Unlock::default()
        };
        assert!(!unlock_block(&mut wrong));
        assert_eq!(wrong.failures, [UNLOCK_FAILED_MESSAGE.to_owned()]);

        let mut blank = Unlock {
            locked: true,
            stored: "Secret".to_owned(),
            typed: Some("   ".to_owned()),
            ..Unlock::default()
        };
        assert!(!unlock_block(&mut blank));
        assert!(blank.failures.is_empty());
    }

    #[test]
    fn the_unlock_failure_message_keeps_its_carriage_return() {
        assert!(UNLOCK_FAILED_MESSAGE.contains('\r'));
        assert!(!UNLOCK_FAILED_MESSAGE.contains('\n'));
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum OptionStep {
        Reapply,
        All,
        Rack,
        Fallback,
        Diagram,
    }

    #[derive(Debug, Default)]
    struct Options {
        before: String,
        after: String,
        accept: bool,
        loads: bool,
        queries: usize,
        steps: Vec<OptionStep>,
    }

    impl EditorOptionsHost for Options {
        fn current_scheme(&mut self) -> String {
            self.queries += 1;
            if self.queries == 1 {
                self.before.clone()
            } else {
                self.after.clone()
            }
        }

        fn show_options(&mut self) -> bool {
            self.accept
        }

        fn reapply_options(&mut self) {
            self.steps.push(OptionStep::Reapply);
        }

        fn reapply_to_all_windows(&mut self) {
            self.steps.push(OptionStep::All);
        }

        fn load_scheme(&mut self, _scheme: &str) -> bool {
            self.loads
        }

        fn repaint_rack(&mut self) {
            self.steps.push(OptionStep::Rack);
        }

        fn repaint_with_fallback(&mut self) {
            self.steps.push(OptionStep::Fallback);
        }

        fn refresh_diagram_window(&mut self) {
            self.steps.push(OptionStep::Diagram);
        }
    }

    #[test]
    fn an_unchanged_scheme_only_repaints_the_rack() {
        let mut host = Options {
            before: "Dark".to_owned(),
            after: "Dark".to_owned(),
            accept: true,
            ..Options::default()
        };

        assert!(edit_editor_options(&mut host));

        assert_eq!(
            host.steps,
            [OptionStep::Reapply, OptionStep::All, OptionStep::Rack]
        );
    }

    #[test]
    fn a_scheme_that_will_not_load_falls_back_and_repaints_everything() {
        let mut host = Options {
            before: "Dark".to_owned(),
            after: "Missing".to_owned(),
            accept: true,
            ..Options::default()
        };

        assert!(edit_editor_options(&mut host));

        assert_eq!(
            host.steps,
            [
                OptionStep::Reapply,
                OptionStep::All,
                OptionStep::Fallback,
                OptionStep::Rack,
                OptionStep::Diagram,
            ]
        );
    }

    #[test]
    fn a_cancelled_options_dialog_changes_nothing() {
        let mut host = Options::default();

        assert!(!edit_editor_options(&mut host));
        assert!(host.steps.is_empty());
    }

    #[derive(Debug, Default)]
    struct OpenDocs {
        files: Option<Vec<String>>,
        filter: i32,
        netlists: Vec<String>,
        schematics: Vec<String>,
        remembered: Vec<String>,
        clears: usize,
    }

    impl OpenDocumentHost for OpenDocs {
        fn choose_files(&mut self) -> Option<Vec<String>> {
            self.files.clone()
        }

        fn filter_index(&mut self) -> i32 {
            self.filter
        }

        fn open_as_netlist(&mut self, path: &str) {
            self.netlists.push(path.to_owned());
        }

        fn open_as_schematic(&mut self, path: &str) {
            self.schematics.push(path.to_owned());
        }

        fn remember_directory(&mut self, path: &str) {
            self.remembered.push(path.to_owned());
        }

        fn clear_chooser(&mut self) {
            self.clears += 1;
        }
    }

    #[test]
    fn every_chosen_schematic_is_opened() {
        let mut host = OpenDocs {
            files: Some(vec!["a.tsc".to_owned(), "b.tsc".to_owned()]),
            ..OpenDocs::default()
        };

        assert_eq!(open_documents(&mut host), 2);

        assert_eq!(host.schematics.len(), 2);
        assert_eq!(host.remembered, ["a.tsc".to_owned()]);
        assert_eq!(host.clears, 1);
    }

    #[test]
    fn the_netlist_filter_opens_only_the_first_file() {
        let mut host = OpenDocs {
            files: Some(vec!["a.cir".to_owned(), "b.cir".to_owned()]),
            filter: OPEN_NETLIST_FILTER_INDEX,
            ..OpenDocs::default()
        };

        assert_eq!(open_documents(&mut host), 1);

        assert_eq!(host.netlists, ["a.cir".to_owned()]);
        assert!(host.schematics.is_empty());
    }

    #[test]
    fn a_cancelled_open_dialog_opens_nothing() {
        let mut host = OpenDocs::default();

        assert_eq!(open_documents(&mut host), 0);
        assert_eq!(host.clears, 0);
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum RowStep {
        Glyph(bool, (i32, i32)),
        Text((i32, i32), String),
    }

    #[derive(Debug, Default)]
    struct Rows {
        glyph: bool,
        alternate: bool,
        steps: Vec<RowStep>,
    }

    impl ListCellPainterHost for Rows {
        fn row_has_glyph(&mut self, _row: i32) -> bool {
            self.glyph
        }

        fn row_uses_alternate_glyph(&mut self, _row: i32) -> bool {
            self.alternate
        }

        fn glyph_size(&mut self, _alternate: bool) -> (i32, i32) {
            (16, 16)
        }

        fn draw_glyph(&mut self, alternate: bool, at: (i32, i32)) {
            self.steps.push(RowStep::Glyph(alternate, at));
        }

        fn row_text(&mut self, row: i32) -> String {
            format!("row {row}")
        }

        fn draw_text(&mut self, at: (i32, i32), text: &str) {
            self.steps.push(RowStep::Text(at, text.to_owned()));
        }
    }

    #[test]
    fn a_row_with_a_glyph_puts_it_two_pixels_in() {
        let mut host = Rows {
            glyph: true,
            ..Rows::default()
        };

        assert!(draw_list_row(1, (10, 20, 200, 40), &mut host));

        assert_eq!(
            host.steps,
            [
                RowStep::Glyph(false, (12, 20)),
                RowStep::Text((30, 20), "row 1".to_owned()),
            ]
        );
    }

    #[test]
    fn a_row_without_a_glyph_is_still_indented_as_if_it_had_one() {
        let mut host = Rows::default();

        assert!(!draw_list_row(1, (10, 20, 200, 40), &mut host));

        assert_eq!(host.steps, [RowStep::Text((30, 20), "row 1".to_owned())]);
    }
}

mod command_batch_tests {
    use super::*;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum RackStep {
        Post((i32, i32)),
        Redraw(i32, u8),
    }

    #[derive(Debug, Default)]
    struct Rack {
        running: bool,
        hot: Option<i32>,
        column: i32,
        steps: Vec<RackStep>,
    }

    impl RackHoverHost for Rack {
        fn rack_command_running(&mut self) -> bool {
            self.running
        }

        fn to_canvas_point(&mut self, x: i32, y: i32) -> (i32, i32) {
            (x + 1, y + 2)
        }

        fn post_canvas_move(&mut self, _message: u16, at: (i32, i32)) {
            self.steps.push(RackStep::Post(at));
        }

        fn column_at(&mut self, _x: i32, _y: i32) -> i32 {
            self.column
        }

        fn hot_column(&mut self) -> Option<i32> {
            self.hot
        }

        fn redraw_column(&mut self, column: i32, state: u8) {
            self.steps.push(RackStep::Redraw(column, state));
        }
    }

    #[test]
    fn a_drag_out_of_the_rack_is_forwarded_to_the_canvas() {
        let mut host = Rack {
            running: true,
            ..Rack::default()
        };

        assert!(part_grid_moved(10, 20, &mut host));

        assert_eq!(host.steps, [RackStep::Post((11, 22))]);
    }

    #[test]
    fn moving_between_cells_redraws_only_those_two() {
        let mut host = Rack {
            hot: Some(2),
            column: 5,
            ..Rack::default()
        };

        assert!(!part_grid_moved(10, 20, &mut host));

        assert_eq!(
            host.steps,
            [
                RackStep::Redraw(2, LEAVING_CELL_STATE),
                RackStep::Redraw(5, ENTERING_CELL_STATE),
            ]
        );
    }

    #[test]
    fn moving_inside_one_cell_redraws_only_it() {
        let mut host = Rack {
            hot: Some(5),
            column: 5,
            ..Rack::default()
        };

        assert!(!part_grid_moved(10, 20, &mut host));

        assert_eq!(host.steps, [RackStep::Redraw(5, ENTERING_CELL_STATE)]);
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum DigitalStep {
        Prepare,
        Fallback,
        NotAllowed,
        Abandon,
        Run,
        Record,
    }

    #[derive(Debug, Default)]
    struct Digital {
        engine: bool,
        supported: bool,
        steps: Vec<DigitalStep>,
    }

    impl DigitalAnalysisHost for Digital {
        fn prepare(&mut self) {
            self.steps.push(DigitalStep::Prepare);
        }

        fn engine_available(&mut self) -> bool {
            self.engine
        }

        fn run_unavailable_fallback(&mut self) {
            self.steps.push(DigitalStep::Fallback);
        }

        fn circuit_supported(&mut self) -> bool {
            self.supported
        }

        fn report_not_allowed(&mut self, _key: &str) {
            self.steps.push(DigitalStep::NotAllowed);
        }

        fn abandon(&mut self) {
            self.steps.push(DigitalStep::Abandon);
        }

        fn run(&mut self) {
            self.steps.push(DigitalStep::Run);
        }

        fn record_last_command(&mut self, _name: &str) {
            self.steps.push(DigitalStep::Record);
        }
    }

    #[test]
    fn an_unsupported_circuit_is_refused_with_the_recovered_message() {
        let mut host = Digital {
            engine: true,
            ..Digital::default()
        };

        assert!(!run_digital_transient(&mut host));

        assert_eq!(
            host.steps,
            [
                DigitalStep::Prepare,
                DigitalStep::NotAllowed,
                DigitalStep::Abandon
            ]
        );
    }

    #[test]
    fn a_build_without_the_engine_takes_the_fallback() {
        let mut host = Digital {
            supported: true,
            ..Digital::default()
        };

        assert!(!run_digital_transient(&mut host));

        assert_eq!(host.steps, [DigitalStep::Prepare, DigitalStep::Fallback]);
    }

    #[test]
    fn a_supported_circuit_runs_and_records_itself() {
        let mut host = Digital {
            engine: true,
            supported: true,
            ..Digital::default()
        };

        assert!(run_digital_transient(&mut host));

        assert_eq!(
            host.steps,
            [DigitalStep::Prepare, DigitalStep::Run, DigitalStep::Record]
        );
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum PowerStep {
        Arm(PowerRole),
        Invalidate(i32),
        Set(i32, PowerRole),
        Changed,
    }

    #[derive(Debug, Default)]
    struct Power {
        selected: bool,
        count: i32,
        takes: Vec<i32>,
        steps: Vec<PowerStep>,
    }

    impl PowerRoleHost for Power {
        fn anything_selected(&mut self) -> bool {
            self.selected
        }

        fn arm_role_picker(&mut self, role: PowerRole) {
            self.steps.push(PowerStep::Arm(role));
        }

        fn object_count(&mut self) -> i32 {
            self.count
        }

        fn object_takes_power_role(&mut self, index: i32) -> bool {
            self.takes.contains(&index)
        }

        fn invalidate_object(&mut self, index: i32) {
            self.steps.push(PowerStep::Invalidate(index));
        }

        fn set_object_role(&mut self, index: i32, role: PowerRole) {
            self.steps.push(PowerStep::Set(index, role));
        }

        fn mark_document_changed(&mut self) {
            self.steps.push(PowerStep::Changed);
        }
    }

    #[test]
    fn with_nothing_selected_the_role_arms_a_picker() {
        let mut host = Power::default();

        assert!(!assign_power_role(PowerRole::Sink, &mut host));

        assert_eq!(host.steps, [PowerStep::Arm(PowerRole::Sink)]);
    }

    #[test]
    fn each_changed_object_is_invalidated_on_both_sides() {
        let mut host = Power {
            selected: true,
            count: 3,
            takes: vec![1],
            ..Power::default()
        };

        assert!(assign_power_role(PowerRole::Source, &mut host));

        assert_eq!(
            host.steps,
            [
                PowerStep::Invalidate(1),
                PowerStep::Set(1, PowerRole::Source),
                PowerStep::Invalidate(1),
                PowerStep::Changed,
            ]
        );
    }

    #[test]
    fn a_selection_with_nothing_that_takes_a_role_changes_nothing() {
        let mut host = Power {
            selected: true,
            count: 3,
            ..Power::default()
        };

        assert!(!assign_power_role(PowerRole::Loss, &mut host));
        assert!(host.steps.is_empty());
    }

    #[derive(Debug, Default)]
    struct SelectionEdit {
        selected: Option<i32>,
        rows: i32,
        edited: Option<(i32, String)>,
        seeds: Vec<(i32, String)>,
        written: Vec<(i32, i32, String)>,
    }

    impl SelectionEditHost for SelectionEdit {
        fn selected_row(&mut self) -> Option<i32> {
            self.selected
        }

        fn row_count(&mut self) -> i32 {
            self.rows
        }

        fn row_contents(&mut self, row: i32) -> (i32, String) {
            (row, format!("row {row}"))
        }

        fn show_editor(&mut self, kind: i32, text: &str) -> Option<(i32, String)> {
            self.seeds.push((kind, text.to_owned()));
            self.edited.clone()
        }

        fn set_row(&mut self, row: i32, kind: i32, text: &str) {
            self.written.push((row, kind, text.to_owned()));
        }

        fn refresh(&mut self) {}
    }

    #[test]
    fn the_edit_dialog_is_seeded_with_the_row_it_edits() {
        let mut host = SelectionEdit {
            selected: Some(2),
            rows: 4,
            edited: Some((9, "new".to_owned())),
            ..SelectionEdit::default()
        };

        assert!(edit_exam_selection(&mut host));

        assert_eq!(host.seeds, [(2, "row 2".to_owned())]);
        assert_eq!(host.written, [(2, 9, "new".to_owned())]);
    }

    #[test]
    fn a_stale_selection_edits_nothing() {
        let mut host = SelectionEdit {
            selected: Some(9),
            rows: 4,
            ..SelectionEdit::default()
        };

        assert!(!edit_exam_selection(&mut host));
        assert!(host.seeds.is_empty());
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum PropStep {
        OwnEditor,
        Begin,
        Show(bool),
        Discard,
        Commit,
        Changed,
        Redraw,
        Enter,
    }

    #[derive(Debug, Default)]
    #[allow(clippy::struct_excessive_bools)]
    struct Props {
        blocked: bool,
        overridden: bool,
        selected: Option<ObjectHandle>,
        under: Option<ObjectHandle>,
        own_editor: bool,
        accept: bool,
        enters: bool,
        steps: Vec<PropStep>,
    }

    impl PropertiesHost for Props {
        fn editing_blocked(&mut self) -> bool {
            self.blocked
        }

        fn guard_overridden(&mut self) -> bool {
            self.overridden
        }

        fn selected_object(&mut self) -> Option<ObjectHandle> {
            self.selected
        }

        fn object_under_pointer(&mut self) -> Option<ObjectHandle> {
            self.under
        }

        fn opens_own_editor(&mut self, _object: ObjectHandle) -> bool {
            self.own_editor
        }

        fn open_own_editor(&mut self, _object: ObjectHandle) {
            self.steps.push(PropStep::OwnEditor);
        }

        fn begin_undo_record(&mut self, _object: ObjectHandle) {
            self.steps.push(PropStep::Begin);
        }

        fn show_properties(&mut self, _object: ObjectHandle, from_menu: bool) -> bool {
            self.steps.push(PropStep::Show(from_menu));
            self.accept
        }

        fn discard_undo_record(&mut self) {
            self.steps.push(PropStep::Discard);
        }

        fn commit_undo_record(&mut self) {
            self.steps.push(PropStep::Commit);
        }

        fn mark_document_changed(&mut self) {
            self.steps.push(PropStep::Changed);
        }

        fn redraw_object(&mut self, _object: ObjectHandle) {
            self.steps.push(PropStep::Redraw);
        }

        fn enters_after_edit(&mut self) -> bool {
            self.enters
        }

        fn enter_object(&mut self) {
            self.steps.push(PropStep::Enter);
        }
    }

    #[test]
    fn properties_edits_the_selection_and_commits_one_undo_step() {
        let mut host = Props {
            selected: Some(ObjectHandle(1)),
            accept: true,
            ..Props::default()
        };

        assert!(edit_properties(true, &mut host));

        assert_eq!(
            host.steps,
            [
                PropStep::Begin,
                PropStep::Show(true),
                PropStep::Changed,
                PropStep::Commit,
                PropStep::Redraw,
            ]
        );
    }

    #[test]
    fn a_cancelled_property_dialog_leaves_no_undo_step() {
        let mut host = Props {
            selected: Some(ObjectHandle(1)),
            ..Props::default()
        };

        assert!(!edit_properties(false, &mut host));

        assert_eq!(
            host.steps,
            [PropStep::Begin, PropStep::Show(false), PropStep::Discard]
        );
    }

    #[test]
    fn a_macro_with_its_own_editor_skips_the_property_dialog() {
        let mut host = Props {
            selected: Some(ObjectHandle(1)),
            own_editor: true,
            accept: true,
            ..Props::default()
        };

        assert!(!edit_properties(true, &mut host));

        assert_eq!(host.steps, [PropStep::OwnEditor]);
    }

    #[test]
    fn properties_falls_back_to_the_object_under_the_pointer() {
        let mut host = Props {
            under: Some(ObjectHandle(2)),
            accept: true,
            ..Props::default()
        };

        assert!(edit_properties(true, &mut host));
        assert!(host.steps.contains(&PropStep::Commit));
    }

    #[test]
    fn a_blocked_editor_can_still_edit_when_the_guard_is_overridden() {
        let mut blocked = Props {
            blocked: true,
            selected: Some(ObjectHandle(1)),
            accept: true,
            ..Props::default()
        };
        assert!(!edit_properties(true, &mut blocked));

        let mut overridden = Props {
            blocked: true,
            overridden: true,
            selected: Some(ObjectHandle(1)),
            accept: true,
            ..Props::default()
        };
        assert!(edit_properties(true, &mut overridden));
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum PcbStep {
        Retry,
        Stop,
        Setup,
        Netlist,
        Launch,
    }

    #[derive(Debug, Default)]
    #[allow(clippy::struct_excessive_bools)]
    struct Pcb {
        running: bool,
        ready: bool,
        accept: bool,
        netlist: bool,
        steps: Vec<PcbStep>,
    }

    impl PcbDesignerHost for Pcb {
        fn already_running(&mut self) -> bool {
            self.running
        }

        fn ready(&mut self) -> bool {
            self.ready
        }

        fn retry_later(&mut self) {
            self.steps.push(PcbStep::Retry);
        }

        fn stop_analysis(&mut self, _script: &str) {
            self.steps.push(PcbStep::Stop);
        }

        fn show_setup(&mut self) -> bool {
            self.steps.push(PcbStep::Setup);
            self.accept
        }

        fn write_netlist(&mut self, _extension: &str) -> bool {
            self.steps.push(PcbStep::Netlist);
            self.netlist
        }

        fn launch(&mut self) {
            self.steps.push(PcbStep::Launch);
        }
    }

    #[test]
    fn an_editor_that_is_not_ready_re_queues_the_pcb_designer() {
        let mut host = Pcb::default();

        assert!(!start_pcb_designer(&mut host));

        assert_eq!(host.steps, [PcbStep::Retry]);
    }

    #[test]
    fn a_netlist_that_cannot_be_written_stops_the_launch() {
        let mut host = Pcb {
            ready: true,
            accept: true,
            ..Pcb::default()
        };

        assert!(!start_pcb_designer(&mut host));

        assert_eq!(
            host.steps,
            [PcbStep::Stop, PcbStep::Setup, PcbStep::Netlist]
        );
    }

    #[test]
    fn the_pcb_designer_stops_the_analysis_before_it_takes_over() {
        let mut host = Pcb {
            ready: true,
            accept: true,
            netlist: true,
            ..Pcb::default()
        };

        assert!(start_pcb_designer(&mut host));

        assert_eq!(
            host.steps,
            [
                PcbStep::Stop,
                PcbStep::Setup,
                PcbStep::Netlist,
                PcbStep::Launch
            ]
        );
    }

    #[derive(Debug, Default)]
    struct Converters {
        chosen: Option<Vec<String>>,
        analyses: i32,
        opened: Vec<String>,
        runs: usize,
        repaints: usize,
    }

    impl ConverterHost for Converters {
        fn choose_converters(&mut self) -> Option<Vec<String>> {
            self.chosen.clone()
        }

        fn open_circuit(&mut self, path: &str) {
            self.opened.push(path.to_owned());
        }

        fn collect_analyses(&mut self) -> i32 {
            self.analyses
        }

        fn run_analyses(&mut self) {
            self.runs += 1;
        }

        fn repaint_canvas(&mut self) {
            self.repaints += 1;
        }
    }

    #[test]
    fn every_chosen_converter_is_opened_and_analysed() {
        let mut host = Converters {
            chosen: Some(vec!["buck.tsc".to_owned(), "boost.tsc".to_owned()]),
            analyses: 2,
            ..Converters::default()
        };

        assert_eq!(open_converters(&mut host), 2);

        assert_eq!(host.opened.len(), 2);
        assert_eq!(host.runs, 2);
        assert_eq!(host.repaints, 1);
    }

    #[test]
    fn a_converter_with_no_analyses_is_still_opened() {
        let mut host = Converters {
            chosen: Some(vec!["buck.tsc".to_owned()]),
            ..Converters::default()
        };

        assert_eq!(open_converters(&mut host), 1);
        assert_eq!(host.runs, 0);
    }

    #[derive(Debug, Default)]
    struct Replay {
        last: Option<String>,
        names: Vec<String>,
        invoked: Vec<usize>,
    }

    impl ReplayHost for Replay {
        fn last_command(&mut self) -> Option<String> {
            self.last.clone()
        }

        fn command_names(&mut self) -> Vec<String> {
            self.names.clone()
        }

        fn invoke_command(&mut self, index: usize) {
            self.invoked.push(index);
        }
    }

    #[test]
    fn the_replay_matches_a_published_method_by_name() {
        let mut host = Replay {
            last: Some("NoiseClick".to_owned()),
            names: vec![
                "SomethingElse".to_owned(),
                "NoiseClick".to_owned(),
                "Another".to_owned(),
            ],
            ..Replay::default()
        };

        assert_eq!(run_last_simulation(&mut host), 1);
        assert_eq!(host.invoked, [1]);
    }

    #[test]
    fn nothing_recorded_means_nothing_to_replay() {
        let mut host = Replay {
            names: vec!["NoiseClick".to_owned()],
            ..Replay::default()
        };

        assert_eq!(run_last_simulation(&mut host), 0);
        assert!(host.invoked.is_empty());
    }

    #[test]
    fn the_whole_list_is_walked_even_after_a_match() {
        let mut host = Replay {
            last: Some("Dup".to_owned()),
            names: vec!["Dup".to_owned(), "Dup".to_owned()],
            ..Replay::default()
        };

        assert_eq!(run_last_simulation(&mut host), 2);
    }

    #[test]
    fn each_picture_filter_names_its_own_extension() {
        for (index, extension) in [
            (1, ".EMF"),
            (2, ".BMP"),
            (3, ".JPG"),
            (4, ".GIF"),
            (5, ".PNG"),
        ] {
            let format = PictureFormat::from_filter_index(index).expect("a known filter");
            assert_eq!(format.extension(), extension);
        }
        assert_eq!(PictureFormat::from_filter_index(6), None);
    }

    #[test]
    fn changing_the_filter_keeps_the_typed_stem() {
        assert_eq!(picture_file_name("circuit.EMF", 5), "circuit.PNG");
        assert_eq!(picture_file_name("circuit", 2), "circuit.BMP");
    }

    #[test]
    fn an_unknown_filter_leaves_the_name_untouched() {
        assert_eq!(picture_file_name("circuit.EMF", 9), "circuit.EMF");
    }

    #[derive(Debug, Default)]
    struct Picture {
        name: String,
        filter: i32,
        written: Vec<String>,
        synced: Vec<String>,
    }

    impl PictureExportHost for Picture {
        fn current_name(&mut self) -> String {
            self.name.clone()
        }

        fn filter_index(&mut self) -> i32 {
            self.filter
        }

        fn set_name(&mut self, name: &str) {
            self.written.push(name.to_owned());
        }

        fn sync_dialog_control(&mut self, name: &str) {
            self.synced.push(name.to_owned());
        }
    }

    #[test]
    fn the_new_name_is_written_to_both_places() {
        let mut host = Picture {
            name: "sheet.EMF".to_owned(),
            filter: 4,
            ..Picture::default()
        };

        assert_eq!(picture_type_changed(&mut host), "sheet.GIF");

        assert_eq!(host.written, ["sheet.GIF".to_owned()]);
        assert_eq!(host.synced, ["sheet.GIF".to_owned()]);
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum ModeStep {
        Prepare,
        Set(bool),
        Start,
        Retry,
        Restore,
        TearDown,
        Cancel,
        Refresh,
    }

    #[derive(Debug, Default)]
    #[allow(clippy::struct_excessive_bools)]
    struct Mode {
        pressed: bool,
        analysis: bool,
        can_leave: bool,
        probe: bool,
        scripting: bool,
        ready: bool,
        steps: Vec<ModeStep>,
    }

    impl InteractiveModeHost2 for Mode {
        fn button_pressed(&mut self) -> bool {
            self.pressed
        }

        fn analysis_running(&mut self) -> bool {
            self.analysis
        }

        fn leave_interactive(&mut self) -> bool {
            self.can_leave
        }

        fn restore_button(&mut self) {
            self.steps.push(ModeStep::Restore);
        }

        fn tear_down(&mut self) {
            self.steps.push(ModeStep::TearDown);
        }

        fn set_interactive(&mut self, active: bool) {
            self.steps.push(ModeStep::Set(active));
        }

        fn probe_command_installed(&mut self) -> bool {
            self.probe
        }

        fn cancel_active_command(&mut self) {
            self.steps.push(ModeStep::Cancel);
        }

        fn prepare_objects(&mut self) {
            self.steps.push(ModeStep::Prepare);
        }

        fn scripting_active(&mut self) -> bool {
            self.scripting
        }

        fn ready_to_start(&mut self) -> bool {
            self.ready
        }

        fn retry_later(&mut self) {
            self.steps.push(ModeStep::Retry);
        }

        fn start_interactive(&mut self) {
            self.steps.push(ModeStep::Start);
        }

        fn refresh_command_states(&mut self) {
            self.steps.push(ModeStep::Refresh);
        }
    }

    #[test]
    fn starting_interactive_mode_prepares_the_objects_first() {
        let mut host = Mode {
            pressed: true,
            ready: true,
            ..Mode::default()
        };

        assert!(toggle_interactive_mode(&mut host));

        assert_eq!(
            host.steps,
            [
                ModeStep::Prepare,
                ModeStep::Set(true),
                ModeStep::Start,
                ModeStep::Refresh,
            ]
        );
    }

    #[test]
    fn an_editor_that_is_not_ready_re_queues_the_start() {
        let mut host = Mode {
            pressed: true,
            ..Mode::default()
        };

        assert!(toggle_interactive_mode(&mut host));
        assert!(host.steps.contains(&ModeStep::Retry));
    }

    #[test]
    fn a_running_script_skips_preparing_the_objects() {
        let mut host = Mode {
            pressed: true,
            scripting: true,
            ready: true,
            ..Mode::default()
        };

        assert!(toggle_interactive_mode(&mut host));
        assert!(!host.steps.contains(&ModeStep::Prepare));
    }

    #[test]
    fn a_refused_exit_springs_the_button_back_down() {
        let mut host = Mode {
            analysis: true,
            ..Mode::default()
        };

        assert!(toggle_interactive_mode(&mut host));

        assert_eq!(host.steps, [ModeStep::Restore]);
    }

    #[test]
    fn leaving_interactive_mode_cancels_an_armed_probe() {
        let mut host = Mode {
            analysis: true,
            can_leave: true,
            probe: true,
            ..Mode::default()
        };

        assert!(!toggle_interactive_mode(&mut host));

        assert_eq!(
            host.steps,
            [
                ModeStep::TearDown,
                ModeStep::Set(false),
                ModeStep::Cancel,
                ModeStep::Refresh,
            ]
        );
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum FindStep {
        Pending(String, String),
        MacroPath,
        Insert(i32),
        Reveal,
    }

    #[derive(Debug, Default)]
    struct Find {
        blocked: bool,
        found: Option<i32>,
        is_macro: bool,
        explorer: bool,
        steps: Vec<FindStep>,
    }

    impl FindComponentHost for Find {
        fn editing_blocked(&mut self) -> bool {
            self.blocked
        }

        fn search(&mut self) -> Option<i32> {
            self.found
        }

        fn chosen_name(&mut self) -> String {
            "TL071".to_owned()
        }

        fn chosen_is_macro(&mut self) -> bool {
            self.is_macro
        }

        fn set_pending(&mut self, name: &str, variant: &str) {
            self.steps
                .push(FindStep::Pending(name.to_owned(), variant.to_owned()));
        }

        fn set_pending_macro_path(&mut self) {
            self.steps.push(FindStep::MacroPath);
        }

        fn insert_component(&mut self, id: i32) {
            self.steps.push(FindStep::Insert(id));
        }

        fn explorer_open(&mut self) -> bool {
            self.explorer
        }

        fn reveal_in_explorer(&mut self) {
            self.steps.push(FindStep::Reveal);
        }
    }

    #[test]
    fn a_found_part_is_armed_with_the_automatic_variant() {
        let mut host = Find {
            found: Some(42),
            ..Find::default()
        };

        assert!(find_component(&mut host));

        assert_eq!(
            host.steps,
            [
                FindStep::Pending("TL071".to_owned(), AUTOMATIC_VARIANT_NAME.to_owned()),
                FindStep::Insert(42),
            ]
        );
    }

    #[test]
    fn a_found_macro_is_inserted_as_the_macro_component() {
        let mut host = Find {
            found: Some(42),
            is_macro: true,
            explorer: true,
            ..Find::default()
        };

        assert!(find_component(&mut host));

        assert_eq!(
            host.steps,
            [
                FindStep::Pending("TL071".to_owned(), AUTOMATIC_VARIANT_NAME.to_owned()),
                FindStep::MacroPath,
                FindStep::Insert(MACRO_COMPONENT),
                FindStep::Reveal,
            ]
        );
    }

    #[test]
    fn a_cancelled_search_arms_nothing() {
        let mut host = Find::default();

        assert!(!find_component(&mut host));
        assert!(host.steps.is_empty());
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum DeleteStep {
        Code,
        Retry,
        Begin,
        Changed,
        Delete,
        Reconnect,
        Commit,
        Exam,
    }

    #[derive(Debug, Default)]
    #[allow(clippy::struct_excessive_bools)]
    struct Delete {
        code_target: bool,
        blocked: bool,
        ready: bool,
        scripting: bool,
        selected: bool,
        under_pointer: bool,
        exam: bool,
        steps: Vec<DeleteStep>,
    }

    impl DeleteHost for Delete {
        fn code_editor_target(&mut self) -> bool {
            self.code_target
        }

        fn delete_in_code_editor(&mut self) {
            self.steps.push(DeleteStep::Code);
        }

        fn editing_blocked(&mut self) -> bool {
            self.blocked
        }

        fn ready(&mut self) -> bool {
            self.ready
        }

        fn retry_later(&mut self) {
            self.steps.push(DeleteStep::Retry);
        }

        fn scripting_active(&mut self) -> bool {
            self.scripting
        }

        fn anything_selected(&mut self) -> bool {
            self.selected
        }

        fn begin_undo_record(&mut self) {
            self.steps.push(DeleteStep::Begin);
        }

        fn mark_document_changed(&mut self) {
            self.steps.push(DeleteStep::Changed);
        }

        fn delete_selection(&mut self) {
            self.steps.push(DeleteStep::Delete);
        }

        fn reconnect(&mut self) {
            self.steps.push(DeleteStep::Reconnect);
        }

        fn commit_undo_record(&mut self) {
            self.steps.push(DeleteStep::Commit);
        }

        fn deletable_object_under_pointer(&mut self) -> bool {
            self.under_pointer
        }

        fn count_against_exam(&mut self) {
            self.steps.push(DeleteStep::Exam);
        }

        fn exam_counting(&mut self) -> bool {
            self.exam
        }
    }

    #[test]
    fn deleting_a_selection_is_one_undo_step_with_a_reconnect() {
        let mut host = Delete {
            ready: true,
            selected: true,
            ..Delete::default()
        };

        assert!(delete_selection(&mut host));

        assert_eq!(
            host.steps,
            [
                DeleteStep::Begin,
                DeleteStep::Changed,
                DeleteStep::Delete,
                DeleteStep::Reconnect,
                DeleteStep::Commit,
            ]
        );
    }

    #[test]
    fn deleting_one_object_under_the_pointer_opens_no_undo_record() {
        let mut host = Delete {
            ready: true,
            under_pointer: true,
            ..Delete::default()
        };

        assert!(delete_selection(&mut host));

        assert_eq!(host.steps, [DeleteStep::Changed, DeleteStep::Reconnect]);
    }

    #[test]
    fn an_exam_counts_a_single_object_deletion() {
        let mut host = Delete {
            ready: true,
            under_pointer: true,
            exam: true,
            ..Delete::default()
        };

        assert!(delete_selection(&mut host));
        assert!(host.steps.contains(&DeleteStep::Exam));
    }

    #[test]
    fn an_editor_that_is_not_ready_re_queues_the_delete() {
        let mut host = Delete {
            selected: true,
            ..Delete::default()
        };

        assert!(!delete_selection(&mut host));
        assert_eq!(host.steps, [DeleteStep::Retry]);
    }

    #[test]
    fn delete_follows_an_open_code_editor() {
        let mut host = Delete {
            code_target: true,
            ..Delete::default()
        };

        assert!(delete_selection(&mut host));
        assert_eq!(host.steps, [DeleteStep::Code]);
    }
}

mod export_and_close_tests {
    use super::*;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum SpectrumStep {
        Create,
        Reset,
        Axes,
        Record,
    }

    #[derive(Debug, Default)]
    struct Spectrum {
        refused: bool,
        creates: bool,
        steps: Vec<SpectrumStep>,
    }

    impl FourierSpectrumHost for Spectrum {
        fn refused(&mut self) -> bool {
            self.refused
        }

        fn create_result_window(&mut self) -> bool {
            self.steps.push(SpectrumStep::Create);
            self.creates
        }

        fn reset_diagrams(&mut self) {
            self.steps.push(SpectrumStep::Reset);
        }

        fn apply_axis_settings(&mut self) {
            self.steps.push(SpectrumStep::Axes);
        }

        fn record_last_command(&mut self, _name: &str) {
            self.steps.push(SpectrumStep::Record);
        }
    }

    #[test]
    fn the_spectrum_resets_the_diagrams_after_building_its_window() {
        let mut host = Spectrum {
            creates: true,
            ..Spectrum::default()
        };

        assert!(run_fourier_spectrum(&mut host));

        assert_eq!(
            host.steps,
            [
                SpectrumStep::Create,
                SpectrumStep::Reset,
                SpectrumStep::Axes,
                SpectrumStep::Record,
            ]
        );
    }

    #[test]
    fn a_spectrum_with_no_window_still_records_its_replay_name() {
        let mut host = Spectrum::default();

        assert!(run_fourier_spectrum(&mut host));

        assert_eq!(
            host.steps,
            [
                SpectrumStep::Create,
                SpectrumStep::Reset,
                SpectrumStep::Record
            ]
        );
    }

    #[test]
    fn a_refused_spectrum_does_nothing_at_all() {
        let mut host = Spectrum {
            refused: true,
            ..Spectrum::default()
        };

        assert!(!run_fourier_spectrum(&mut host));
        assert!(host.steps.is_empty());
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum CloseStep {
        Mark,
        Queue,
        Script,
        Defer,
        Confirmed,
    }

    #[derive(Debug, Default)]
    #[allow(clippy::struct_excessive_bools, clippy::struct_field_names)]
    struct Close {
        idle: bool,
        ready: bool,
        scripting: bool,
        script_handles: bool,
        may_close: bool,
        attempts: i32,
        steps: Vec<CloseStep>,
    }

    impl CloseQueryHost for Close {
        fn mark_closing(&mut self) {
            self.steps.push(CloseStep::Mark);
        }

        fn engine_idle(&mut self) -> bool {
            self.idle
        }

        fn editor_ready(&mut self) -> bool {
            self.ready
        }

        fn queue_quit(&mut self) {
            self.steps.push(CloseStep::Queue);
        }

        fn scripting_active(&mut self) -> bool {
            self.scripting
        }

        fn record_close_attempt(&mut self) {
            self.attempts += 1;
        }

        fn close_attempts(&mut self) -> i32 {
            self.attempts
        }

        fn log_exit_script(&mut self, _script: &str) -> bool {
            self.steps.push(CloseStep::Script);
            self.script_handles
        }

        fn defer_to_script(&mut self) {
            self.steps.push(CloseStep::Defer);
        }

        fn documents_may_close(&mut self) -> bool {
            self.may_close
        }

        fn log_exit_confirmed(&mut self, _script: &str) {
            self.steps.push(CloseStep::Confirmed);
        }
    }

    #[test]
    fn a_busy_engine_refuses_the_close_and_queues_the_quit() {
        let mut host = Close::default();

        assert!(!query_close(&mut host));

        assert_eq!(host.steps, [CloseStep::Mark, CloseStep::Queue]);
    }

    #[test]
    fn an_ordinary_close_asks_the_documents_and_logs_the_exit() {
        let mut host = Close {
            idle: true,
            ready: true,
            may_close: true,
            ..Close::default()
        };

        assert!(query_close(&mut host));

        assert_eq!(host.steps, [CloseStep::Mark, CloseStep::Confirmed]);
    }

    #[test]
    fn documents_that_refuse_stop_the_close() {
        let mut host = Close {
            idle: true,
            ready: true,
            ..Close::default()
        };

        assert!(!query_close(&mut host));
        assert!(!host.steps.contains(&CloseStep::Confirmed));
    }

    #[test]
    fn a_scripted_session_refuses_its_first_close_attempt() {
        let mut host = Close {
            idle: true,
            ready: true,
            scripting: true,
            script_handles: true,
            may_close: true,
            ..Close::default()
        };

        assert!(!query_close(&mut host));
        assert_eq!(host.attempts, 1);

        assert!(query_close(&mut host));
        assert_eq!(host.attempts, SCRIPTED_CLOSE_ATTEMPTS);
    }

    #[test]
    fn a_script_that_does_not_handle_the_exit_is_deferred_to() {
        let mut host = Close {
            idle: true,
            ready: true,
            scripting: true,
            may_close: true,
            attempts: 1,
            ..Close::default()
        };

        assert!(query_close(&mut host));
        assert!(host.steps.contains(&CloseStep::Defer));
    }

    #[derive(Debug, Default)]
    struct Examples {
        files: Option<Vec<String>>,
        groups: usize,
        opened: Vec<String>,
        seeded: Vec<String>,
    }

    impl OpenExamplesHost for Examples {
        fn choose_examples(
            &mut self,
            _name: &str,
            _caption: &str,
            _filter: &str,
            groups: &[(&str, &str)],
        ) -> Option<Vec<String>> {
            self.groups = groups.len();
            self.files.clone()
        }

        fn open_example(&mut self, path: &str) {
            self.opened.push(path.to_owned());
        }

        fn seed_open_dialog(&mut self, path: &str) {
            self.seeded.push(path.to_owned());
        }
    }

    #[test]
    fn the_chooser_is_given_all_four_recovered_groups() {
        let mut host = Examples {
            files: Some(vec!["a.TSC".to_owned(), "b.TSC".to_owned()]),
            ..Examples::default()
        };

        assert_eq!(open_examples(&mut host), 2);

        assert_eq!(host.groups, 4);
        assert_eq!(host.opened.len(), 2);
        assert_eq!(host.seeded, ["a.TSC".to_owned()]);
    }

    #[test]
    fn the_recovered_group_names_carry_their_own_separators() {
        for (label, _) in EXAMPLE_GROUPS {
            assert!(label.ends_with('|'));
        }
        assert!(EXAMPLE_FILTER.contains("*.TSC"));
    }

    #[derive(Debug, Default)]
    struct XmlExport {
        chosen: Option<String>,
        builds: bool,
        suggestions: Vec<String>,
        written: Vec<String>,
    }

    impl XmlExportHost for XmlExport {
        fn suggested_name(&mut self) -> String {
            "circuit.XML".to_owned()
        }

        fn choose_save_path(&mut self, _filter: &str, suggested: &str) -> Option<String> {
            self.suggestions.push(suggested.to_owned());
            self.chosen.clone()
        }

        fn build_xml(&mut self) -> bool {
            self.builds
        }

        fn write_xml(&mut self, path: &str) {
            self.written.push(path.to_owned());
        }
    }

    #[test]
    fn the_xml_export_seeds_its_dialog_from_the_document() {
        let mut host = XmlExport {
            chosen: Some("out.XML".to_owned()),
            builds: true,
            ..XmlExport::default()
        };

        assert!(export_xml(&mut host));

        assert_eq!(host.suggestions, ["circuit.XML".to_owned()]);
        assert_eq!(host.written, ["out.XML".to_owned()]);
    }

    #[test]
    fn an_xml_document_that_will_not_build_writes_nothing() {
        let mut host = XmlExport {
            chosen: Some("out.XML".to_owned()),
            ..XmlExport::default()
        };

        assert!(!export_xml(&mut host));
        assert!(host.written.is_empty());
    }

    #[derive(Debug, Default)]
    struct XmlImport {
        chosen: Option<String>,
        reads: bool,
        builds: bool,
        adopted: usize,
    }

    impl XmlImportHost for XmlImport {
        fn choose_open_path(&mut self, _filter: &str) -> Option<String> {
            self.chosen.clone()
        }

        fn read_xml(&mut self, _path: &str) -> bool {
            self.reads
        }

        fn build_document(&mut self) -> bool {
            self.builds
        }

        fn adopt_document(&mut self) {
            self.adopted += 1;
        }

        fn refresh_editor(&mut self) {}
    }

    #[test]
    fn the_xml_import_needs_all_three_steps_to_succeed() {
        let mut ready = XmlImport {
            chosen: Some("in.XML".to_owned()),
            reads: true,
            builds: true,
            ..XmlImport::default()
        };
        assert!(import_xml(&mut ready));
        assert_eq!(ready.adopted, 1);

        for host in [
            &mut XmlImport {
                chosen: Some("in.XML".to_owned()),
                builds: true,
                ..XmlImport::default()
            },
            &mut XmlImport {
                chosen: Some("in.XML".to_owned()),
                reads: true,
                ..XmlImport::default()
            },
        ] {
            assert!(!import_xml(host));
            assert_eq!(host.adopted, 0);
        }
    }

    #[derive(Debug, Default)]
    struct Altium {
        running: bool,
        chosen: Option<String>,
        library: bool,
        builds: bool,
        libraries: Vec<String>,
        written: Vec<String>,
    }

    impl AltiumExportHost for Altium {
        fn already_running(&mut self) -> bool {
            self.running
        }

        fn suggested_name(&mut self, extension: &str) -> String {
            format!("circuit.{extension}")
        }

        fn choose_save_path(&mut self, _filter: &str, _suggested: &str) -> Option<String> {
            self.chosen.clone()
        }

        fn library_present(&mut self, library: &str) -> bool {
            self.libraries.push(library.to_owned());
            self.library
        }

        fn build_model(&mut self) -> bool {
            self.builds
        }

        fn export(&mut self, path: &str) {
            self.written.push(path.to_owned());
        }
    }

    #[test]
    fn the_altium_library_is_looked_for_after_the_save_dialog() {
        let mut host = Altium {
            chosen: Some("out.schdoc".to_owned()),
            ..Altium::default()
        };

        assert!(!export_altium_schematic(&mut host));

        assert_eq!(host.libraries, [ALTIUM_LIBRARY.to_owned()]);
        assert!(host.written.is_empty());
    }

    #[test]
    fn a_complete_altium_export_writes_the_file() {
        let mut host = Altium {
            chosen: Some("out.schdoc".to_owned()),
            library: true,
            builds: true,
            ..Altium::default()
        };

        assert!(export_altium_schematic(&mut host));
        assert_eq!(host.written, ["out.schdoc".to_owned()]);
    }

    #[test]
    fn the_active_task_bar_item_is_drawn_sunk() {
        let active = task_bar_item(true);
        assert_eq!(active.top_left_edge, TASK_BAR_DARK_SHADOW);
        assert_eq!(active.content_offset, TASK_BAR_PRESSED_INSET);

        let idle = task_bar_item(false);
        assert_eq!(idle.top_left_edge, TASK_BAR_HIGHLIGHT);
        assert_eq!(idle.content_offset, 1);
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum BarStep {
        Clear,
        Fill(i32),
        Frame(i32),
        Content(i32, i32),
    }

    #[derive(Debug, Default)]
    struct TaskBarPainter {
        count: i32,
        active: i32,
        steps: Vec<BarStep>,
    }

    impl TaskBarPainterHost for TaskBarPainter {
        fn clear_strip(&mut self) {
            self.steps.push(BarStep::Clear);
        }

        fn item_count(&mut self) -> i32 {
            self.count
        }

        fn item_is_active(&mut self, index: i32) -> bool {
            index == self.active
        }

        fn fill_pressed(&mut self, index: i32) {
            self.steps.push(BarStep::Fill(index));
        }

        fn frame_item(&mut self, index: i32, _item: TaskBarItem) {
            self.steps.push(BarStep::Frame(index));
        }

        fn draw_item_content(&mut self, index: i32, offset: i32) {
            self.steps.push(BarStep::Content(index, offset));
        }
    }

    #[test]
    fn every_task_bar_item_is_drawn_on_every_paint() {
        let mut host = TaskBarPainter {
            count: 2,
            active: 1,
            ..TaskBarPainter::default()
        };

        assert_eq!(paint_task_bar(&mut host), 2);

        assert_eq!(
            host.steps,
            [
                BarStep::Clear,
                BarStep::Frame(0),
                BarStep::Content(0, 1),
                BarStep::Fill(1),
                BarStep::Frame(1),
                BarStep::Content(1, TASK_BAR_PRESSED_INSET),
            ]
        );
    }

    #[test]
    fn the_macro_export_filters_decide_how_much_structure_survives() {
        assert!(!MacroExportKind::AsIs.flattens());
        assert!(MacroExportKind::Flattened.flattens());
        assert!(MacroExportKind::FlattenedAndStripped.flattens());
        assert_eq!(MacroExportKind::from_filter_index(4), None);
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum MacroStep {
        Prepare,
        Flatten,
        Write(bool),
    }

    #[derive(Debug, Default)]
    struct MacroExport {
        exportable: bool,
        chosen: Option<(String, i32)>,
        subcircuit: bool,
        steps: Vec<MacroStep>,
    }

    impl MacroExportHost for MacroExport {
        fn exportable_macro(&mut self) -> bool {
            self.exportable
        }

        fn choose_save_path(&mut self) -> Option<(String, i32)> {
            self.chosen.clone()
        }

        fn has_subcircuit(&mut self) -> bool {
            self.subcircuit
        }

        fn prepare_subcircuit(&mut self) {
            self.steps.push(MacroStep::Prepare);
        }

        fn flatten(&mut self) {
            self.steps.push(MacroStep::Flatten);
        }

        fn write(&mut self, _path: &str, flattened: bool) {
            self.steps.push(MacroStep::Write(flattened));
        }
    }

    #[test]
    fn the_first_filter_writes_the_macro_as_it_stands() {
        let mut host = MacroExport {
            exportable: true,
            chosen: Some(("m.tsm".to_owned(), 1)),
            ..MacroExport::default()
        };

        assert!(export_macro(&mut host));

        assert_eq!(host.steps, [MacroStep::Write(false)]);
    }

    #[test]
    fn the_other_filters_flatten_it_first() {
        let mut host = MacroExport {
            exportable: true,
            chosen: Some(("m.tsm".to_owned(), 2)),
            subcircuit: true,
            ..MacroExport::default()
        };

        assert!(export_macro(&mut host));

        assert_eq!(
            host.steps,
            [
                MacroStep::Prepare,
                MacroStep::Flatten,
                MacroStep::Write(true)
            ]
        );
    }

    #[test]
    fn an_unknown_filter_writes_nothing() {
        let mut host = MacroExport {
            exportable: true,
            chosen: Some(("m.tsm".to_owned(), 9)),
            ..MacroExport::default()
        };

        assert!(!export_macro(&mut host));
        assert!(host.steps.is_empty());
    }
}

mod step_symbol_tests {
    use super::*;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum StepStep {
        Prepare,
        NotAllowed,
        Digital,
        Mixed,
        Message,
        Record,
        Finish,
    }

    #[derive(Debug, Default)]
    #[allow(clippy::struct_excessive_bools)]
    struct Stepper {
        engine: bool,
        supported: bool,
        without_engine: bool,
        blocking: bool,
        purely_digital: bool,
        mixed_mode: bool,
        steps: Vec<StepStep>,
    }

    impl DigitalStepHost for Stepper {
        fn prepare(&mut self) {
            self.steps.push(StepStep::Prepare);
        }

        fn engine_available(&mut self) -> bool {
            self.engine
        }

        fn circuit_supported(&mut self) -> bool {
            self.supported
        }

        fn steppable_without_engine(&mut self) -> bool {
            self.without_engine
        }

        fn has_blocking_parts(&mut self) -> bool {
            self.blocking
        }

        fn report_not_allowed(&mut self, _key: &str) {
            self.steps.push(StepStep::NotAllowed);
        }

        fn purely_digital_document(&mut self) -> bool {
            self.purely_digital
        }

        fn mixed_mode_enabled(&mut self) -> bool {
            self.mixed_mode
        }

        fn report(&mut self, _message: &str) {
            self.steps.push(StepStep::Message);
        }

        fn step_mixed(&mut self) {
            self.steps.push(StepStep::Mixed);
        }

        fn step_digital(&mut self) {
            self.steps.push(StepStep::Digital);
        }

        fn record_last_command(&mut self, _name: &str) {
            self.steps.push(StepStep::Record);
        }

        fn finish(&mut self) {
            self.steps.push(StepStep::Finish);
        }
    }

    #[test]
    fn a_purely_digital_document_steps_directly() {
        let mut host = Stepper {
            engine: true,
            supported: true,
            purely_digital: true,
            ..Stepper::default()
        };

        assert!(digital_step_by_step(&mut host));

        assert_eq!(
            host.steps,
            [
                StepStep::Prepare,
                StepStep::Digital,
                StepStep::Record,
                StepStep::Finish
            ]
        );
    }

    #[test]
    fn a_mixed_document_needs_the_setting_and_says_so() {
        let mut off = Stepper {
            engine: true,
            supported: true,
            ..Stepper::default()
        };
        assert!(!digital_step_by_step(&mut off));
        assert!(off.steps.contains(&StepStep::Message));
        assert!(off.steps.contains(&StepStep::Record));

        let mut on = Stepper {
            engine: true,
            supported: true,
            mixed_mode: true,
            ..Stepper::default()
        };
        assert!(digital_step_by_step(&mut on));
        assert!(on.steps.contains(&StepStep::Mixed));
    }

    #[test]
    fn blocking_parts_refuse_the_step_in_either_build() {
        for engine in [true, false] {
            let mut host = Stepper {
                engine,
                supported: true,
                without_engine: true,
                blocking: true,
                ..Stepper::default()
            };

            assert!(!digital_step_by_step(&mut host));
            assert_eq!(host.steps, [StepStep::Prepare, StepStep::NotAllowed]);
        }
    }

    #[test]
    fn the_two_builds_ask_different_questions() {
        let mut licensed = Stepper {
            engine: true,
            without_engine: true,
            purely_digital: true,
            ..Stepper::default()
        };
        assert!(!digital_step_by_step(&mut licensed));

        let mut unlicensed = Stepper {
            without_engine: true,
            purely_digital: true,
            ..Stepper::default()
        };
        assert!(digital_step_by_step(&mut unlicensed));
    }

    #[derive(Debug, Default)]
    struct PictureExport {
        filter: i32,
        chosen: Option<(String, i32)>,
        seeded: Vec<String>,
        written: Vec<(String, i32)>,
    }

    impl PictureExportCommandHost for PictureExport {
        fn suggested_stem(&mut self) -> String {
            "circuit".to_owned()
        }

        fn filter_index(&mut self) -> i32 {
            self.filter
        }

        fn set_name(&mut self, name: &str) {
            self.seeded.push(name.to_owned());
        }

        fn run_dialog(&mut self) -> Option<(String, i32)> {
            self.chosen.clone()
        }

        fn write_picture(&mut self, path: &str, filter_index: i32) {
            self.written.push((path.to_owned(), filter_index));
        }
    }

    #[test]
    fn the_picture_name_is_seeded_from_the_current_filter() {
        let mut host = PictureExport {
            filter: 5,
            chosen: Some(("out.PNG".to_owned(), 5)),
            ..PictureExport::default()
        };

        assert!(export_picture(&mut host));

        assert_eq!(host.seeded, ["circuit.PNG".to_owned()]);
        assert_eq!(host.written, [("out.PNG".to_owned(), 5)]);
    }

    #[test]
    fn an_unset_filter_seeds_the_bare_stem() {
        let mut host = PictureExport {
            chosen: None,
            ..PictureExport::default()
        };

        assert!(!export_picture(&mut host));
        assert_eq!(host.seeded, ["circuit".to_owned()]);
    }

    #[derive(Debug, Default)]
    struct Activate {
        pending: bool,
        code_active: bool,
        code_document: Option<i32>,
        switchable: Vec<i32>,
        count: i32,
        refreshes: usize,
        shown: Vec<i32>,
        captions: usize,
    }

    impl EditorActivateHost for Activate {
        fn interpreter_pending(&mut self) -> bool {
            self.pending
        }

        fn refresh_interpreter(&mut self) {
            self.refreshes += 1;
        }

        fn clear_interpreter_pending(&mut self) {
            self.pending = false;
        }

        fn clear_modal_flag(&mut self) {}

        fn code_editor_active(&mut self) -> bool {
            self.code_active
        }

        fn code_editor_document(&mut self) -> Option<i32> {
            self.code_document
        }

        fn document_switchable(&mut self, index: i32) -> bool {
            self.switchable.contains(&index)
        }

        fn document_count(&mut self) -> i32 {
            self.count
        }

        fn show_document(&mut self, index: i32) {
            self.shown.push(index);
        }

        fn refresh_caption(&mut self) {
            self.captions += 1;
        }
    }

    #[test]
    fn activating_refreshes_a_pending_interpreter_once() {
        let mut host = Activate {
            pending: true,
            ..Activate::default()
        };

        assert!(!editor_activated(&mut host));

        assert_eq!(host.refreshes, 1);
        assert!(!host.pending);
        assert_eq!(host.captions, 1);
    }

    #[test]
    fn the_document_search_walks_backwards_from_the_code_editor() {
        let mut host = Activate {
            code_active: true,
            code_document: Some(3),
            switchable: vec![1],
            count: 5,
            ..Activate::default()
        };

        assert!(editor_activated(&mut host));

        assert_eq!(host.shown, [1]);
    }

    #[test]
    fn a_search_that_finds_nothing_switches_nothing() {
        let mut host = Activate {
            code_active: true,
            code_document: Some(2),
            count: 4,
            ..Activate::default()
        };

        assert!(!editor_activated(&mut host));
        assert!(host.shown.is_empty());
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum SymbolStep {
        Edit,
        Apply,
        Invalidate,
        Store,
    }

    #[derive(Debug, Default)]
    struct Symbols {
        blocked: bool,
        selected: Option<ObjectHandle>,
        is_macro: bool,
        symbol: Option<i32>,
        accept: bool,
        steps: Vec<SymbolStep>,
    }

    impl SymbolEditHost for Symbols {
        fn editing_blocked(&mut self) -> bool {
            self.blocked
        }

        fn selected_object(&mut self) -> Option<ObjectHandle> {
            self.selected
        }

        fn selection_is_macro(&mut self, _object: ObjectHandle) -> bool {
            self.is_macro
        }

        fn macro_symbol(&mut self, _object: ObjectHandle) -> Option<i32> {
            self.symbol
        }

        fn part_symbol(&mut self, _object: ObjectHandle) -> Option<i32> {
            self.symbol
        }

        fn symbol_name(&mut self, symbol: i32) -> String {
            format!("symbol {symbol}")
        }

        fn object_bounds(&mut self, _object: ObjectHandle) -> (i32, i32, i32, i32) {
            (0, 0, 10, 10)
        }

        fn edit_symbol(&mut self, _symbol: i32) -> bool {
            self.steps.push(SymbolStep::Edit);
            self.accept
        }

        fn apply_symbol(&mut self, _object: ObjectHandle, _symbol: i32) {
            self.steps.push(SymbolStep::Apply);
        }

        fn invalidate_union(&mut self, _before: (i32, i32, i32, i32), _object: ObjectHandle) {
            self.steps.push(SymbolStep::Invalidate);
        }

        fn store_shared_symbol(&mut self, _name: &str) {
            self.steps.push(SymbolStep::Store);
        }
    }

    #[test]
    fn a_part_symbol_is_written_back_to_the_shared_database() {
        let mut host = Symbols {
            selected: Some(ObjectHandle(1)),
            symbol: Some(7),
            accept: true,
            ..Symbols::default()
        };

        assert!(edit_symbol(&mut host));

        assert_eq!(
            host.steps,
            [
                SymbolStep::Edit,
                SymbolStep::Apply,
                SymbolStep::Invalidate,
                SymbolStep::Store,
            ]
        );
    }

    #[test]
    fn a_macro_symbol_belongs_to_that_macro_alone() {
        let mut host = Symbols {
            selected: Some(ObjectHandle(1)),
            is_macro: true,
            symbol: Some(7),
            accept: true,
            ..Symbols::default()
        };

        assert!(edit_symbol(&mut host));

        assert_eq!(
            host.steps,
            [SymbolStep::Edit, SymbolStep::Apply, SymbolStep::Invalidate]
        );
    }

    #[test]
    fn a_cancelled_symbol_editor_changes_nothing() {
        let mut host = Symbols {
            selected: Some(ObjectHandle(1)),
            symbol: Some(7),
            ..Symbols::default()
        };

        assert!(!edit_symbol(&mut host));
        assert_eq!(host.steps, [SymbolStep::Edit]);
    }

    #[test]
    fn an_object_with_no_symbol_is_not_offered_the_editor() {
        let mut host = Symbols {
            selected: Some(ObjectHandle(1)),
            accept: true,
            ..Symbols::default()
        };

        assert!(!edit_symbol(&mut host));
        assert!(host.steps.is_empty());
    }
}

mod web_tests {
    use super::*;

    #[test]
    fn each_extension_is_filed_its_own_way() {
        assert_eq!(
            WebDownloadKind::from_extension(".TSC"),
            WebDownloadKind::Schematic
        );
        assert_eq!(
            WebDownloadKind::from_extension(".sch"),
            WebDownloadKind::Schematic
        );
        assert_eq!(
            WebDownloadKind::from_extension(".TSM"),
            WebDownloadKind::Macro
        );
        assert_eq!(
            WebDownloadKind::from_extension(".CIR"),
            WebDownloadKind::Netlist
        );
        assert_eq!(
            WebDownloadKind::from_extension(".LIB"),
            WebDownloadKind::ModelLibrary
        );
        assert_eq!(
            WebDownloadKind::from_extension(".TLD"),
            WebDownloadKind::ModelLibrary
        );
        assert_eq!(
            WebDownloadKind::from_extension(".ZIP"),
            WebDownloadKind::Unknown
        );
    }

    #[test]
    fn only_the_copying_kinds_have_a_destination() {
        assert_eq!(
            WebDownloadKind::Macro.destination(),
            Some(WEB_MACRO_DIRECTORY)
        );
        assert_eq!(
            WebDownloadKind::ModelLibrary.destination(),
            Some(WEB_LIBRARY_DIRECTORY)
        );
        assert_eq!(WebDownloadKind::Netlist.destination(), None);
        assert_eq!(WebDownloadKind::Unknown.destination(), None);
    }

    #[test]
    fn the_report_line_keeps_its_recovered_line_break() {
        let line = web_copy_line("model.lib", r"\Spicelib");
        assert!(line.ends_with("\r\n"));
        assert!(WEB_COPY_REPORT.contains("%s"));
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum WebStep {
        OpenSchematic(String),
        SaveAs(String),
        Delete(String),
        Changed,
        Copy(String, String),
        OpenNetlist(String),
        Report(String),
    }

    #[derive(Debug, Default)]
    struct Web {
        files: Option<Vec<String>>,
        copies_succeed: bool,
        steps: Vec<WebStep>,
    }

    impl OpenFromWebHost for Web {
        fn download_list(&mut self, _config_file: &str) -> Option<Vec<String>> {
            self.files.clone()
        }

        fn extension_of(&mut self, path: &str) -> String {
            path.rsplit_once('.')
                .map_or_else(String::new, |(_, ext)| format!(".{ext}"))
        }

        fn file_name_of(&mut self, path: &str) -> String {
            path.rsplit_once('\\')
                .map_or_else(|| path.to_owned(), |(_, name)| name.to_owned())
        }

        fn open_schematic(&mut self, path: &str) {
            self.steps.push(WebStep::OpenSchematic(path.to_owned()));
        }

        fn save_schematic_as(&mut self, _directory: &str, name: &str) {
            self.steps.push(WebStep::SaveAs(name.to_owned()));
        }

        fn delete_download(&mut self, path: &str) {
            self.steps.push(WebStep::Delete(path.to_owned()));
        }

        fn mark_document_changed(&mut self) {
            self.steps.push(WebStep::Changed);
        }

        fn copy_into(&mut self, path: &str, directory: &str) -> bool {
            self.steps
                .push(WebStep::Copy(path.to_owned(), directory.to_owned()));
            self.copies_succeed
        }

        fn open_netlist(&mut self, path: &str) {
            self.steps.push(WebStep::OpenNetlist(path.to_owned()));
        }

        fn report(&mut self, message: &str) {
            self.steps.push(WebStep::Report(message.to_owned()));
        }
    }

    #[test]
    fn a_downloaded_schematic_is_opened_and_kept() {
        let mut host = Web {
            files: Some(vec![r"tmp\amp.TSC".to_owned()]),
            ..Web::default()
        };

        assert_eq!(open_from_web(&mut host), 1);

        assert_eq!(
            host.steps,
            [
                WebStep::OpenSchematic(r"tmp\amp.TSC".to_owned()),
                WebStep::SaveAs("amp.TSC".to_owned()),
                WebStep::Delete(r"tmp\amp.TSC".to_owned()),
                WebStep::Changed,
            ]
        );
    }

    #[test]
    fn an_unrecognized_download_is_deleted_rather_than_left_behind() {
        let mut host = Web {
            files: Some(vec![r"tmp\bundle.ZIP".to_owned()]),
            ..Web::default()
        };

        assert_eq!(open_from_web(&mut host), 1);

        assert_eq!(host.steps, [WebStep::Delete(r"tmp\bundle.ZIP".to_owned())]);
    }

    #[test]
    fn the_copy_report_is_collected_and_shown_once() {
        let mut host = Web {
            files: Some(vec![
                r"tmp\opamp.TSM".to_owned(),
                r"tmp\models.LIB".to_owned(),
                r"tmp\net.CIR".to_owned(),
            ]),
            copies_succeed: true,
            ..Web::default()
        };

        assert_eq!(open_from_web(&mut host), 3);

        let reports: Vec<_> = host
            .steps
            .iter()
            .filter_map(|step| match step {
                WebStep::Report(text) => Some(text.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(reports.len(), 1);
        assert!(reports[0].contains("opamp.TSM"));
        assert!(reports[0].contains("models.LIB"));
        assert!(
            host.steps
                .contains(&WebStep::OpenNetlist(r"tmp\net.CIR".to_owned()))
        );
    }

    #[test]
    fn a_failed_copy_is_not_reported() {
        let mut host = Web {
            files: Some(vec![r"tmp\opamp.TSM".to_owned()]),
            ..Web::default()
        };

        assert_eq!(open_from_web(&mut host), 1);

        assert!(
            !host
                .steps
                .iter()
                .any(|step| matches!(step, WebStep::Report(_)))
        );
    }

    #[test]
    fn a_list_that_cannot_be_downloaded_does_nothing() {
        let mut host = Web::default();

        assert_eq!(open_from_web(&mut host), 0);
        assert!(host.steps.is_empty());
    }
}

mod graphics_tests {
    use super::*;

    #[test]
    fn every_recovered_extension_is_classified() {
        for (extension, expected) in [
            (".EMF", GraphicSource::Metafile),
            (".emf", GraphicSource::Metafile),
            (".WMF", GraphicSource::Metafile),
            (".JPG", GraphicSource::Jpeg),
            (".JPEG", GraphicSource::Jpeg),
            (".JPE", GraphicSource::Jpeg),
            (".JFIF", GraphicSource::Jpeg),
            (".GIF", GraphicSource::Gif),
            (".PNG", GraphicSource::Png),
            (".TIF", GraphicSource::Bitmap),
            ("", GraphicSource::Bitmap),
        ] {
            assert_eq!(
                GraphicSource::from_extension(extension, ".WMF"),
                expected,
                "{extension}"
            );
        }
    }

    #[test]
    fn only_the_metafile_group_keeps_its_vector_form() {
        assert!(GraphicSource::Metafile.is_vector());
        for source in [
            GraphicSource::Jpeg,
            GraphicSource::Gif,
            GraphicSource::Png,
            GraphicSource::Bitmap,
        ] {
            assert!(!source.is_vector());
        }
    }

    #[test]
    fn an_empty_extra_extension_never_matches() {
        assert_eq!(GraphicSource::from_extension("", ""), GraphicSource::Bitmap);
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum GraphicStep {
        LoadMetafile,
        Rasterize(GraphicSource),
        Create,
        Vector(bool),
        Undo,
        Add,
        Changed,
        Select,
        Draw,
        Refresh,
        TextTool,
    }

    #[derive(Debug, Default)]
    struct Graphics {
        blocked: bool,
        chosen: Option<String>,
        extension: String,
        steps: Vec<GraphicStep>,
    }

    impl InsertGraphicsHost for Graphics {
        fn editing_blocked(&mut self) -> bool {
            self.blocked
        }

        fn choose_picture(&mut self) -> Option<String> {
            self.chosen.clone()
        }

        fn extra_metafile_extension(&mut self) -> String {
            ".WMF".to_owned()
        }

        fn extension_of(&mut self, _path: &str) -> String {
            self.extension.clone()
        }

        fn load_metafile(&mut self, _path: &str) {
            self.steps.push(GraphicStep::LoadMetafile);
        }

        fn rasterize_into_metafile(&mut self, _path: &str, source: GraphicSource) {
            self.steps.push(GraphicStep::Rasterize(source));
        }

        fn insertion_point(&mut self) -> DocumentPoint {
            DocumentPoint { x: 40, y: 60 }
        }

        fn create_graphic(&mut self, _at: DocumentPoint) -> ObjectHandle {
            self.steps.push(GraphicStep::Create);
            ObjectHandle(3)
        }

        fn set_vector_flag(&mut self, _object: ObjectHandle, vector: bool) {
            self.steps.push(GraphicStep::Vector(vector));
        }

        fn record_undo_step(&mut self, _object: ObjectHandle) {
            self.steps.push(GraphicStep::Undo);
        }

        fn add_object_to_document(&mut self, _object: ObjectHandle) {
            self.steps.push(GraphicStep::Add);
        }

        fn mark_document_changed(&mut self) {
            self.steps.push(GraphicStep::Changed);
        }

        fn select_only(&mut self, _object: ObjectHandle) {
            self.steps.push(GraphicStep::Select);
        }

        fn draw_object(&mut self, _object: ObjectHandle) {
            self.steps.push(GraphicStep::Draw);
        }

        fn refresh_after_insert(&mut self, _at: DocumentPoint) {
            self.steps.push(GraphicStep::Refresh);
        }

        fn press_text_tool(&mut self) {
            self.steps.push(GraphicStep::TextTool);
        }
    }

    #[test]
    fn a_metafile_is_loaded_straight_in_and_stays_vector() {
        let mut host = Graphics {
            chosen: Some("logo.emf".to_owned()),
            extension: ".EMF".to_owned(),
            ..Graphics::default()
        };

        assert_eq!(insert_graphics(&mut host), Some(ObjectHandle(3)));

        assert_eq!(
            host.steps,
            [
                GraphicStep::LoadMetafile,
                GraphicStep::Create,
                GraphicStep::Vector(true),
                GraphicStep::Undo,
                GraphicStep::Add,
                GraphicStep::Changed,
                GraphicStep::Select,
                GraphicStep::Draw,
                GraphicStep::Refresh,
                GraphicStep::TextTool,
            ]
        );
    }

    #[test]
    fn a_raster_picture_is_drawn_into_the_metafile_instead() {
        let mut host = Graphics {
            chosen: Some("photo.png".to_owned()),
            extension: ".PNG".to_owned(),
            ..Graphics::default()
        };

        assert!(insert_graphics(&mut host).is_some());

        assert!(
            host.steps
                .contains(&GraphicStep::Rasterize(GraphicSource::Png))
        );
        assert!(host.steps.contains(&GraphicStep::Vector(false)));
    }

    #[test]
    fn an_unrecognized_extension_is_still_loaded_as_a_bitmap() {
        let mut host = Graphics {
            chosen: Some("scan.tif".to_owned()),
            extension: ".TIF".to_owned(),
            ..Graphics::default()
        };

        assert!(insert_graphics(&mut host).is_some());

        assert!(
            host.steps
                .contains(&GraphicStep::Rasterize(GraphicSource::Bitmap))
        );
    }

    #[test]
    fn a_cancelled_chooser_places_nothing() {
        let mut host = Graphics::default();

        assert_eq!(insert_graphics(&mut host), None);
        assert!(host.steps.is_empty());
    }

    #[test]
    fn a_blocked_editor_never_opens_the_chooser() {
        let mut host = Graphics {
            blocked: true,
            chosen: Some("logo.emf".to_owned()),
            extension: ".EMF".to_owned(),
            ..Graphics::default()
        };

        assert_eq!(insert_graphics(&mut host), None);
        assert!(host.steps.is_empty());
    }
}

mod application_message_tests {
    use super::*;

    #[test]
    fn the_four_arrow_keys_become_scroll_messages() {
        assert_eq!(
            arrow_key_scroll(0x25),
            Some((HORIZONTAL_SCROLL, SCROLL_BACK))
        );
        assert_eq!(arrow_key_scroll(0x26), Some((VERTICAL_SCROLL, SCROLL_BACK)));
        assert_eq!(
            arrow_key_scroll(0x27),
            Some((HORIZONTAL_SCROLL, SCROLL_FORWARD))
        );
        assert_eq!(
            arrow_key_scroll(0x28),
            Some((VERTICAL_SCROLL, SCROLL_FORWARD))
        );
        assert_eq!(arrow_key_scroll(0x41), None);
    }

    #[test]
    fn the_three_pointer_messages_carry_their_recovered_codes() {
        assert_eq!(RemotePointerEvent::Move.code(), 0);
        assert_eq!(RemotePointerEvent::Down.code(), 1);
        assert_eq!(RemotePointerEvent::Up.code(), 2);
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum Step {
        Delete(u16),
        Forward,
        Open(String),
        RecordOpen(String),
        Activate,
        RecordActivate,
        Pointer(i32),
        SelectPart(String),
        Tile(bool),
        Minimized(bool),
        PcbHandle(i32),
        BackAnnotate(String),
        Record(String),
        Scroll(u32, u32),
    }

    #[derive(Debug, Default)]
    #[allow(clippy::struct_excessive_bools)]
    struct Messages {
        atom: String,
        scripting: bool,
        suppressed: bool,
        command_running: bool,
        resolves: bool,
        active_takes: bool,
        command: Option<RemoteCommand>,
        part_found: bool,
        steps: Vec<Step>,
    }

    impl ApplicationMessageHost for Messages {
        fn read_atom(&mut self, _atom: u16) -> String {
            self.atom.clone()
        }

        fn delete_atom(&mut self, atom: u16) {
            self.steps.push(Step::Delete(atom));
        }

        fn scripting_active(&mut self) -> bool {
            self.scripting
        }

        fn open_suppressed(&mut self) -> bool {
            self.suppressed
        }

        fn bring_application_forward(&mut self) {
            self.steps.push(Step::Forward);
        }

        fn record_opened_file(&mut self, path: &str) {
            self.steps.push(Step::RecordOpen(path.to_owned()));
        }

        fn command_running(&mut self) -> bool {
            self.command_running
        }

        fn resolve_file(&mut self, name: &str) -> Option<String> {
            self.resolves.then(|| name.to_owned())
        }

        fn active_window_takes_open(&mut self) -> bool {
            self.active_takes
        }

        fn forward_open(&mut self, _name: &str) {
            self.steps.push(Step::Forward);
        }

        fn open_file(&mut self, path: &str) {
            self.steps.push(Step::Open(path.to_owned()));
        }

        fn activate_editor(&mut self) {
            self.steps.push(Step::Activate);
        }

        fn record_activation(&mut self) {
            self.steps.push(Step::RecordActivate);
        }

        fn cursor_position(&mut self) -> (i32, i32) {
            (10, 20)
        }

        fn remote_pointer(&mut self, code: i32, _x: i32, _y: i32) {
            self.steps.push(Step::Pointer(code));
        }

        fn parse_command(&mut self, _text: &str) -> Option<RemoteCommand> {
            self.command.clone()
        }

        fn select_part(&mut self, name: &str) -> bool {
            self.steps.push(Step::SelectPart(name.to_owned()));
            self.part_found
        }

        fn tile_windows(&mut self, exit: bool) {
            self.steps.push(Step::Tile(exit));
        }

        fn set_minimized(&mut self, minimized: bool) {
            self.steps.push(Step::Minimized(minimized));
        }

        fn set_pcb_handle(&mut self, handle: i32) {
            self.steps.push(Step::PcbHandle(handle));
        }

        fn back_annotate(&mut self, path: &str) {
            self.steps.push(Step::BackAnnotate(path.to_owned()));
        }

        fn record_command(&mut self, text: &str) {
            self.steps.push(Step::Record(text.to_owned()));
        }

        fn scroll_canvas(&mut self, message: u32, code: u32) {
            self.steps.push(Step::Scroll(message, code));
        }
    }

    const fn private(id: u32, magic: i64) -> ApplicationMessage {
        ApplicationMessage {
            id,
            word: 7,
            long: magic,
            to_canvas: false,
            key: 0,
        }
    }

    #[test]
    fn an_open_message_always_deletes_its_atom() {
        let mut host = Messages {
            atom: "circuit.tsc".to_owned(),
            resolves: true,
            ..Messages::default()
        };

        assert!(application_message(
            private(OPEN_FILE_MESSAGE, EDITOR_MESSAGE_MAGIC),
            &mut host
        ));

        assert_eq!(
            host.steps,
            [
                Step::Delete(7),
                Step::Forward,
                Step::Open("circuit.tsc".to_owned()),
            ]
        );
    }

    #[test]
    fn an_active_window_that_wants_the_open_gets_it_forwarded() {
        let mut host = Messages {
            atom: "circuit.tsc".to_owned(),
            resolves: true,
            active_takes: true,
            ..Messages::default()
        };

        assert!(application_message(
            private(OPEN_FILE_MESSAGE, EDITOR_MESSAGE_MAGIC),
            &mut host
        ));

        assert!(!host.steps.iter().any(|step| matches!(step, Step::Open(_))));
    }

    #[test]
    fn the_activate_message_takes_the_script_path_when_one_is_running() {
        let mut plain = Messages::default();
        assert!(application_message(
            private(ACTIVATE_MESSAGE, EDITOR_MESSAGE_MAGIC),
            &mut plain
        ));
        assert_eq!(plain.steps, [Step::Activate]);

        let mut scripted = Messages {
            scripting: true,
            ..Messages::default()
        };
        assert!(application_message(
            private(ACTIVATE_MESSAGE, EDITOR_MESSAGE_MAGIC),
            &mut scripted
        ));
        assert_eq!(scripted.steps, [Step::RecordActivate]);
    }

    #[test]
    fn each_pointer_message_reports_its_own_code() {
        for (id, code) in [
            (POINTER_DOWN_MESSAGE, 1),
            (POINTER_UP_MESSAGE, 2),
            (POINTER_MOVE_MESSAGE, 0),
        ] {
            let mut host = Messages::default();

            assert!(application_message(private(id, 0), &mut host));

            assert_eq!(host.steps, [Step::Pointer(code)]);
        }
    }

    #[test]
    fn a_recognized_command_deletes_its_atom_and_an_unrecognized_one_does_not() {
        let mut known = Messages {
            command: Some(RemoteCommand::TileWindows),
            ..Messages::default()
        };
        assert!(application_message(
            private(COMMAND_MESSAGE, COMMAND_MESSAGE_MAGIC),
            &mut known
        ));
        assert_eq!(known.steps, [Step::Tile(false), Step::Delete(7)]);

        let mut unknown = Messages::default();
        assert!(application_message(
            private(COMMAND_MESSAGE, COMMAND_MESSAGE_MAGIC),
            &mut unknown
        ));
        assert!(unknown.steps.is_empty());
    }

    #[test]
    fn a_part_that_is_not_found_leaves_the_command_unhandled() {
        let mut host = Messages {
            command: Some(RemoteCommand::SelectPart("R1".to_owned())),
            ..Messages::default()
        };

        assert!(application_message(
            private(COMMAND_MESSAGE, COMMAND_MESSAGE_MAGIC),
            &mut host
        ));

        assert_eq!(host.steps, [Step::SelectPart("R1".to_owned())]);
    }

    #[test]
    fn only_the_minimize_argument_minimizes() {
        for (argument, minimized) in [("Minimize", true), ("Restore", false)] {
            let mut host = Messages {
                scripting: true,
                command: Some(RemoteCommand::SetWindowState(argument.to_owned())),
                ..Messages::default()
            };

            assert!(application_message(
                private(COMMAND_MESSAGE, COMMAND_MESSAGE_MAGIC),
                &mut host
            ));

            assert!(host.steps.contains(&Step::Minimized(minimized)));
        }
    }

    #[test]
    fn the_window_state_command_is_inert_outside_a_script() {
        let mut host = Messages {
            command: Some(RemoteCommand::SetWindowState("Minimize".to_owned())),
            ..Messages::default()
        };

        assert!(application_message(
            private(COMMAND_MESSAGE, COMMAND_MESSAGE_MAGIC),
            &mut host
        ));

        assert_eq!(host.steps, [Step::Delete(7)]);
    }

    #[test]
    fn exit_and_handle_and_backannotate_reach_their_own_commands() {
        let mut exit = Messages {
            command: Some(RemoteCommand::ExitProgram),
            ..Messages::default()
        };
        assert!(application_message(
            private(COMMAND_MESSAGE, COMMAND_MESSAGE_MAGIC),
            &mut exit
        ));
        assert!(exit.steps.contains(&Step::Tile(true)));

        let mut handle = Messages {
            command: Some(RemoteCommand::PcbDesignerHandle(99)),
            ..Messages::default()
        };
        assert!(application_message(
            private(COMMAND_MESSAGE, COMMAND_MESSAGE_MAGIC),
            &mut handle
        ));
        assert!(handle.steps.contains(&Step::PcbHandle(99)));

        let mut annotate = Messages {
            command: Some(RemoteCommand::BackAnnotate("board.ban".to_owned())),
            ..Messages::default()
        };
        assert!(application_message(
            private(COMMAND_MESSAGE, COMMAND_MESSAGE_MAGIC),
            &mut annotate
        ));
        assert!(
            annotate
                .steps
                .contains(&Step::BackAnnotate("board.ban".to_owned()))
        );
    }

    #[test]
    fn an_arrow_key_on_the_canvas_becomes_a_scroll() {
        let mut host = Messages::default();

        assert!(application_message(
            ApplicationMessage {
                id: KEY_DOWN,
                word: 0,
                long: 0,
                to_canvas: true,
                key: 0x28,
            },
            &mut host
        ));

        assert_eq!(host.steps, [Step::Scroll(VERTICAL_SCROLL, SCROLL_FORWARD)]);
    }

    #[test]
    fn an_arrow_key_elsewhere_is_left_alone() {
        let mut host = Messages::default();

        assert!(!application_message(
            ApplicationMessage {
                id: KEY_DOWN,
                word: 0,
                long: 0,
                to_canvas: false,
                key: 0x28,
            },
            &mut host
        ));

        assert!(host.steps.is_empty());
    }

    #[test]
    fn a_private_message_without_the_magic_value_is_not_claimed() {
        let mut host = Messages::default();

        assert!(!application_message(
            private(OPEN_FILE_MESSAGE, 0),
            &mut host
        ));

        assert!(host.steps.is_empty());
    }
}

mod pcb_export_tests {
    use super::*;

    #[test]
    fn the_menu_index_selects_the_target_positionally() {
        assert_eq!(
            PcbExportTarget::from_menu_index(0),
            Some(PcbExportTarget::NetlistFormat7)
        );
        assert_eq!(
            PcbExportTarget::from_menu_index(1),
            Some(PcbExportTarget::AltiumProject)
        );
        assert_eq!(
            PcbExportTarget::from_menu_index(5),
            Some(PcbExportTarget::NetlistWithCmp)
        );
        assert_eq!(PcbExportTarget::from_menu_index(6), None);
        assert_eq!(PcbExportTarget::from_menu_index(-1), None);
    }

    #[test]
    fn the_four_plain_targets_carry_their_own_format_codes() {
        assert_eq!(PcbExportTarget::NetlistFormat7.netlist_format(), Some(7));
        assert_eq!(PcbExportTarget::NetlistFormat1.netlist_format(), Some(1));
        assert_eq!(PcbExportTarget::NetlistFormat4.netlist_format(), Some(4));
        assert_eq!(PcbExportTarget::NetlistFormat5.netlist_format(), Some(5));
        assert_eq!(PcbExportTarget::AltiumProject.netlist_format(), None);
        assert_eq!(PcbExportTarget::NetlistWithCmp.netlist_format(), None);
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum Step {
        Prepare(String, i32),
        Netlist(String, i32),
        Altium(String),
        Report(i32),
        Restore,
        Cmp(String),
    }

    #[derive(Debug, Default)]
    struct Export {
        index: i32,
        chosen: Option<String>,
        busy: bool,
        library: bool,
        altium_code: i32,
        steps: Vec<Step>,
    }

    impl PcbExportHost for Export {
        fn checked_target_index(&mut self) -> i32 {
            self.index
        }

        fn prepare_dialog(&mut self, filter: &str, filter_index: i32) {
            self.steps
                .push(Step::Prepare(filter.to_owned(), filter_index));
        }

        fn run_dialog(&mut self) -> Option<String> {
            self.chosen.clone()
        }

        fn write_netlist(&mut self, path: &str, format: i32) {
            self.steps.push(Step::Netlist(path.to_owned(), format));
        }

        fn altium_busy(&mut self) -> bool {
            self.busy
        }

        fn altium_library_present(&mut self, _library: &str) -> bool {
            self.library
        }

        fn run_altium_export(&mut self, path: &str) -> i32 {
            self.steps.push(Step::Altium(path.to_owned()));
            self.altium_code
        }

        fn report_altium_result(&mut self, code: i32) {
            self.steps.push(Step::Report(code));
        }

        fn restore_filter(&mut self) {
            self.steps.push(Step::Restore);
        }

        fn write_cmp_companion(&mut self, path: &str) {
            self.steps.push(Step::Cmp(path.to_owned()));
        }
    }

    #[test]
    fn a_plain_target_writes_its_netlist_format() {
        let mut host = Export {
            index: 3,
            chosen: Some("board.NET".to_owned()),
            ..Export::default()
        };

        assert!(export_pcb(&mut host));

        assert_eq!(
            host.steps,
            [
                Step::Prepare(PCB_NETLIST_FILTER.to_owned(), 1),
                Step::Netlist("board.NET".to_owned(), 4),
            ]
        );
    }

    #[test]
    fn nothing_ticked_exports_nothing() {
        let mut host = Export {
            index: 8,
            chosen: Some("board.NET".to_owned()),
            ..Export::default()
        };

        assert!(!export_pcb(&mut host));
        assert!(host.steps.is_empty());
    }

    #[test]
    fn the_altium_branch_swaps_the_filter_and_puts_it_back() {
        let mut host = Export {
            index: 1,
            chosen: Some("board.ZIP".to_owned()),
            library: true,
            altium_code: 3,
            ..Export::default()
        };

        assert!(export_pcb(&mut host));

        assert_eq!(
            host.steps,
            [
                Step::Prepare(PCB_NETLIST_FILTER.to_owned(), 1),
                Step::Prepare(PCB_ALTIUM_FILTER.to_owned(), 1),
                Step::Altium("board.ZIP".to_owned()),
                Step::Report(3),
                Step::Restore,
            ]
        );
    }

    #[test]
    fn an_altium_result_outside_the_table_is_not_reported() {
        for code in [0, PCB_ALTIUM_MAX_MESSAGE + 1] {
            let mut host = Export {
                index: 1,
                chosen: Some("board.ZIP".to_owned()),
                library: true,
                altium_code: code,
                ..Export::default()
            };

            assert!(export_pcb(&mut host));
            assert!(
                !host
                    .steps
                    .iter()
                    .any(|step| matches!(step, Step::Report(_)))
            );
        }
    }

    #[test]
    fn an_altium_export_already_running_refuses_outright() {
        let mut host = Export {
            index: 1,
            chosen: Some("board.ZIP".to_owned()),
            busy: true,
            library: true,
            ..Export::default()
        };

        assert!(!export_pcb(&mut host));
        // The dialog is seeded before the Altium branch tests whether one is
        // already running, so the seeding is all that happens.
        assert_eq!(
            host.steps,
            [Step::Prepare(PCB_NETLIST_FILTER.to_owned(), 1)]
        );
    }

    #[test]
    fn a_missing_altium_library_still_restores_the_filter() {
        let mut host = Export {
            index: 1,
            chosen: Some("board.ZIP".to_owned()),
            ..Export::default()
        };

        assert!(!export_pcb(&mut host));
        assert_eq!(host.steps.last(), Some(&Step::Restore));
    }

    #[test]
    fn the_last_target_offers_both_filters_and_writes_the_companion() {
        let mut host = Export {
            index: 5,
            chosen: Some("board.CMP".to_owned()),
            ..Export::default()
        };

        assert!(export_pcb(&mut host));

        assert_eq!(
            host.steps,
            [
                Step::Prepare(PCB_NETLIST_FILTER.to_owned(), 1),
                Step::Prepare(PCB_NETLIST_AND_CMP_FILTER.to_owned(), 2),
                Step::Cmp("board.CMP".to_owned()),
            ]
        );
    }

    #[test]
    fn a_cancelled_dialog_writes_nothing() {
        let mut host = Export {
            index: 0,
            ..Export::default()
        };

        assert!(!export_pcb(&mut host));
        assert!(
            !host
                .steps
                .iter()
                .any(|step| matches!(step, Step::Netlist(_, _)))
        );
    }
}

mod insert_object_tests {
    use super::*;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Step {
        Build(u8),
        Handler,
        Undo,
        Add,
        ClearSelection,
        Place(DocumentPoint),
        Select,
        Finish,
        Reveal(DocumentPoint),
        Redraw,
    }

    #[derive(Debug, Default)]
    struct Editor {
        point: DocumentPoint,
        steps: Vec<Step>,
    }

    impl InsertObjectHost for Editor {
        fn build_object(&mut self, kind: u8) -> ObjectHandle {
            self.steps.push(Step::Build(kind));
            ObjectHandle(1)
        }

        fn install_handler(&mut self, _object: ObjectHandle) {
            self.steps.push(Step::Handler);
        }

        fn open_undo_record(&mut self, _object: ObjectHandle) {
            self.steps.push(Step::Undo);
        }

        fn add_to_document(&mut self, _object: ObjectHandle) {
            self.steps.push(Step::Add);
        }

        fn clear_selection(&mut self) {
            self.steps.push(Step::ClearSelection);
        }

        fn placement_point(&mut self) -> DocumentPoint {
            self.point
        }

        fn place(&mut self, _object: ObjectHandle, at: DocumentPoint) {
            self.steps.push(Step::Place(at));
        }

        fn select(&mut self, _object: ObjectHandle) {
            self.steps.push(Step::Select);
        }

        fn finish_object(&mut self, _object: ObjectHandle) {
            self.steps.push(Step::Finish);
        }

        fn reveal(&mut self, at: DocumentPoint) {
            self.steps.push(Step::Reveal(at));
        }

        fn redraw(&mut self) {
            self.steps.push(Step::Redraw);
        }
    }

    #[test]
    fn the_undo_record_opens_before_the_object_reaches_the_document() {
        let mut host = Editor::default();
        insert_new_object(&mut host, 0);

        let undo = host
            .steps
            .iter()
            .position(|step| *step == Step::Undo)
            .expect("an undo record opens");
        let add = host
            .steps
            .iter()
            .position(|step| *step == Step::Add)
            .expect("it is added");
        assert!(undo < add);
    }

    #[test]
    fn the_selection_is_cleared_before_the_new_object_is_selected() {
        let mut host = Editor::default();
        insert_new_object(&mut host, 0);

        let cleared = host
            .steps
            .iter()
            .position(|step| *step == Step::ClearSelection)
            .expect("the selection is cleared");
        let selected = host
            .steps
            .iter()
            .position(|step| *step == Step::Select)
            .expect("the object is selected");
        assert!(cleared < selected);
    }

    #[test]
    fn the_object_is_placed_before_it_is_allowed_to_settle() {
        let mut host = Editor {
            point: DocumentPoint { x: 40, y: 80 },
            ..Editor::default()
        };
        insert_new_object(&mut host, 0);

        let placed = host
            .steps
            .iter()
            .position(|step| matches!(step, Step::Place(_)))
            .expect("it is placed");
        let finished = host
            .steps
            .iter()
            .position(|step| *step == Step::Finish)
            .expect("it settles");
        assert!(placed < finished);
        assert!(
            host.steps
                .contains(&Step::Place(DocumentPoint { x: 40, y: 80 }))
        );
    }

    #[test]
    fn only_the_one_sub_kind_takes_a_handler() {
        let mut handled = Editor::default();
        insert_new_object(&mut handled, HANDLED_OBJECT_KIND);
        assert!(handled.steps.contains(&Step::Handler));

        for kind in [0, 1, 3, 255] {
            let mut plain = Editor::default();
            insert_new_object(&mut plain, kind);
            assert!(!plain.steps.contains(&Step::Handler), "kind {kind}");
        }
    }

    #[test]
    fn the_handler_is_installed_while_the_object_is_still_being_built() {
        let mut host = Editor::default();
        insert_new_object(&mut host, HANDLED_OBJECT_KIND);

        let handler = host
            .steps
            .iter()
            .position(|step| *step == Step::Handler)
            .expect("a handler is installed");
        let add = host
            .steps
            .iter()
            .position(|step| *step == Step::Add)
            .expect("it is added");
        assert!(handler < add);
    }

    #[test]
    fn the_view_is_brought_to_the_same_point_the_object_went_to() {
        let mut host = Editor {
            point: DocumentPoint { x: 5, y: 7 },
            ..Editor::default()
        };
        insert_new_object(&mut host, 0);

        assert!(
            host.steps
                .contains(&Step::Reveal(DocumentPoint { x: 5, y: 7 }))
        );
        assert_eq!(host.steps.last(), Some(&Step::Redraw));
    }
}
