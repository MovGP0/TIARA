use super::*;
use std::path::PathBuf;
use tiara_core::analysis_options::ErcOptions;
use tiara_core::electrical_rules::{ObjectId, PresentationOptions};

fn settings() -> ElectricalRulesSettings {
    ElectricalRulesSettings {
        rules: ErcOptions::default(),
        presentation: PresentationOptions {
            automatic_enabled: true,
            show_on_warnings: true,
            recurse: false,
        },
    }
}

fn target(page: u64, object: u64) -> ResultTarget {
    ResultTarget {
        page: PageId(page),
        object: ObjectId(object),
        text_identifier: None,
    }
}

fn report(packed_result: i32, message: &str) -> CheckReport {
    CheckReport {
        packed_result,
        rows: vec![ResultRow {
            message: message.to_owned(),
            metadata: Some("checker".to_owned()),
            targets: vec![target(2, 10), target(2, 11)],
        }],
    }
}

struct Engine {
    report: CheckReport,
    calls: Vec<(GraphId, u8)>,
}

impl CheckEngine for Engine {
    fn check(
        &mut self,
        graph: GraphId,
        _settings: &ElectricalRulesSettings,
        mode: u8,
    ) -> Result<CheckReport, ErcUiError> {
        self.calls.push((graph, mode));
        Ok(self.report.clone())
    }
}

#[derive(Default)]
struct Navigation {
    page: Option<PageId>,
    context: Option<EditorContext>,
    events: Vec<String>,
}

impl EditorNavigation for Navigation {
    fn active_page(&self) -> Option<PageId> {
        self.page
    }
    fn switch_to_page(&mut self, page: PageId) {
        self.page = Some(page);
        self.events.push(format!("page:{}", page.0));
    }
    fn context(&self) -> Option<EditorContext> {
        self.context
    }
    fn clear_selection(&mut self) {
        self.events.push("clear".to_owned());
    }
    fn select_and_reveal(&mut self, target: &ResultTarget) {
        self.events.push(format!("select:{}", target.object.0));
    }
    fn reveal_text_target(&mut self, target: &ResultTarget) {
        self.events.push(format!("text:{}", target.object.0));
    }
    fn focus_schematic(&mut self) {
        self.events.push("focus".to_owned());
    }
}

#[derive(Default)]
struct Store(Vec<ElectricalRulesSettings>);
impl SettingsStore for Store {
    fn persist(&mut self, settings: &ElectricalRulesSettings) -> Result<(), ErcUiError> {
        self.0.push(settings.clone());
        Ok(())
    }
}

struct Source(Option<ElectricalRulesSettings>);
impl SettingsSource for Source {
    fn load(&mut self) -> Result<ElectricalRulesSettings, ErcUiError> {
        self.0
            .take()
            .ok_or_else(|| ErcUiError::Persistence("settings are unavailable".to_owned()))
    }
}

#[derive(Default)]
struct Help(Option<(PathBuf, u32)>);
impl HelpAdapter for Help {
    fn open_context(&mut self, base_help_file: &Path, context: u32) {
        self.0 = Some((base_help_file.to_owned(), context));
    }
}

struct Graph {
    executed: usize,
    status: i32,
}
impl GraphOperationAdapter for Graph {
    fn graph_id(&self) -> GraphId {
        GraphId(7)
    }
    fn execute(&mut self, _operation_code: u8, _argument: u16) -> i32 {
        self.executed += 1;
        self.status
    }
    fn selected_result(&mut self, alternate: bool) -> bool {
        alternate
    }
}

#[derive(Default)]
struct Errors {
    internal: usize,
    operation: Vec<(i32, u8)>,
}
impl ErrorReporter for Errors {
    fn internal_error(&mut self, _identity: &str) {
        self.internal += 1;
    }
    fn operation_error(&mut self, status: i32, event_kind: u8) {
        self.operation.push((status, event_kind));
    }
}

#[derive(Default)]
struct Placement {
    positions: Vec<WindowPosition>,
}

impl WindowPlacementAdapter for Placement {
    fn active_monitor_bounds(&mut self) -> MonitorBounds {
        MonitorBounds {
            left: 100,
            top: 50,
            width: 1_920,
            height: 1_080,
        }
    }

    fn window_size(&mut self) -> WindowSize {
        WindowSize {
            width: 500,
            height: 220,
        }
    }

    fn set_window_position(&mut self, position: WindowPosition) {
        self.positions.push(position);
    }
}

#[test]
fn form_creation_uses_shared_presentation_settings() {
    let settings = settings();
    let window = Window::new(settings.clone());
    assert_eq!(window.settings(), &settings);
    assert_eq!(window.visibility(), Visibility::Visible);
    assert_eq!(window.layout(), ResultLayout::Expanded);
    assert_eq!(window.focus(), FocusTarget::None);
}

#[test]
fn first_show_positions_near_monitor_corner_and_later_shows_are_noops() {
    let mut window = Window::new(settings());
    let mut placement = Placement::default();

    window.show(&mut placement);
    window.show(&mut placement);

    assert_eq!(
        placement.positions,
        [WindowPosition {
            left: 1_480,
            top: 790,
        }]
    );
}

#[test]
fn recheck_replaces_rows_focuses_results_and_applies_layout() -> Result<(), ErcUiError> {
    let mut window = Window::new(settings());
    window.rows = report(0, "old").rows;
    let mut engine = Engine {
        report: report(100, "new"),
        calls: Vec::new(),
    };
    window.recheck(GraphId(1), &mut engine)?;
    assert_eq!(engine.calls, [(GraphId(1), MANUAL_RECHECK_MODE)]);
    assert_eq!(window.rows()[0].message, "new");
    assert_eq!(window.focus(), FocusTarget::Results);
    assert_eq!(window.layout(), ResultLayout::InstructionVisible);
    Ok(())
}

#[test]
fn selected_row_clears_once_and_reveals_all_targets() {
    let mut window = Window::new(settings());
    window.rows = report(1, "row").rows;
    let mut navigation = Navigation {
        page: Some(PageId(1)),
        context: Some(EditorContext::NormalSchematic),
        events: Vec::new(),
    };
    window.select_result(0, &mut navigation);
    assert_eq!(
        navigation.events,
        ["page:2", "clear", "select:10", "select:11"]
    );
}

#[test]
fn missing_or_metadata_only_row_is_a_navigation_noop() {
    let mut window = Window::new(settings());
    window.rows.push(ResultRow {
        message: "summary".to_owned(),
        metadata: Some("checker".to_owned()),
        targets: Vec::new(),
    });
    let mut navigation = Navigation::default();
    window.select_result(0, &mut navigation);
    window.select_result(8, &mut navigation);
    assert!(navigation.events.is_empty());
}

#[test]
fn live_switches_do_not_run_a_check_and_close_persists() -> Result<(), ErcUiError> {
    let mut window = Window::new(settings());
    window.automatic_clicked(false);
    window.show_warnings_clicked(false);
    window.recurse_clicked(true);
    let mut store = Store::default();
    window.close_and_persist(&mut store)?;
    assert_eq!(window.visibility(), Visibility::Hidden);
    assert!(!store.0[0].presentation.automatic_enabled);
    assert!(!store.0[0].presentation.show_on_warnings);
    assert!(store.0[0].presentation.recurse);
    Ok(())
}

#[test]
fn settings_source_loads_the_complete_shared_state() -> Result<(), ErcUiError> {
    let expected = settings();
    let mut source = Source(Some(expected.clone()));
    assert_eq!(load_settings(&mut source)?, expected);
    Ok(())
}

#[test]
fn close_event_clears_highlights_without_hiding_the_window() {
    let window = Window::new(settings());
    let mut navigation = Navigation::default();
    Window::release_highlights_on_close(&mut navigation);
    assert_eq!(navigation.events, ["clear"]);
    assert_eq!(window.visibility(), Visibility::Visible);
}

#[test]
fn destruction_releases_the_application_window_reference() {
    let mut window = Some(Window::new(settings()));
    window.as_mut().expect("window").rows = report(1, "old").rows;
    destroy_window(&mut window);
    assert!(window.is_none());
}

#[test]
fn manual_open_reuses_hidden_window_and_replaces_results() -> Result<(), ErcUiError> {
    let mut retained = Window::new(settings());
    retained.visibility = Visibility::Hidden;
    retained.rows = report(1, "old").rows;
    let mut window = Some(retained);
    let mut engine = Engine {
        report: report(100, "new"),
        calls: Vec::new(),
    };
    open_and_recheck(&mut window, &settings(), GraphId(9), &mut engine)?;
    let window = window.as_ref().expect("window");
    assert_eq!(engine.calls, [(GraphId(9), MANUAL_RECHECK_MODE)]);
    assert_eq!(window.visibility(), Visibility::Visible);
    assert_eq!(window.rows()[0].message, "new");
    assert_eq!(window.rows().len(), 1);
    Ok(())
}

#[test]
fn automatic_report_replaces_rows_without_merging() {
    let mut window = Window::new(settings());
    window.rows = report(1, "old").rows;
    window.present_automatic_report(&settings(), report(100, "new"));
    assert_eq!(window.rows().len(), 1);
    assert_eq!(window.rows()[0].message, "new");
    assert_eq!(window.layout(), ResultLayout::InstructionVisible);
}

#[test]
fn help_uses_tina_chm_and_recovered_context() {
    let mut help = Help::default();
    Window::open_help(Path::new("install"), &mut help);
    assert_eq!(
        help.0,
        Some((PathBuf::from("install").join("TINA.CHM"), HELP_CONTEXT))
    );
}

#[test]
fn double_click_only_returns_focus_to_the_editor() {
    let mut window = Window::new(settings());
    let mut navigation = Navigation::default();
    window.focus_after_double_click(&mut navigation);
    assert_eq!(navigation.events, ["focus"]);
    assert_eq!(window.focus(), FocusTarget::Schematic);
}

#[test]
fn automatic_coordinator_reuses_window_and_continues_operation() -> Result<(), ErcUiError> {
    let mut window = None;
    let mut graph = Graph {
        executed: 0,
        status: -2,
    };
    let mut engine = Engine {
        report: report(100, "automatic"),
        calls: Vec::new(),
    };
    let mut state = AutomaticCoordinatorState::default();
    let mut errors = Errors::default();
    let outcome = coordinate_graph_operation(
        &mut window,
        Some(&mut graph),
        AutomaticCheckRequest {
            operation_code: 1,
            alternate_result: true,
            caller_suppressed: false,
            event_kind: 0,
            argument: 5,
        },
        &mut state,
        &settings(),
        &mut engine,
        &mut errors,
    )?;
    assert_eq!(
        outcome,
        GraphOperationOutcome::Completed {
            operation_status: -2,
            selected_result: true,
        }
    );
    assert_eq!(graph.executed, 1);
    assert_eq!(errors.operation, [(-2, 0)]);
    assert_eq!(
        window.as_ref().map(Window::visibility),
        Some(Visibility::Visible)
    );
    Ok(())
}

#[test]
fn null_graph_reports_internal_error_without_running_engine() -> Result<(), ErcUiError> {
    let mut window = None;
    let mut engine = Engine {
        report: report(100, "unused"),
        calls: Vec::new(),
    };
    let mut state = AutomaticCoordinatorState::default();
    let mut errors = Errors::default();
    let graph: Option<&mut Graph> = None;
    let outcome = coordinate_graph_operation(
        &mut window,
        graph,
        AutomaticCheckRequest {
            operation_code: 1,
            alternate_result: false,
            caller_suppressed: false,
            event_kind: 0,
            argument: 0,
        },
        &mut state,
        &settings(),
        &mut engine,
        &mut errors,
    )?;
    assert_eq!(outcome, GraphOperationOutcome::NullGraph);
    assert_eq!(errors.internal, 1);
    assert!(engine.calls.is_empty());
    Ok(())
}

#[test]
fn concrete_engine_runs_recovered_checker_for_registered_graph() -> Result<(), ErcUiError> {
    let graph = GraphId(42);
    let schematic = ErcSchematic {
        detailed_checks_available: true,
        wires: vec![tiara_core::electrical_rules::ErcWire {
            name: "W1".to_owned(),
            connected: false,
            target: target(3, 30),
        }],
        ..ErcSchematic::default()
    };
    let mut engine = SchematicCheckEngine::new([(graph, schematic)]);
    let mut window = Window::new(settings());

    window.recheck(graph, &mut engine)?;

    assert!(
        window
            .rows()
            .iter()
            .any(|row| row.message == "Unconnected wire: W1")
    );
    assert_eq!(window.layout(), ResultLayout::InstructionVisible);
    assert_eq!(
        engine
            .schematic(graph)
            .map(|schematic| schematic.engine_messages.as_slice()),
        Some(window.rows())
    );
    Ok(())
}

#[test]
fn concrete_engine_reports_an_unregistered_graph() {
    let mut engine = SchematicCheckEngine::default();

    let error = engine
        .check(GraphId(99), &settings(), MANUAL_RECHECK_MODE)
        .expect_err("missing graph must fail");

    assert_eq!(
        error,
        ErcUiError::Engine("No schematic is registered for graph 99".to_owned())
    );
}

#[test]
fn update_routes_every_erc_message() {
    let mut window = Window::new(settings());
    let action_messages = [
        (Message::Recheck, Action::Recheck),
        (Message::ResultSelected(3), Action::SelectResult(3)),
        (Message::ResultDoubleClicked, Action::FocusSchematic),
        (Message::Close, Action::Close),
        (Message::Help, Action::Help),
    ];

    for (message, expected) in action_messages {
        drop(window.update(message));
        assert_eq!(window.take_action(), Some(expected));
    }

    drop(window.update(Message::AutomaticChanged(false)));
    drop(window.update(Message::ShowWarningsChanged(false)));
    drop(window.update(Message::RecurseChanged(true)));
    assert!(!window.settings().presentation.automatic_enabled);
    assert!(!window.settings().presentation.show_on_warnings);
    assert!(window.settings().presentation.recurse);
}

#[test]
fn view_builds_for_enabled_disabled_and_instruction_states() {
    let mut window = Window::new(settings());
    drop(window.view());

    window.settings.presentation.automatic_enabled = false;
    window.layout = ResultLayout::InstructionVisible;
    window.rows = report(100, "warning").rows;
    drop(window.view());
}

#[test]
fn ui_errors_preserve_engine_and_persistence_messages() {
    assert_eq!(
        ErcUiError::Engine("engine failed".to_owned()).to_string(),
        "engine failed"
    );
    assert_eq!(
        ErcUiError::Persistence("save failed".to_owned()).to_string(),
        "save failed"
    );
}

#[test]
fn concrete_engine_insert_returns_the_replaced_schematic() {
    let graph = GraphId(7);
    let first = ErcSchematic::default();
    let second = ErcSchematic {
        detailed_checks_available: true,
        ..ErcSchematic::default()
    };
    let mut engine = SchematicCheckEngine::default();

    assert!(engine.insert(graph, first.clone()).is_none());
    assert_eq!(engine.insert(graph, second), Some(first));
}
