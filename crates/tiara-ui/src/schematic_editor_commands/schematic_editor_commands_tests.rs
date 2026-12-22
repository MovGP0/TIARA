use super::*;

mod tests {
    use super::*;

    const ALL_ANALYSES: [AnalysisCommand; 18] = [
        AnalysisCommand::OperatingPoint,
        AnalysisCommand::NodalVoltages,
        AnalysisCommand::SymbolicAcTransfer,
        AnalysisCommand::SemiSymbolicAcTransfer,
        AnalysisCommand::SymbolicAcResult,
        AnalysisCommand::SemiSymbolicAcResult,
        AnalysisCommand::SymbolicDcResult,
        AnalysisCommand::SemiSymbolicDcResult,
        AnalysisCommand::SymbolicTransient,
        AnalysisCommand::PolesAndZeros,
        AnalysisCommand::FourierSeries,
        AnalysisCommand::DcOptimization,
        AnalysisCommand::AcOptimization,
        AnalysisCommand::AcOptimizationTransfer,
        AnalysisCommand::DcOptimizationTransfer,
        AnalysisCommand::TemperatureOptimization,
        AnalysisCommand::TableOfDcResults,
        AnalysisCommand::TableOfAcResults,
    ];

    #[derive(Debug, Default)]
    struct Analyses {
        run: Vec<AnalysisCommand>,
        recorded: Vec<String>,
    }

    impl AnalysisHost for Analyses {
        fn run_analysis(&mut self, command: AnalysisCommand) {
            self.run.push(command);
        }

        fn record_last_command(&mut self, name: &str) {
            self.recorded.push(name.to_owned());
        }
    }

    #[test]
    fn every_analysis_records_its_own_name() {
        let mut host = Analyses::default();

        for command in ALL_ANALYSES {
            run_analysis(command, &mut host);
        }

        assert_eq!(host.run, ALL_ANALYSES);
        assert_eq!(
            host.recorded,
            [
                "CalculateOperatingPointClick",
                "CalculateNodalVoltagesClick",
                "SymbolicACtrf1Click",
                "SemisymbolicACtrf1Click",
                "SACResMnuClick",
                "SSACResMnuClick",
                "SymbolicDCResult1Click",
                "SemisymbolicDCResult1Click",
                "SymbolicTransient1Click",
                "PolesAndZerosMnuClick",
                "FourierSeriesClick",
                "DCOptimizationClick",
                "ACOptimizationSingleClick",
                "ACOptimizationTransferClick",
                "DCOptimizationTransferClick",
                "TemperatureOptimizationClick",
                "mnTableofDCresultsClick",
                "mnTableofACresultsClick",
            ]
        );
    }

    #[test]
    fn the_names_are_all_distinct() {
        let mut names: Vec<&str> = ALL_ANALYSES.iter().map(|c| c.script_name()).collect();
        names.sort_unstable();
        let count = names.len();
        names.dedup();
        assert_eq!(names.len(), count);
    }

    #[test]
    fn the_symbolic_pairs_differ_only_in_their_flag() {
        for (symbolic, semi) in [
            (
                AnalysisCommand::SymbolicAcTransfer,
                AnalysisCommand::SemiSymbolicAcTransfer,
            ),
            (
                AnalysisCommand::SymbolicAcResult,
                AnalysisCommand::SemiSymbolicAcResult,
            ),
            (
                AnalysisCommand::SymbolicDcResult,
                AnalysisCommand::SemiSymbolicDcResult,
            ),
        ] {
            assert!(!symbolic.semi_symbolic());
            assert!(semi.semi_symbolic());
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Command {
        Transient,
        Exit,
        Grid,
        PinMarkers,
        ToolBar,
        ComponentBar,
        OptimizationTarget,
        ControlObject,
        Lock,
    }

    #[derive(Debug, Default)]
    struct Commands {
        seen: Vec<Command>,
    }

    impl EditorCommandHost for Commands {
        fn open_transient_analysis(&mut self) {
            self.seen.push(Command::Transient);
        }

        fn exit_editor(&mut self) {
            self.seen.push(Command::Exit);
        }

        fn toggle_grid(&mut self) {
            self.seen.push(Command::Grid);
        }

        fn toggle_pin_markers(&mut self) {
            self.seen.push(Command::PinMarkers);
        }

        fn toggle_tool_bar(&mut self) {
            self.seen.push(Command::ToolBar);
        }

        fn toggle_component_bar(&mut self) {
            self.seen.push(Command::ComponentBar);
        }

        fn select_optimization_target(&mut self) {
            self.seen.push(Command::OptimizationTarget);
        }

        fn select_control_object(&mut self) {
            self.seen.push(Command::ControlObject);
        }

        fn toggle_editor_lock(&mut self) {
            self.seen.push(Command::Lock);
        }
    }

    #[test]
    fn each_delegating_entry_reaches_its_own_shared_command() {
        let mut host = Commands::default();

        open_transient_analysis(&mut host);
        exit_editor(&mut host);
        toggle_grid(&mut host);
        toggle_pin_markers(&mut host);
        toggle_tool_bar(&mut host);
        toggle_component_bar(&mut host);
        select_optimization_target(&mut host);
        select_control_object(&mut host);
        toggle_editor_lock(&mut host);

        assert_eq!(
            host.seen,
            [
                Command::Transient,
                Command::Exit,
                Command::Grid,
                Command::PinMarkers,
                Command::ToolBar,
                Command::ComponentBar,
                Command::OptimizationTarget,
                Command::ControlObject,
                Command::Lock,
            ]
        );
    }

    #[derive(Debug, Default)]
    struct Modals {
        shown: Vec<ModalDialog>,
    }

    impl ModalDialogHost for Modals {
        fn show_modal(&mut self, dialog: ModalDialog) {
            self.shown.push(dialog);
        }
    }

    #[test]
    fn both_modal_entries_open_their_own_dialog() {
        let mut host = Modals::default();

        show_modal_dialog(ModalDialog::AnalysisMode, &mut host);
        show_modal_dialog(ModalDialog::MeasurementOptions, &mut host);
        show_modal_dialog(ModalDialog::InteractiveOptions, &mut host);
        show_modal_dialog(ModalDialog::ImportUserLibraries, &mut host);
        show_modal_dialog(ModalDialog::ComponentValueLimits, &mut host);
        show_modal_dialog(ModalDialog::GlobalParameters, &mut host);
        show_modal_dialog(ModalDialog::Reconcile, &mut host);
        show_modal_dialog(ModalDialog::About, &mut host);
        show_modal_dialog(ModalDialog::BillOfMaterials, &mut host);
        show_modal_dialog(ModalDialog::ExportNetlist, &mut host);
        show_modal_dialog(ModalDialog::LtSpiceImport, &mut host);

        assert_eq!(
            host.shown,
            [
                ModalDialog::AnalysisMode,
                ModalDialog::MeasurementOptions,
                ModalDialog::InteractiveOptions,
                ModalDialog::ImportUserLibraries,
                ModalDialog::ComponentValueLimits,
                ModalDialog::GlobalParameters,
                ModalDialog::Reconcile,
                ModalDialog::About,
                ModalDialog::BillOfMaterials,
                ModalDialog::ExportNetlist,
                ModalDialog::LtSpiceImport,
            ]
        );
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum WindowStep {
        Prepare(ToolWindow),
        Show(ToolWindow, i32),
    }

    #[derive(Debug, Default)]
    struct Windows {
        steps: Vec<WindowStep>,
    }

    impl ToolWindowHost for Windows {
        fn prepare_window(&mut self, window: ToolWindow) {
            self.steps.push(WindowStep::Prepare(window));
        }

        fn show_window(&mut self, window: ToolWindow, show_command: i32) {
            self.steps.push(WindowStep::Show(window, show_command));
        }
    }

    #[test]
    fn both_result_windows_are_prepared_then_restored() {
        let mut host = Windows::default();

        show_tool_window(ToolWindow::DiagramWindow, &mut host);
        show_tool_window(ToolWindow::EquationEditor, &mut host);

        assert_eq!(
            host.steps,
            [
                WindowStep::Prepare(ToolWindow::DiagramWindow),
                WindowStep::Show(ToolWindow::DiagramWindow, RESTORE_SHOW_COMMAND),
                WindowStep::Prepare(ToolWindow::EquationEditor),
                WindowStep::Show(ToolWindow::EquationEditor, RESTORE_SHOW_COMMAND),
            ]
        );
    }

    #[derive(Debug, Default)]
    struct Faults {
        menu: bool,
        button: bool,
        applied: Vec<bool>,
        pressed: Vec<bool>,
    }

    impl FaultDisplayHost for Faults {
        fn set_faults_enabled(&mut self, enabled: bool) {
            self.applied.push(enabled);
            self.menu = enabled;
        }

        fn menu_checked(&mut self) -> bool {
            self.menu
        }

        fn button_pressed(&mut self) -> bool {
            self.button
        }

        fn set_button_pressed(&mut self, pressed: bool) {
            self.pressed.push(pressed);
        }
    }

    #[test]
    fn the_menu_entry_flips_its_own_check_mark() {
        let mut host = Faults::default();

        assert!(toggle_faults_from_menu(&mut host));
        assert!(!toggle_faults_from_menu(&mut host));

        assert_eq!(host.applied, [true, false]);
    }

    #[test]
    fn the_button_applies_its_new_state_and_syncs_back_from_the_menu() {
        let mut host = Faults {
            button: true,
            ..Faults::default()
        };

        assert!(toggle_faults_from_button(&mut host));

        assert_eq!(host.applied, [true]);
        assert_eq!(host.pressed, [true]);
    }

    #[test]
    fn a_refused_change_snaps_the_button_back() {
        #[derive(Debug, Default)]
        struct Refusing {
            pressed: Vec<bool>,
        }

        impl FaultDisplayHost for Refusing {
            fn set_faults_enabled(&mut self, _enabled: bool) {}

            fn menu_checked(&mut self) -> bool {
                false
            }

            fn button_pressed(&mut self) -> bool {
                true
            }

            fn set_button_pressed(&mut self, pressed: bool) {
                self.pressed.push(pressed);
            }
        }

        let mut host = Refusing::default();

        assert!(!toggle_faults_from_button(&mut host));
        assert_eq!(host.pressed, [false]);
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum NewStep {
        New,
        Defaults,
    }

    #[derive(Debug, Default)]
    struct NewSchematic {
        steps: Vec<NewStep>,
    }

    impl NewSchematicHost for NewSchematic {
        fn new_schematic(&mut self) {
            self.steps.push(NewStep::New);
        }

        fn apply_default_settings(&mut self) {
            self.steps.push(NewStep::Defaults);
        }
    }

    #[test]
    fn a_new_sheet_gets_the_configured_defaults() {
        let mut host = NewSchematic::default();

        new_schematic(&mut host);

        assert_eq!(host.steps, [NewStep::New, NewStep::Defaults]);
    }

    #[derive(Debug, Default)]
    struct Exceptions {
        shown: Vec<String>,
    }

    impl ExceptionHost for Exceptions {
        fn show_exception(&mut self, message: &str) {
            self.shown.push(message.to_owned());
        }
    }

    #[test]
    fn an_exception_is_passed_through_unchanged() {
        let mut host = Exceptions::default();

        handle_exception("Division by zero", &mut host);

        assert_eq!(host.shown, ["Division by zero"]);
    }
}

mod bar_tests {
    use super::*;

    #[derive(Debug, Default)]
    struct Bars {
        tool_bar: bool,
        component_bar: bool,
        tool_bar_writes: Vec<bool>,
    }

    impl EditorBarHost for Bars {
        fn tool_bar_visible(&mut self) -> bool {
            self.tool_bar
        }

        fn set_tool_bar_visible(&mut self, visible: bool) {
            self.tool_bar = visible;
            self.tool_bar_writes.push(visible);
        }

        fn component_bar_visible(&mut self) -> bool {
            self.component_bar
        }

        fn set_component_bar_visible(&mut self, visible: bool) {
            self.component_bar = visible;
        }
    }

    #[test]
    fn the_tool_bar_entry_flips_its_own_visibility() {
        let mut host = Bars::default();

        assert!(toggle_tool_bar_visibility(&mut host));
        assert!(!toggle_tool_bar_visibility(&mut host));

        assert_eq!(host.tool_bar_writes, [true, false]);
    }

    #[test]
    fn showing_the_component_bar_re_docks_the_tool_bar_below_it() {
        let mut host = Bars {
            tool_bar: true,
            ..Bars::default()
        };

        assert!(toggle_component_bar_visibility(&mut host));

        assert!(host.component_bar);
        assert_eq!(host.tool_bar_writes, [false, true]);
    }

    #[test]
    fn a_tool_bar_the_user_hid_stays_hidden() {
        let mut host = Bars::default();

        assert!(toggle_component_bar_visibility(&mut host));

        assert!(host.component_bar);
        assert_eq!(host.tool_bar_writes, [false]);
        assert!(!host.tool_bar);
    }

    #[test]
    fn hiding_the_component_bar_leaves_the_tool_bar_alone() {
        let mut host = Bars {
            tool_bar: true,
            component_bar: true,
            ..Bars::default()
        };

        assert!(!toggle_component_bar_visibility(&mut host));

        assert!(!host.component_bar);
        assert!(host.tool_bar_writes.is_empty());
    }

    #[derive(Debug, Default)]
    struct Layout {
        destroying: bool,
        relayouts: usize,
    }

    impl EditorLayoutHost for Layout {
        fn destroying(&mut self) -> bool {
            self.destroying
        }

        fn relayout(&mut self) {
            self.relayouts += 1;
        }
    }

    #[test]
    fn a_resize_re_lays_out_the_editor() {
        let mut host = Layout::default();

        assert!(editor_resized(&mut host));

        assert_eq!(host.relayouts, 1);
    }

    #[test]
    fn a_form_being_destroyed_does_not_re_lay_itself_out() {
        let mut host = Layout {
            destroying: true,
            ..Layout::default()
        };

        assert!(!editor_resized(&mut host));

        assert_eq!(host.relayouts, 0);
    }
}

mod shared_command_tests {
    use super::*;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Shared {
        RunLast,
        LeaveMacro,
        Find,
        Bitmap,
        Pcb,
        Renumber,
        Quit,
        ExamSelection,
    }

    #[derive(Debug, Default)]
    struct Host {
        seen: Vec<Shared>,
    }

    impl SharedCommandHost for Host {
        fn run_last_simulation(&mut self) {
            self.seen.push(Shared::RunLast);
        }

        fn leave_macro(&mut self) {
            self.seen.push(Shared::LeaveMacro);
        }

        fn find_component(&mut self) {
            self.seen.push(Shared::Find);
        }

        fn change_bitmap(&mut self) {
            self.seen.push(Shared::Bitmap);
        }

        fn start_pcb_designer(&mut self) {
            self.seen.push(Shared::Pcb);
        }

        fn renumber_components(&mut self) {
            self.seen.push(Shared::Renumber);
        }

        fn quit_application(&mut self) {
            self.seen.push(Shared::Quit);
        }

        fn open_exam_selection(&mut self) {
            self.seen.push(Shared::ExamSelection);
        }
    }

    #[test]
    fn each_entry_reaches_its_own_shared_command() {
        let mut host = Host::default();

        run_last_simulation(&mut host);
        leave_macro(&mut host);
        find_component(&mut host);
        change_bitmap(&mut host);
        start_pcb_designer(&mut host);
        renumber_components(&mut host);
        quit_application(&mut host);
        open_exam_selection(&mut host);

        assert_eq!(
            host.seen,
            [
                Shared::RunLast,
                Shared::LeaveMacro,
                Shared::Find,
                Shared::Bitmap,
                Shared::Pcb,
                Shared::Renumber,
                Shared::Quit,
                Shared::ExamSelection,
            ]
        );
    }

    #[derive(Debug, Default)]
    struct Diagrams {
        shown: usize,
    }

    impl DiagramWindowHost for Diagrams {
        fn show_tagged_diagram(&mut self) {
            self.shown += 1;
        }
    }

    #[test]
    fn the_diagram_entry_shows_the_window_it_carries() {
        let mut host = Diagrams::default();

        show_tagged_diagram(&mut host);

        assert_eq!(host.shown, 1);
    }

    #[derive(Debug, Default)]
    struct Modes {
        tag: u8,
        stored: Vec<u8>,
        applied: Vec<u8>,
    }

    impl InteractiveModeHost for Modes {
        fn tagged_mode(&mut self) -> u8 {
            self.tag
        }

        fn store_default_mode(&mut self, mode: u8) {
            self.stored.push(mode);
        }

        fn apply_mode(&mut self, mode: u8) {
            self.applied.push(mode);
        }
    }

    #[test]
    fn the_chosen_mode_becomes_the_default_before_it_is_applied() {
        let mut host = Modes {
            tag: 3,
            ..Modes::default()
        };

        assert_eq!(select_interactive_mode(&mut host), 3);

        assert_eq!(host.stored, [3]);
        assert_eq!(host.applied, [3]);
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum LangStep {
        Stop,
        Reapply,
    }

    #[derive(Debug, Default)]
    struct Language {
        steps: Vec<LangStep>,
    }

    impl LanguageTimerHost for Language {
        fn stop_language_timer(&mut self) {
            self.steps.push(LangStep::Stop);
        }

        fn reapply_language(&mut self) {
            self.steps.push(LangStep::Reapply);
        }
    }

    #[test]
    fn the_language_timer_stops_before_it_does_the_work() {
        let mut host = Language::default();

        language_timer_fired(&mut host);

        assert_eq!(host.steps, [LangStep::Stop, LangStep::Reapply]);
    }
}

mod guarded_and_tool_tests {
    use super::*;

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum Step {
        Result(GuardedAnalysis),
        Record(String),
    }

    #[derive(Debug, Default)]
    struct Guarded {
        refuse: bool,
        steps: Vec<Step>,
    }

    impl GuardedAnalysisHost for Guarded {
        fn refused(&mut self, _analysis: GuardedAnalysis) -> bool {
            self.refuse
        }

        fn show_result(&mut self, analysis: GuardedAnalysis) {
            self.steps.push(Step::Result(analysis));
        }

        fn record_last_command(&mut self, name: &str) {
            self.steps.push(Step::Record(name.to_owned()));
        }
    }

    #[test]
    fn a_guarded_analysis_shows_its_result_and_records_itself() {
        let mut host = Guarded::default();

        assert!(run_guarded_analysis(
            GuardedAnalysis::AcPhasorDiagram,
            &mut host
        ));

        assert_eq!(
            host.steps,
            [
                Step::Result(GuardedAnalysis::AcPhasorDiagram),
                Step::Record("ACVectorDiagramClick".to_owned()),
            ]
        );
    }

    #[test]
    fn the_steady_state_solver_has_no_separate_result_step() {
        let mut host = Guarded::default();

        assert!(run_guarded_analysis(
            GuardedAnalysis::SteadyStateSolver,
            &mut host
        ));

        assert_eq!(
            host.steps,
            [Step::Record("SteadyStateSolverClick".to_owned())]
        );
    }

    #[test]
    fn a_refused_analysis_leaves_the_replay_name_alone() {
        let mut host = Guarded {
            refuse: true,
            ..Guarded::default()
        };

        for analysis in [
            GuardedAnalysis::SteadyStateSolver,
            GuardedAnalysis::AcTimeFunction,
            GuardedAnalysis::AcPhasorDiagram,
            GuardedAnalysis::NetworkAnalysis,
            GuardedAnalysis::DcTransferCharacteristic,
            GuardedAnalysis::TemperatureAnalysis,
            GuardedAnalysis::AcTransferCharacteristic,
            GuardedAnalysis::Noise,
            GuardedAnalysis::AcMultiSine,
        ] {
            assert!(!run_guarded_analysis(analysis, &mut host));
        }

        assert!(host.steps.is_empty());
    }

    #[test]
    fn the_guarded_names_are_distinct() {
        let names = [
            GuardedAnalysis::SteadyStateSolver.script_name(),
            GuardedAnalysis::AcTimeFunction.script_name(),
            GuardedAnalysis::AcPhasorDiagram.script_name(),
            GuardedAnalysis::NetworkAnalysis.script_name(),
            GuardedAnalysis::DcTransferCharacteristic.script_name(),
            GuardedAnalysis::TemperatureAnalysis.script_name(),
            GuardedAnalysis::AcTransferCharacteristic.script_name(),
            GuardedAnalysis::Noise.script_name(),
            GuardedAnalysis::AcMultiSine.script_name(),
        ];
        let mut sorted = names;
        sorted.sort_unstable();
        let mut deduped = sorted.to_vec();
        deduped.dedup();
        assert_eq!(deduped.len(), names.len());
    }

    #[derive(Debug, Default)]
    struct Library {
        run: Vec<(LibraryTask, u8)>,
    }

    impl LibraryTaskHost for Library {
        fn run_library_task(&mut self, task: LibraryTask, mode: u8) {
            self.run.push((task, mode));
        }
    }

    #[test]
    fn both_library_entries_pass_the_same_recovered_mode() {
        let mut host = Library::default();

        run_library_task(LibraryTask::Rebuild, &mut host);
        run_library_task(LibraryTask::Recompile, &mut host);

        assert_eq!(
            host.run,
            [
                (LibraryTask::Rebuild, LIBRARY_TASK_MODE),
                (LibraryTask::Recompile, LIBRARY_TASK_MODE),
            ]
        );
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum CloudStep {
        In,
        Out,
        Clear,
    }

    #[derive(Debug, Default)]
    struct Cloud {
        steps: Vec<CloudStep>,
    }

    impl CloudSessionHost for Cloud {
        fn log_in(&mut self) {
            self.steps.push(CloudStep::In);
        }

        fn log_out(&mut self) {
            self.steps.push(CloudStep::Out);
        }

        fn clear_session(&mut self) {
            self.steps.push(CloudStep::Clear);
        }
    }

    #[test]
    fn logging_out_also_clears_the_session() {
        let mut host = Cloud::default();

        cloud_log_in(&mut host);
        cloud_log_out(&mut host);

        assert_eq!(
            host.steps,
            [CloudStep::In, CloudStep::Out, CloudStep::Clear]
        );
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum ToolStep {
        Python,
        Testcard,
        Block,
    }

    #[derive(Debug, Default)]
    struct Tools {
        blocked: bool,
        steps: Vec<ToolStep>,
    }

    impl ToolCommandHost for Tools {
        fn open_python_shell(&mut self) {
            self.steps.push(ToolStep::Python);
        }

        fn close_testcard(&mut self) {
            self.steps.push(ToolStep::Testcard);
        }

        fn editing_blocked(&mut self) -> bool {
            self.blocked
        }

        fn insert_block(&mut self) {
            self.steps.push(ToolStep::Block);
        }
    }

    #[test]
    fn the_tool_entries_reach_their_own_commands() {
        let mut host = Tools::default();

        open_python_shell(&mut host);
        close_testcard(&mut host);
        assert!(insert_block(&mut host));

        assert_eq!(
            host.steps,
            [ToolStep::Python, ToolStep::Testcard, ToolStep::Block]
        );
    }

    #[test]
    fn a_blocked_editor_inserts_no_block() {
        let mut host = Tools {
            blocked: true,
            ..Tools::default()
        };

        assert!(!insert_block(&mut host));
        assert!(host.steps.is_empty());
    }
}

mod arrange_and_window_tests {
    use super::*;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Step {
        Arrange(ArrangeStep),
        Changed,
        Repaint,
    }

    #[derive(Debug, Default)]
    struct Arrange {
        blocked: bool,
        steps: Vec<Step>,
    }

    impl ArrangeHost for Arrange {
        fn editing_blocked(&mut self) -> bool {
            self.blocked
        }

        fn arrange_selection(&mut self, step: ArrangeStep) {
            self.steps.push(Step::Arrange(step));
        }

        fn mark_document_changed(&mut self) {
            self.steps.push(Step::Changed);
        }

        fn repaint_canvas(&mut self) {
            self.steps.push(Step::Repaint);
        }
    }

    #[test]
    fn every_arrange_entry_moves_marks_and_repaints() {
        for step in [
            ArrangeStep::ToFront,
            ArrangeStep::ToBack,
            ArrangeStep::Forward,
            ArrangeStep::Backward,
        ] {
            let mut host = Arrange::default();

            assert!(arrange_selection(step, &mut host));

            assert_eq!(
                host.steps,
                [Step::Arrange(step), Step::Changed, Step::Repaint]
            );
        }
    }

    #[test]
    fn a_blocked_editor_arranges_nothing() {
        let mut host = Arrange {
            blocked: true,
            ..Arrange::default()
        };

        assert!(!arrange_selection(ArrangeStep::ToFront, &mut host));
        assert!(host.steps.is_empty());
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum WindowStep {
        Create,
        Bind,
        Show,
        Front,
    }

    #[derive(Debug, Default)]
    struct Windows {
        existing: Vec<SingletonWindow>,
        steps: Vec<WindowStep>,
    }

    impl SingletonWindowHost for Windows {
        fn window_exists(&mut self, window: SingletonWindow) -> bool {
            self.existing.contains(&window)
        }

        fn create_window(&mut self, window: SingletonWindow) {
            self.existing.push(window);
            self.steps.push(WindowStep::Create);
        }

        fn bind_to_editor(&mut self, _window: SingletonWindow) {
            self.steps.push(WindowStep::Bind);
        }

        fn show_window(&mut self, _window: SingletonWindow) {
            self.steps.push(WindowStep::Show);
        }

        fn bring_to_front(&mut self, _window: SingletonWindow) {
            self.steps.push(WindowStep::Front);
        }
    }

    #[test]
    fn the_component_explorer_is_bound_to_the_editor_when_it_is_created() {
        let mut host = Windows::default();

        assert!(open_singleton_window(
            SingletonWindow::ComponentExplorer,
            &mut host
        ));

        assert_eq!(
            host.steps,
            [
                WindowStep::Create,
                WindowStep::Bind,
                WindowStep::Show,
                WindowStep::Front
            ]
        );
    }

    #[test]
    fn the_design_tool_is_raised_on_every_click() {
        let mut host = Windows::default();

        assert!(open_singleton_window(
            SingletonWindow::DesignTool,
            &mut host
        ));
        assert!(!open_singleton_window(
            SingletonWindow::DesignTool,
            &mut host
        ));

        assert_eq!(
            host.steps,
            [
                WindowStep::Create,
                WindowStep::Show,
                WindowStep::Front,
                WindowStep::Show,
                WindowStep::Front,
            ]
        );
    }

    #[test]
    fn a_second_click_on_the_serial_monitor_does_nothing() {
        let mut host = Windows::default();

        assert!(open_singleton_window(
            SingletonWindow::SerialMonitor,
            &mut host
        ));
        assert!(!open_singleton_window(
            SingletonWindow::SerialMonitor,
            &mut host
        ));

        assert_eq!(host.steps, [WindowStep::Create, WindowStep::Show]);
    }

    #[derive(Debug, Default)]
    struct Options {
        accept: bool,
        commits: usize,
    }

    impl AnalysisOptionsHost for Options {
        fn show_analysis_options(&mut self) -> bool {
            self.accept
        }

        fn commit_analysis_options(&mut self) {
            self.commits += 1;
        }
    }

    #[test]
    fn the_analysis_options_are_kept_only_when_the_dialog_is_accepted() {
        let mut accepted = Options {
            accept: true,
            ..Options::default()
        };
        assert!(edit_analysis_options(&mut accepted));
        assert_eq!(accepted.commits, 1);

        let mut cancelled = Options::default();
        assert!(!edit_analysis_options(&mut cancelled));
        assert_eq!(cancelled.commits, 0);
    }

    #[derive(Debug, Default)]
    struct Copying {
        code_component: bool,
        editor_open: bool,
        from_code: usize,
        from_schematic: usize,
    }

    impl CopyHost for Copying {
        fn code_component_selected(&mut self) -> bool {
            self.code_component
        }

        fn code_editor_open(&mut self) -> bool {
            self.editor_open
        }

        fn copy_from_code_editor(&mut self) {
            self.from_code += 1;
        }

        fn copy_schematic_selection(&mut self) {
            self.from_schematic += 1;
        }
    }

    #[test]
    fn copy_follows_the_open_code_editor_when_there_is_one() {
        let mut host = Copying {
            code_component: true,
            editor_open: true,
            ..Copying::default()
        };

        assert!(copy_selection(&mut host));

        assert_eq!(host.from_code, 1);
        assert_eq!(host.from_schematic, 0);
    }

    #[test]
    fn copy_falls_back_to_the_schematic() {
        for (code_component, editor_open) in [(true, false), (false, true), (false, false)] {
            let mut host = Copying {
                code_component,
                editor_open,
                ..Copying::default()
            };

            assert!(!copy_selection(&mut host));

            assert_eq!(host.from_schematic, 1);
            assert_eq!(host.from_code, 0);
        }
    }

    #[derive(Debug, Default)]
    struct Clock {
        start: Option<i32>,
        now: i32,
        text: Vec<String>,
    }

    impl ExamClockHost for Clock {
        fn exam_start(&mut self) -> Option<i32> {
            self.start
        }

        fn now(&mut self) -> i32 {
            self.now
        }

        fn set_clock_text(&mut self, text: &str) {
            self.text.push(text.to_owned());
        }
    }

    #[test]
    fn the_exam_clock_steps_rather_than_counting_continuously() {
        let mut host = Clock {
            start: Some(100),
            now: 143,
            ..Clock::default()
        };

        assert!(exam_clock_tick(&mut host));

        assert_eq!(host.text, ["40"]);
    }

    #[test]
    fn no_exam_leaves_the_clock_alone() {
        let mut host = Clock::default();

        assert!(!exam_clock_tick(&mut host));
        assert!(host.text.is_empty());
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum TeardownStep {
        Detach,
        Hide,
        Free,
    }

    #[derive(Debug, Default)]
    struct Teardown {
        steps: Vec<TeardownStep>,
    }

    impl EditorTeardownHost for Teardown {
        fn detach_window(&mut self) {
            self.steps.push(TeardownStep::Detach);
        }

        fn hide_overlay(&mut self) {
            self.steps.push(TeardownStep::Hide);
        }

        fn free_overlay(&mut self) {
            self.steps.push(TeardownStep::Free);
        }
    }

    #[test]
    fn the_overlay_is_hidden_before_it_is_freed() {
        let mut host = Teardown::default();

        destroy_editor(&mut host);

        assert_eq!(
            host.steps,
            [TeardownStep::Detach, TeardownStep::Hide, TeardownStep::Free]
        );
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum RestoreStep {
        Clear,
        Restore,
        Activate,
    }

    #[derive(Debug, Default)]
    struct Restore {
        companion: bool,
        reactivate: bool,
        steps: Vec<RestoreStep>,
    }

    impl RestoreHost for Restore {
        fn clear_minimized_flag(&mut self) {
            self.steps.push(RestoreStep::Clear);
        }

        fn companion_window(&mut self) -> bool {
            self.companion
        }

        fn restore_companion(&mut self) {
            self.steps.push(RestoreStep::Restore);
        }

        fn reactivate_companion(&mut self) -> bool {
            self.reactivate
        }

        fn activate_companion(&mut self) {
            self.steps.push(RestoreStep::Activate);
        }
    }

    #[test]
    fn restoring_raises_the_companion_and_re_activates_it_when_asked() {
        let mut host = Restore {
            companion: true,
            reactivate: true,
            ..Restore::default()
        };

        assert!(editor_restored(&mut host));

        assert_eq!(
            host.steps,
            [
                RestoreStep::Clear,
                RestoreStep::Restore,
                RestoreStep::Activate
            ]
        );
    }

    #[test]
    fn with_no_companion_only_the_flag_is_cleared() {
        let mut host = Restore::default();

        assert!(!editor_restored(&mut host));

        assert_eq!(host.steps, [RestoreStep::Clear]);
    }
}
