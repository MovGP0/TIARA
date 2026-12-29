use super::{
    AcceptOutcome, AnalysisOptionsCommitAdapter, AnalysisOptionsHostAdapter,
    AnalysisOptionsStartup, CommitEvent, DelayMode, ErcCellAlignment, ErcCellPresentation,
    ErcCellTone, IntegrationMethod, Message, NonlinearSolver, OPTIONS_PAGE_HELP_CONTEXT,
    OptionsPage, ValidationError, Window,
};
use crate::advanced_analysis_options::{AdvancedOptions, Message as AdvancedMessage};
use crate::analysis_options::{AnalysisOptions, ErcRule};

#[derive(Default)]
struct Recorder {
    persisted: Vec<(AnalysisOptions, AdvancedOptions)>,
    statistics: Vec<bool>,
    mixed_mode_invalidations: usize,
}

impl AnalysisOptionsCommitAdapter for Recorder {
    fn persist(&mut self, options: &AnalysisOptions, advanced_options: &AdvancedOptions) {
        self.persisted
            .push((options.clone(), advanced_options.clone()));
    }

    fn apply_runtime_statistics(&mut self, enabled: bool) {
        self.statistics.push(enabled);
    }

    fn invalidate_mixed_mode_design(&mut self) {
        self.mixed_mode_invalidations += 1;
    }
}

struct HostRecorder {
    startup: Option<AnalysisOptionsStartup>,
    loads: usize,
    releases: usize,
    help_contexts: Vec<(OptionsPage, u32)>,
}

impl HostRecorder {
    fn new(startup: AnalysisOptionsStartup) -> Self {
        Self {
            startup: Some(startup),
            loads: 0,
            releases: 0,
            help_contexts: Vec::new(),
        }
    }
}

impl AnalysisOptionsHostAdapter for HostRecorder {
    fn load_startup(&mut self) -> AnalysisOptionsStartup {
        self.loads += 1;
        self.startup.take().expect("startup is loaded once")
    }

    fn release_configuration(&mut self) {
        self.releases += 1;
    }

    fn set_page_help_context(&mut self, page: OptionsPage, help_context: u32) {
        self.help_contexts.push((page, help_context));
    }
}

fn advanced_options() -> AdvancedOptions {
    AdvancedOptions {
        rollback_enabled: true,
        rollback_subdivision: 2,
        library_search_list: "work".to_owned(),
        ..AdvancedOptions::default()
    }
}

fn update(window: &mut Window, message: Message) {
    window.update(message);
}

#[test]
fn host_startup_page_change_and_destroy_preserve_typed_lifetime() {
    let mut options = AnalysisOptions::default();
    options.performance.nonlinear_solver = 2;
    options.digital.delay_mode = 1;
    let mut host = HostRecorder::new(AnalysisOptionsStartup {
        options,
        advanced_options: advanced_options(),
        active_page: OptionsPage::DigitalSimulation,
    });
    let mut window = Window::from_host(&mut host);

    assert_eq!(host.loads, 1);
    assert_eq!(window.form_help_context(), super::HELP_CONTEXT);
    assert_eq!(window.active_page(), OptionsPage::DigitalSimulation);
    assert!(window.nonlinear_pwl_controls_enabled());
    assert!(window.glitch_toggle_enabled());

    window.options_page_changed(OptionsPage::Erc, &mut host);
    assert_eq!(window.active_page(), OptionsPage::Erc);
    assert_eq!(window.active_page_help_context(), OPTIONS_PAGE_HELP_CONTEXT);
    assert_eq!(
        host.help_contexts,
        vec![(OptionsPage::Erc, OPTIONS_PAGE_HELP_CONTEXT)]
    );

    window.form_destroy(&mut host);
    window.form_destroy(&mut host);
    assert_eq!(host.releases, 1);
    assert!(!window.is_visible());
}

#[test]
fn option_enums_have_complete_recovered_mappings_and_display_text() {
    let pages = [
        (OptionsPage::AnalogSimulation, "Analog simulation"),
        (OptionsPage::DigitalSimulation, "Digital simulation"),
        (OptionsPage::Diagram, "Diagram"),
        (OptionsPage::Miscellaneous, "Miscellaneous"),
        (OptionsPage::Erc, "ERC"),
    ];
    for (page, label) in pages {
        assert_eq!(page.to_string(), label);
    }

    let delay_modes = [
        (0, DelayMode::Default, "Default"),
        (1, DelayMode::Always, "Always"),
        (2, DelayMode::Ideal, "Ideal"),
    ];
    for (index, mode, label) in delay_modes {
        assert_eq!(DelayMode::from_recovered_index(index), Some(mode));
        assert_eq!(mode.to_string(), label);
    }
    assert_eq!(DelayMode::from_recovered_index(u8::MAX), None);

    let solvers = [
        (0, NonlinearSolver::NewtonRaphson, "Newton-Raphson"),
        (
            1,
            NonlinearSolver::NewtonRaphsonPwl,
            "Newton-Raphson (PWL models)",
        ),
        (
            2,
            NonlinearSolver::PwlModelsAndSolver,
            "PWL Models & Solver",
        ),
        (3, NonlinearSolver::PwlSearch, "PWL Search"),
    ];
    for (index, solver, label) in solvers {
        assert_eq!(NonlinearSolver::from_recovered_index(index), Some(solver));
        assert_eq!(solver.to_string(), label);
    }
    assert_eq!(NonlinearSolver::from_recovered_index(u8::MAX), None);
}

#[test]
fn erc_draw_selection_double_click_and_space_share_grid_rules() {
    let mut window = Window::new(AnalysisOptions::default(), advanced_options());
    assert_eq!(
        window.erc_cell_presentation(0, 1),
        Some(ErcCellPresentation {
            alignment: ErcCellAlignment::Right,
            tone: ErcCellTone::HeaderOrDuplicate,
        })
    );
    assert_eq!(
        window.erc_cell_presentation(2, 1),
        Some(ErcCellPresentation {
            alignment: ErcCellAlignment::Center,
            tone: ErcCellTone::HeaderOrDuplicate,
        })
    );
    assert!(!Window::can_select_erc_cell(true, 0, 1));
    assert!(!Window::can_select_erc_cell(false, 1, 1));
    assert!(!Window::can_select_erc_cell(true, 2, 1));
    assert!(Window::can_select_erc_cell(true, 1, 1));

    assert!(window.cycle_erc_grid_cell(1, 1));
    assert_eq!(window.erc_grid()[0][0], 'W');
    assert_eq!(
        window.erc_cell_presentation(1, 1).map(|cell| cell.tone),
        Some(ErcCellTone::Warning)
    );
    assert!(window.handle_erc_key_press(1, 1, ' '));
    assert_eq!(window.erc_grid()[0][0], 'E');
    assert!(window.cycle_erc_grid_cell(1, 1));
    assert_eq!(window.erc_grid()[0][0], ' ');
    assert!(!window.handle_erc_key_press(1, 1, 'x'));
    assert!(!window.cycle_erc_grid_cell(2, 1));
}

#[test]
fn solver_and_delay_changes_update_only_recovered_dependents() {
    let mut window = Window::new(AnalysisOptions::default(), advanced_options());
    window.synchronize_nonlinear_solver(NonlinearSolver::PwlSearch);
    assert_eq!(window.working().performance.nonlinear_solver, 3);
    assert!(window.nonlinear_pwl_controls_enabled());
    window.synchronize_nonlinear_solver(NonlinearSolver::NewtonRaphson);
    assert!(!window.nonlinear_pwl_controls_enabled());

    window.synchronize_delay_mode(DelayMode::Ideal);
    assert_eq!(window.working().digital.delay_mode, 2);
    assert!(!window.working().digital.glitch_control_enabled);
    assert!(!window.glitch_toggle_enabled());
    assert!(window.glitch_editor_enabled());
    window.update(Message::GlitchControlToggled(true));
    assert!(!window.working().digital.glitch_control_enabled);

    window.synchronize_delay_mode(DelayMode::Always);
    assert!(window.working().digital.glitch_control_enabled);
    assert!(window.glitch_toggle_enabled());
    assert!(window.glitch_editor_enabled());
}

#[test]
fn glitch_validation_accepts_one_percent_and_vetoes_one_invalid_close() {
    let mut window = Window::new(AnalysisOptions::default(), advanced_options());
    window.glitch_control_text = " 12.5%".to_owned();
    let mut recorder = Recorder::default();
    assert_eq!(window.accept(&mut recorder), AcceptOutcome::Accepted);
    assert!((recorder.persisted[0].0.digital.glitch_control_percent - 12.5).abs() < f64::EPSILON);
    assert!(
        super::parse_glitch_control(" +1.25e1%")
            .is_some_and(|value| { (value - 12.5).abs() < f64::EPSILON })
    );
    assert_eq!(super::parse_glitch_control("12.5 "), None);
    assert_eq!(super::parse_glitch_control("inf"), None);

    let mut invalid = Window::new(AnalysisOptions::default(), advanced_options());
    invalid.glitch_control_text = "50%%".to_owned();
    assert_eq!(
        invalid.accept(&mut Recorder::default()),
        AcceptOutcome::ValidationVeto
    );
    assert!(matches!(
        invalid.validation_error(),
        Some(ValidationError::InvalidGlitchControl(value)) if value == "50%%"
    ));
    assert!(
        !invalid.report_validation_error(ValidationError::InvalidGlitchControl("later".to_owned()))
    );
    assert!(!invalid.query_close());
    assert!(invalid.query_close());

    invalid.glitch_control_text = "-0.1".to_owned();
    assert_eq!(
        invalid.accept(&mut Recorder::default()),
        AcceptOutcome::ValidationVeto
    );
}

#[test]
fn erc_defaults_remain_staged_until_accept_and_commit_symmetrically() {
    let original = AnalysisOptions::default();
    let mut window = Window::new(original.clone(), advanced_options());
    window.reset_erc_defaults();
    assert_eq!(window.working().erc.matrix, original.erc.matrix);
    assert_eq!(window.working().erc.apply_rules, original.erc.apply_rules);
    assert_eq!(
        window.working().erc.warn_unconnected_pins,
        original.erc.warn_unconnected_pins
    );
    assert_eq!(
        window.working().erc.check_unconnected_wires,
        original.erc.check_unconnected_wires
    );
    assert_eq!(window.erc_grid()[0][1], '.');
    window.commit_erc_grid();
    assert_eq!(window.working().erc.matrix.rule(1, 3), Some(ErcRule::Error));
    assert_eq!(window.working().erc.matrix.rule(3, 1), Some(ErcRule::Error));
    assert_eq!(
        window.working().erc.matrix.rule(0, 8),
        Some(ErcRule::Warning)
    );
}

#[test]
fn dependent_enablement_preserves_values() {
    let mut options = AnalysisOptions::default();
    options.performance.maximum_threads = 12;
    options.performance.matrix_compilation = true;
    options.performance.matrix_solver = 3;
    let mut window = Window::new(options, advanced_options());
    let glitch_text = window.glitch_control_text.clone();
    window.synchronize_glitch_control(false);
    window.synchronize_acceleration_controls(false);
    window.update(Message::MaximumThreadsChanged(3));
    window.update(Message::MatrixCompilationToggled(false));

    assert!(!window.glitch_editor_enabled());
    assert_eq!(window.glitch_control_text, glitch_text);
    assert!(!window.acceleration_controls_enabled());
    assert_eq!(window.working().performance.maximum_threads, 12);
    assert!(window.working().performance.matrix_compilation);
    assert_eq!(window.working().performance.matrix_solver, 3);
}

#[test]
fn integration_method_rebuilds_choices_and_resets_order_two() {
    let mut window = Window::new(AnalysisOptions::default(), advanced_options());
    window.rebuild_integration_orders(0);
    assert_eq!(window.integration_orders(), &[1, 2]);
    assert_eq!(window.selected_integration_order(), Some(2));
    window.rebuild_integration_orders(-1);
    assert_eq!(window.integration_orders(), &[1, 2, 3, 4, 5, 6]);
    assert_eq!(window.selected_integration_order(), Some(2));
    window.update(Message::IntegrationMethodChanged(IntegrationMethod::Gear));
    assert_eq!(window.integration_orders(), &[1, 2, 3, 4, 5, 6]);
}

#[test]
fn update_routes_every_analysis_options_message() {
    let mut window = Window::new(AnalysisOptions::default(), advanced_options());

    update(&mut window, Message::PageChanged(OptionsPage::Erc));
    update(&mut window, Message::GlitchControlChanged("10%".to_owned()));
    update(&mut window, Message::DelayModeChanged(DelayMode::Always));
    update(&mut window, Message::GlitchControlToggled(true));
    update(
        &mut window,
        Message::NonlinearSolverChanged(NonlinearSolver::PwlSearch),
    );
    update(&mut window, Message::AccelerationToggled(true));
    update(&mut window, Message::MaximumThreadsChanged(4));
    update(&mut window, Message::MatrixCompilationToggled(false));
    update(
        &mut window,
        Message::IntegrationMethodChanged(IntegrationMethod::Gear),
    );
    update(&mut window, Message::IntegrationOrderChanged(3));
    update(
        &mut window,
        Message::ErcCellChanged {
            row: 1,
            column: 1,
            marker: 'W',
        },
    );
    update(
        &mut window,
        Message::ErcCellDoubleClicked { row: 1, column: 1 },
    );
    update(
        &mut window,
        Message::ErcKeyPressed {
            row: 1,
            column: 1,
            key: ' ',
        },
    );
    update(&mut window, Message::ResetErcDefaults);
    update(&mut window, Message::RequestAdvancedOptions);
    update(&mut window, Message::Accept);

    assert_eq!(window.active_page(), OptionsPage::Erc);
    assert_eq!(window.glitch_control_text, "10%");
    assert_eq!(window.working().performance.maximum_threads, 4);
    assert!(!window.working().performance.matrix_compilation);
    assert_eq!(window.selected_integration_order(), Some(3));
    assert!(window.advanced_options_requested());
    assert_eq!(window.pending_commit_events(), &[CommitEvent::Persisted]);
    assert!(!window.is_visible());

    update(&mut window, Message::Cancel);
    assert!(window.pending_commit_events().is_empty());
}

#[test]
fn advanced_options_copy_back_requires_an_accepted_child() {
    let mut parent = Window::new(AnalysisOptions::default(), advanced_options());
    let mut cancelled = parent.advanced_options_window();
    cancelled.update(AdvancedMessage::LibrarySearchChanged(
        "cancelled".to_owned(),
    ));
    cancelled.cancel();
    assert!(!parent.apply_advanced_options_dialog(&cancelled));
    assert!(!parent.advanced_options_modified());

    let mut accepted = parent.advanced_options_window();
    accepted.update(AdvancedMessage::LibrarySearchChanged("accepted".to_owned()));
    accepted.capture_controls();
    assert!(parent.apply_advanced_options_dialog(&accepted));
    assert!(parent.advanced_options_modified());

    let mut equal_value = parent.advanced_options_window();
    equal_value.capture_controls();
    assert!(parent.apply_advanced_options_dialog(&equal_value));
    assert!(parent.advanced_options_modified());
}

#[test]
fn valid_accept_records_persistence_and_only_changed_live_effects() {
    let mut options = AnalysisOptions::default();
    options.results.statistics_enabled = false;
    options.digital.vhdl_mixed_mode = false;
    let mut window = Window::new(options, advanced_options());
    window.working.results.statistics_enabled = true;
    window.working.digital.vhdl_mixed_mode = true;
    let mut recorder = Recorder::default();
    assert_eq!(window.accept(&mut recorder), AcceptOutcome::Accepted);
    assert_eq!(recorder.persisted.len(), 1);
    assert_eq!(recorder.statistics, vec![true]);
    assert_eq!(recorder.mixed_mode_invalidations, 1);
    assert!(!window.is_visible());

    let mut unchanged = Window::new(AnalysisOptions::default(), advanced_options());
    unchanged.update(Message::Accept);
    assert_eq!(unchanged.pending_commit_events(), &[CommitEvent::Persisted]);
}
