use super::*;

mod tests {
    use super::*;

    const ALL_ANNOTATIONS: [ViewAnnotation; 6] = [
        ViewAnnotation::Labels,
        ViewAnnotation::WireIds,
        ViewAnnotation::NodeNumbers,
        ViewAnnotation::Units,
        ViewAnnotation::PackageNumbers,
        ViewAnnotation::Tolerance,
    ];

    #[derive(Debug, Default)]
    struct Annotations {
        on: Vec<ViewAnnotation>,
        repaints: usize,
    }

    impl ViewAnnotationHost for Annotations {
        fn annotation_enabled(&mut self, annotation: ViewAnnotation) -> bool {
            self.on.contains(&annotation)
        }

        fn set_annotation_enabled(&mut self, annotation: ViewAnnotation, enabled: bool) {
            self.on.retain(|held| *held != annotation);
            if enabled {
                self.on.push(annotation);
            }
        }

        fn repaint_canvas(&mut self) {
            self.repaints += 1;
        }
    }

    #[test]
    fn every_annotation_flips_independently_and_repaints() {
        let mut host = Annotations::default();

        for annotation in ALL_ANNOTATIONS {
            assert!(toggle_annotation(annotation, &mut host));
        }
        assert_eq!(host.on.len(), ALL_ANNOTATIONS.len());
        assert_eq!(host.repaints, ALL_ANNOTATIONS.len());

        assert!(!toggle_annotation(ViewAnnotation::WireIds, &mut host));
        assert!(!host.on.contains(&ViewAnnotation::WireIds));
        assert!(host.on.contains(&ViewAnnotation::Labels));
    }

    #[derive(Debug, Default)]
    struct Paired {
        menu: Vec<PairedOption>,
        popup_writes: Vec<(PairedOption, bool)>,
    }

    impl PairedOptionHost for Paired {
        fn menu_checked(&mut self, option: PairedOption) -> bool {
            self.menu.contains(&option)
        }

        fn set_menu_checked(&mut self, option: PairedOption, checked: bool) {
            self.menu.retain(|held| *held != option);
            if checked {
                self.menu.push(option);
            }
        }

        fn set_popup_checked(&mut self, option: PairedOption, checked: bool) {
            self.popup_writes.push((option, checked));
        }
    }

    #[test]
    fn the_popup_twin_mirrors_the_menu_entry() {
        let mut host = Paired::default();

        assert!(toggle_paired_option(PairedOption::AutoRepeat, &mut host));
        assert!(!toggle_paired_option(PairedOption::AutoRepeat, &mut host));
        assert!(toggle_paired_option(PairedOption::AutoRewire, &mut host));

        assert_eq!(
            host.popup_writes,
            [
                (PairedOption::AutoRepeat, true),
                (PairedOption::AutoRepeat, false),
                (PairedOption::AutoRewire, true),
            ]
        );
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum RunStep {
        Button(bool),
        Apply,
    }

    #[derive(Debug, Default)]
    struct Interactive {
        steps: Vec<RunStep>,
    }

    impl InteractiveRunHost for Interactive {
        fn set_interactive_button(&mut self, pressed: bool) {
            self.steps.push(RunStep::Button(pressed));
        }

        fn apply_interactive_state(&mut self) {
            self.steps.push(RunStep::Apply);
        }
    }

    #[test]
    fn start_and_stop_move_the_button_before_the_shared_command_reads_it() {
        let mut host = Interactive::default();

        set_interactive_running(true, &mut host);
        set_interactive_running(false, &mut host);

        assert_eq!(
            host.steps,
            [
                RunStep::Button(true),
                RunStep::Apply,
                RunStep::Button(false),
                RunStep::Apply,
            ]
        );
    }

    #[derive(Debug, Default)]
    struct Dimension {
        steps: Vec<RunStep>,
    }

    impl ThreeDViewHost for Dimension {
        fn set_three_d_button(&mut self, pressed: bool) {
            self.steps.push(RunStep::Button(pressed));
        }

        fn apply_view_dimension(&mut self) {
            self.steps.push(RunStep::Apply);
        }
    }

    #[test]
    fn the_two_view_entries_move_the_same_button() {
        let mut host = Dimension::default();

        set_three_d_view(true, &mut host);
        set_three_d_view(false, &mut host);

        assert_eq!(
            host.steps,
            [
                RunStep::Button(true),
                RunStep::Apply,
                RunStep::Button(false),
                RunStep::Apply,
            ]
        );
    }

    #[derive(Debug, Default)]
    struct Dock {
        states: Vec<bool>,
        widths: Vec<i32>,
    }

    impl DockPanelHost for Dock {
        fn set_dock_state(&mut self, state: bool) {
            self.states.push(state);
        }

        fn set_panel_width(&mut self, width: i32) {
            self.widths.push(width);
        }
    }

    #[test]
    fn docking_opens_the_panel_and_undocking_collapses_it() {
        let mut host = Dock::default();

        dock_panel_dropped(&mut host);
        dock_panel_undocked(&mut host);

        assert_eq!(host.states, [false, true]);
        assert_eq!(host.widths, [DOCKED_PANEL_WIDTH, UNDOCKED_PANEL_WIDTH]);
    }

    struct Site(bool);

    impl SiteInfoHost for Site {
        fn client_is_dockable(&mut self) -> bool {
            self.0
        }
    }

    #[test]
    fn only_the_dockable_class_may_dock() {
        assert!(can_dock(&mut Site(true)));
        assert!(!can_dock(&mut Site(false)));
    }

    #[derive(Debug, Default)]
    struct Lock {
        locked: bool,
        button: bool,
        fronts: usize,
        checks: Vec<bool>,
    }

    impl EditorLockHost for Lock {
        fn locked(&mut self) -> bool {
            self.locked
        }

        fn set_locked(&mut self, locked: bool) {
            self.locked = locked;
        }

        fn set_lock_button(&mut self, pressed: bool) {
            self.button = pressed;
        }

        fn lock_button_pressed(&mut self) -> bool {
            self.button
        }

        fn bring_to_front(&mut self) {
            self.fronts += 1;
        }

        fn set_menu_checked(&mut self, checked: bool) {
            self.checks.push(checked);
        }
    }

    #[test]
    fn the_lock_button_runs_opposite_the_lock_itself() {
        let mut host = Lock::default();

        assert!(toggle_editor_lock(&mut host));
        assert!(!host.button, "a locked editor pops the button out");
        assert_eq!(host.checks, [false]);

        assert!(!toggle_editor_lock(&mut host));
        assert!(host.button);
        assert_eq!(host.checks, [false, true]);
        assert_eq!(host.fronts, 2);
    }

    #[derive(Debug, Default)]
    struct PageWidth {
        open: bool,
        guard: bool,
        zooms: usize,
    }

    impl PageWidthHost for PageWidth {
        fn document_open(&mut self) -> bool {
            self.open
        }

        fn guard_checked(&mut self) -> bool {
            self.guard
        }

        fn zoom_to_extent(&mut self, _extent: ZoomExtent) {
            self.zooms += 1;
        }
    }

    #[test]
    fn page_width_needs_both_a_document_and_the_recovered_guard() {
        let mut ready = PageWidth {
            open: true,
            guard: true,
            ..PageWidth::default()
        };
        assert!(zoom_to_page_width(&mut ready));
        assert_eq!(ready.zooms, 1);

        for host in [
            &mut PageWidth {
                open: true,
                ..PageWidth::default()
            },
            &mut PageWidth {
                guard: true,
                ..PageWidth::default()
            },
        ] {
            assert!(!zoom_to_page_width(host));
            assert_eq!(host.zooms, 0);
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum PopupStep {
        Overlay,
        Cancel(bool),
        Context,
    }

    #[derive(Debug, Default)]
    struct Popup {
        running: bool,
        steps: Vec<PopupStep>,
    }

    impl PopupMenuHost for Popup {
        fn hide_overlay(&mut self) {
            self.steps.push(PopupStep::Overlay);
        }

        fn command_running(&mut self) -> bool {
            self.running
        }

        fn set_cancel_enabled(&mut self, enabled: bool) {
            self.steps.push(PopupStep::Cancel(enabled));
        }

        fn build_context_entries(&mut self) {
            self.steps.push(PopupStep::Context);
        }
    }

    #[test]
    fn the_popup_offers_cancel_only_while_a_command_runs() {
        let mut idle = Popup::default();
        popup_opening(&mut idle);
        assert_eq!(
            idle.steps,
            [
                PopupStep::Overlay,
                PopupStep::Cancel(false),
                PopupStep::Context
            ]
        );

        let mut busy = Popup {
            running: true,
            ..Popup::default()
        };
        popup_opening(&mut busy);
        assert!(busy.steps.contains(&PopupStep::Cancel(true)));
    }

    #[derive(Debug, Default)]
    struct Hints {
        hint: String,
        written: Vec<String>,
    }

    impl StatusHintHost for Hints {
        fn application_hint(&mut self) -> String {
            self.hint.clone()
        }

        fn set_status_hint(&mut self, text: &str) {
            self.written.push(text.to_owned());
        }
    }

    #[test]
    fn the_hint_is_copied_whole() {
        let mut host = Hints {
            hint: "Zoom|Click: Zoom In".to_owned(),
            ..Hints::default()
        };

        hint_changed(&mut host);

        assert_eq!(host.written, ["Zoom|Click: Zoom In"]);
    }

    #[derive(Debug, Default)]
    struct Deactivate {
        exists: bool,
        flags: usize,
    }

    impl DeactivateHost for Deactivate {
        fn watcher_exists(&mut self) -> bool {
            self.exists
        }

        fn flag_watcher(&mut self) {
            self.flags += 1;
        }
    }

    #[test]
    fn deactivating_flags_the_watcher_when_it_exists() {
        let mut present = Deactivate {
            exists: true,
            ..Deactivate::default()
        };
        assert!(editor_deactivated(&mut present));
        assert_eq!(present.flags, 1);

        let mut absent = Deactivate::default();
        assert!(!editor_deactivated(&mut absent));
        assert_eq!(absent.flags, 0);
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum ScrollStep {
        Stop,
        Track(u16, i32, i32),
    }

    #[derive(Debug, Default)]
    struct Scroll {
        running: bool,
        steps: Vec<ScrollStep>,
    }

    impl ScrollTimerHost for Scroll {
        fn stop_timer(&mut self) {
            self.steps.push(ScrollStep::Stop);
        }

        fn command_running(&mut self) -> bool {
            self.running
        }

        fn stored_pointer(&mut self) -> (i32, i32) {
            (40, 90)
        }

        fn current_buttons(&mut self) -> u16 {
            0x0001
        }

        fn track_pointer(&mut self, buttons: u16, x: i32, y: i32) {
            self.steps.push(ScrollStep::Track(buttons, x, y));
        }
    }

    #[test]
    fn the_scroll_timer_re_tracks_at_the_stored_position() {
        let mut host = Scroll {
            running: true,
            ..Scroll::default()
        };

        assert!(scroll_timer_fired(&mut host));

        assert_eq!(
            host.steps,
            [ScrollStep::Stop, ScrollStep::Track(0x0001, 40, 90)]
        );
    }

    #[test]
    fn with_no_command_the_scroll_timer_only_stops() {
        let mut host = Scroll::default();

        assert!(!scroll_timer_fired(&mut host));

        assert_eq!(host.steps, [ScrollStep::Stop]);
    }
}

mod option_tests {
    use super::*;

    const ALL_OPTIONS: [CheckedOption; 5] = [
        CheckedOption::PowerDissipation,
        CheckedOption::StressReport,
        CheckedOption::McuCodeDebugger,
        CheckedOption::HdlDebugger,
        CheckedOption::DigitalNodeStates,
    ];

    #[derive(Debug, Default)]
    struct Options {
        on: Vec<CheckedOption>,
        checks: Vec<(CheckedOption, bool)>,
    }

    impl CheckedOptionHost for Options {
        fn option_enabled(&mut self, option: CheckedOption) -> bool {
            self.on.contains(&option)
        }

        fn set_option_enabled(&mut self, option: CheckedOption, enabled: bool) {
            self.on.retain(|held| *held != option);
            if enabled {
                self.on.push(option);
            }
        }

        fn set_option_checked(&mut self, option: CheckedOption, checked: bool) {
            self.checks.push((option, checked));
        }
    }

    #[test]
    fn every_option_flips_independently_and_writes_its_check_mark() {
        let mut host = Options::default();

        for option in ALL_OPTIONS {
            assert!(toggle_checked_option(option, &mut host));
        }
        assert_eq!(host.on.len(), ALL_OPTIONS.len());

        assert!(!toggle_checked_option(
            CheckedOption::StressReport,
            &mut host
        ));
        assert!(!host.on.contains(&CheckedOption::StressReport));
        assert!(host.on.contains(&CheckedOption::PowerDissipation));

        assert_eq!(
            host.checks.last(),
            Some(&(CheckedOption::StressReport, false))
        );
    }

    #[derive(Debug, Default)]
    struct Labels {
        shown: bool,
        cleared: Vec<ViewAnnotation>,
        repaints: usize,
    }

    impl LabelValueHost for Labels {
        fn values_shown(&mut self) -> bool {
            self.shown
        }

        fn set_values_shown(&mut self, shown: bool) {
            self.shown = shown;
        }

        fn clear_annotation(&mut self, annotation: ViewAnnotation) {
            self.cleared.push(annotation);
        }

        fn repaint_canvas(&mut self) {
            self.repaints += 1;
        }
    }

    #[test]
    fn switching_values_on_leaves_the_dependent_annotations_alone() {
        let mut host = Labels::default();

        assert!(toggle_label_values(&mut host));

        assert!(host.cleared.is_empty());
        assert_eq!(host.repaints, 1);
    }

    #[test]
    fn switching_values_off_drags_units_and_tolerance_off_with_it() {
        let mut host = Labels {
            shown: true,
            ..Labels::default()
        };

        assert!(!toggle_label_values(&mut host));

        assert_eq!(
            host.cleared,
            [ViewAnnotation::Units, ViewAnnotation::Tolerance]
        );
        assert_eq!(host.repaints, 1);
    }

    #[derive(Debug, Default)]
    struct Zoom {
        open: bool,
        guard: bool,
        extents: Vec<ZoomExtent>,
    }

    impl PageWidthHost for Zoom {
        fn document_open(&mut self) -> bool {
            self.open
        }

        fn guard_checked(&mut self) -> bool {
            self.guard
        }

        fn zoom_to_extent(&mut self, extent: ZoomExtent) {
            self.extents.push(extent);
        }
    }

    #[test]
    fn the_two_zoom_entries_differ_only_in_their_extent() {
        let mut host = Zoom {
            open: true,
            guard: true,
            ..Zoom::default()
        };

        assert!(zoom_to_page_width(&mut host));
        assert!(zoom_to_whole_page(&mut host));

        assert_eq!(host.extents, [ZoomExtent::PageWidth, ZoomExtent::WholePage]);
    }

    #[test]
    fn both_zoom_entries_carry_the_same_recovered_guard() {
        let mut host = Zoom {
            open: true,
            ..Zoom::default()
        };

        assert!(!zoom_to_page_width(&mut host));
        assert!(!zoom_to_whole_page(&mut host));
        assert!(host.extents.is_empty());
    }

    #[derive(Debug, Default)]
    struct Popup {
        mode: u32,
        checks: Vec<(u32, bool)>,
    }

    impl InteractivePopupHost for Popup {
        fn current_mode(&mut self) -> u32 {
            self.mode
        }

        fn set_entry_checked(&mut self, index: u32, checked: bool) {
            self.checks.push((index, checked));
        }
    }

    #[test]
    fn the_interactive_popup_writes_every_entry_each_time() {
        let mut host = Popup {
            mode: 2,
            ..Popup::default()
        };

        interactive_popup_opening(&mut host);

        assert_eq!(
            host.checks,
            [(0, false), (1, false), (2, true), (3, false), (4, false),]
        );
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum SymbolStep {
        Busy(bool),
        Release,
        Reload,
        Repaint,
    }

    #[derive(Debug, Default)]
    struct Symbols {
        steps: Vec<SymbolStep>,
    }

    impl SymbolDatabaseHost for Symbols {
        fn set_busy_cursor(&mut self, busy: bool) {
            self.steps.push(SymbolStep::Busy(busy));
        }

        fn release_symbol_database(&mut self) {
            self.steps.push(SymbolStep::Release);
        }

        fn reload_symbol_database(&mut self) {
            self.steps.push(SymbolStep::Reload);
        }

        fn repaint_canvas(&mut self) {
            self.steps.push(SymbolStep::Repaint);
        }
    }

    #[test]
    fn the_symbol_reload_raises_the_busy_cursor_around_the_whole_step() {
        let mut host = Symbols::default();

        reread_symbol_database(&mut host);

        assert_eq!(
            host.steps,
            [
                SymbolStep::Busy(true),
                SymbolStep::Release,
                SymbolStep::Reload,
                SymbolStep::Busy(false),
                SymbolStep::Repaint,
            ]
        );
    }
}
