use super::*;

#[derive(Default)]
struct Browser(Vec<String>);

impl BrowserAdapter for Browser {
    fn open(&mut self, url: &str) {
        self.0.push(url.to_owned());
    }
}

#[derive(Default)]
struct Runner(Vec<ProcessCurveRequest>);

impl PythonRunnerAdapter for Runner {
    fn run(&mut self, request: &ProcessCurveRequest) {
        self.0.push(request.clone());
    }
}

#[derive(Default)]
struct Runtime {
    sources: Vec<String>,
    executions: Vec<PreparedPythonRunnerHandle>,
    releases: Vec<PreparedPythonRunnerHandle>,
}

impl PythonRuntimeAdapter for Runtime {
    fn initialize_runner(&mut self, source: &str) -> PreparedPythonRunnerHandle {
        self.sources.push(source.to_owned());
        PreparedPythonRunnerHandle(61)
    }
}

impl PythonExecutionAdapter for Runtime {
    fn execute_runner(&mut self, runner: PreparedPythonRunnerHandle) {
        self.executions.push(runner);
    }

    fn release_runner(&mut self, runner: PreparedPythonRunnerHandle) {
        self.releases.push(runner);
    }
}

#[derive(Default)]
struct Host(Vec<String>);

impl ProcessCurveHostAdapter for Host {
    fn show_working(&mut self, message: &str) {
        self.0.push(format!("show:{message}"));
    }

    fn hide_working(&mut self) {
        self.0.push("hide".to_owned());
    }

    fn pump_ui(&mut self) {
        self.0.push("pump".to_owned());
    }

    fn show_error(&mut self, message: &str) {
        self.0.push(format!("error:{message}"));
    }

    fn import_and_publish(&mut self) {
        self.0.push("publish".to_owned());
    }
}

#[derive(Default)]
struct Publisher(Vec<String>);

impl StagedResultPublisher for Publisher {
    fn publish_type_zero(&mut self, page: &StagedResultPage) {
        self.0.push(format!("zero:{}", page.name));
    }

    fn publish_type_one(&mut self, page: &StagedResultPage) {
        self.0.push(format!("one:{}", page.name));
    }
}

#[derive(Default)]
struct Execution(Vec<PreparedPythonRunnerHandle>);

impl PythonExecutionAdapter for Execution {
    fn execute_runner(&mut self, runner: PreparedPythonRunnerHandle) {
        self.0.push(runner);
    }
}

#[test]
fn fixed_definitions_return_typed_parameter_fields() {
    assert_eq!(
        parse_parameter_definition(BUTTERWORTH_DEFINITION, 0),
        Some(ParameterDefinition {
            name: "N".to_owned(),
            default_text: "3".to_owned(),
            parameter_type: ParameterType::Integer,
        })
    );
    assert_eq!(
        parse_parameter_definition(BUTTERWORTH_DEFINITION, 1),
        Some(ParameterDefinition {
            name: "Wn".to_owned(),
            default_text: "0.03".to_owned(),
            parameter_type: ParameterType::FloatingPoint,
        })
    );
    assert_eq!(parse_parameter_definition(UNIFORM_DEFINITION, 1), None);
}

#[test]
fn valid_butterworth_builds_typed_arguments_and_updates_settings() {
    let mut window = Window::default();
    drop(window.update(Message::OrderChanged("5".to_owned())));
    drop(window.update(Message::CutoffChanged("0.25".to_owned())));

    let Ok(request) = window.accept() else {
        panic!("valid Butterworth input must be accepted");
    };

    assert_eq!(
        request.arguments.get("filter"),
        Some(&ArgumentValue::Text("butterworth".to_owned()))
    );
    assert_eq!(request.arguments.get("N"), Some(&ArgumentValue::Integer(5)));
    assert_eq!(
        request.arguments.get("Wn"),
        Some(&ArgumentValue::FloatingPoint(0.25))
    );
    assert_eq!(window.settings().butterworth_order, 5);
    assert!((window.settings().butterworth_cutoff - 0.25).abs() < f64::EPSILON);
}

#[test]
fn valid_uniform_filter_omits_cutoff_and_can_run_through_the_adapter() {
    let mut window = Window::default();
    drop(window.update(Message::FilterSelected(FilterKind::UniformFilter)));
    drop(window.update(Message::OrderChanged("250".to_owned())));
    let Ok(request) = window.accept() else {
        panic!("valid uniform-filter input must be accepted");
    };
    let mut runner = Runner::default();

    assert!(window.run_accepted(&mut runner));
    assert_eq!(runner.0.as_slice(), std::slice::from_ref(&request));
    assert_eq!(
        request.arguments.get("filter"),
        Some(&ArgumentValue::Text("uniform_filter1d".to_owned()))
    );
    assert_eq!(request.arguments.get("Wn"), None);
    assert_eq!(window.settings().uniform_size, 250);
}

#[test]
fn invalid_order_blocks_exactly_one_close_attempt() {
    let mut window = Window::default();
    drop(window.update(Message::OrderChanged("101".to_owned())));

    assert_eq!(
        window.accept(),
        Err("N must be in range [1..100]".to_owned())
    );
    assert_eq!(
        window.validation_message(),
        Some("N must be in range [1..100]")
    );
    assert!(!window.close_query());
    assert!(window.close_query());
}

#[test]
fn invalid_cutoff_does_not_create_a_runner_request() {
    let mut window = Window::default();
    drop(window.update(Message::CutoffChanged("1".to_owned())));
    let mut runner = Runner::default();

    assert_eq!(
        window.accept(),
        Err("Wn must be greater than 0 and less than 1".to_owned())
    );
    assert!(!window.run_accepted(&mut runner));
    assert!(runner.0.is_empty());
}

#[test]
fn help_uses_the_selected_fixed_scipy_url() {
    let mut window = Window::default();
    let mut browser = Browser::default();
    window.open_selected_help(&mut browser);
    drop(window.update(Message::FilterSelected(FilterKind::UniformFilter)));
    window.open_selected_help(&mut browser);

    assert_eq!(browser.0, [BUTTERWORTH_HELP, UNIFORM_HELP]);
}

#[test]
fn initialization_replaces_only_the_dialog_invocation_context() {
    let mut window = Window::default();
    drop(window.update(Message::FilterSelected(FilterKind::UniformFilter)));

    window.initialize_context(
        "session/process-one",
        SourceCurveHandle(41),
        FilterSettingsHandle(51),
    );
    window.initialize_context(
        "session/process-two",
        SourceCurveHandle(42),
        FilterSettingsHandle(52),
    );

    assert_eq!(window.working_directory(), Path::new("session/process-two"));
    assert_eq!(window.source_curve(), Some(SourceCurveHandle(42)));
    assert_eq!(window.settings_owner(), Some(FilterSettingsHandle(52)));
    assert_eq!(window.selected, FilterKind::UniformFilter);
    assert_eq!(window.order_text, "100");
}

#[test]
fn filter_change_before_initialization_ready_is_a_noop() {
    let mut window = Window::default();
    window.set_filter_changes_enabled(false);

    let changed = window.change_filter_if_ready(FilterKind::UniformFilter);

    assert!(!changed);
    assert_eq!(window.selected, FilterKind::Butterworth);
    assert_eq!(window.order_text, "3");
    assert_eq!(window.cutoff_text, "0.03");
}

#[test]
fn ready_filter_change_rebuilds_parameter_defaults() {
    let mut window = Window::default();
    window.set_filter_changes_enabled(false);
    drop(window.update(Message::FilterSelected(FilterKind::UniformFilter)));
    window.set_filter_changes_enabled(true);

    drop(window.update(Message::FilterSelected(FilterKind::UniformFilter)));

    assert_eq!(window.selected, FilterKind::UniformFilter);
    assert_eq!(window.order_text, "100");
    assert_eq!(window.cutoff_text, "0.03");
}

#[test]
fn accepted_close_consumes_dialog_with_its_owned_state() {
    let mut window = Window::default();
    window.initialize_context(
        "session/process",
        SourceCurveHandle(41),
        FilterSettingsHandle(51),
    );
    let Ok(_) = window.accept() else {
        panic!("default filter input must be accepted");
    };

    window.close();
}

#[test]
fn form_creation_selects_first_filter_and_generates_curve_name() {
    let mut window = Window::default();
    drop(window.update(Message::FilterSelected(FilterKind::UniformFilter)));
    drop(window.update(Message::OrderChanged("250".to_owned())));
    let Ok(_) = window.accept() else {
        panic!("valid uniform-filter input must be accepted");
    };
    let mut curve_sequence = 17;

    window.initialize_form(&mut curve_sequence);

    assert_eq!(window.selected, FilterKind::Butterworth);
    assert_eq!(window.order_text, "3");
    assert_eq!(window.cutoff_text, "0.03");
    assert!(window.filter_changes_enabled);
    assert_eq!(window.curve_name(), "NewCurve17");
    assert_eq!(curve_sequence, 18);
    assert!(window.accepted_request.is_none());
}

#[test]
fn show_restores_saved_filter_and_parameter_values() {
    let mut window = Window {
        settings: FilterSettings {
            selected: FilterKind::UniformFilter,
            butterworth_order: 8,
            butterworth_cutoff: 0.125,
            uniform_size: 640,
        },
        ..Window::default()
    };

    window.show();

    assert_eq!(window.selected, FilterKind::UniformFilter);
    assert_eq!(window.order_text, "640");

    window.settings.selected = FilterKind::Butterworth;
    window.show();

    assert_eq!(window.selected, FilterKind::Butterworth);
    assert_eq!(window.order_text, "8");
    assert_eq!(window.cutoff_text, "0.125");
}

#[test]
fn runner_preparation_loads_fixed_bundled_script_and_keeps_handle() {
    let unique = format!(
        "tiara-process-curve-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    );
    let runtime_root = std::env::temp_dir().join(unique);
    let script_path = RUNNER_RELATIVE_PATH
        .iter()
        .fold(runtime_root.clone(), |path, component| path.join(component));
    let Some(parent) = script_path.parent() else {
        panic!("runner path must have a parent");
    };
    fs::create_dir_all(parent).expect("runner test directory must be created");
    fs::write(&script_path, "print('process curve')").expect("runner test source must be written");
    let mut runtime = Runtime::default();
    let mut window = Window::default();

    let runner = window
        .prepare_python_runner(&runtime_root, &mut runtime)
        .expect("fixed runner script must load");

    assert_eq!(runner, PreparedPythonRunnerHandle(61));
    assert_eq!(window.prepared_runner(), Some(runner));
    assert_eq!(runtime.sources, ["print('process curve')"]);
    fs::remove_dir_all(runtime_root).expect("runner test directory must be removed");
}

#[test]
fn stale_output_cleanup_deletes_only_the_five_recovered_files() {
    let unique = format!(
        "tiara-process-curve-output-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    );
    let working_directory = std::env::temp_dir().join(unique);
    fs::create_dir_all(&working_directory).expect("output test directory must be created");
    for name in STALE_RUNNER_OUTPUTS {
        fs::write(working_directory.join(name), "stale")
            .expect("stale runner output must be written");
    }
    fs::write(working_directory.join("tcurve.txt"), "source")
        .expect("source curve must be written");
    let mut window = Window::default();
    window.initialize_context(
        &working_directory,
        SourceCurveHandle(41),
        FilterSettingsHandle(51),
    );

    window.clear_stale_runner_outputs();

    for name in STALE_RUNNER_OUTPUTS {
        assert!(!working_directory.join(name).exists());
    }
    assert!(working_directory.join("tcurve.txt").exists());
    fs::remove_dir_all(working_directory).expect("output test directory must be removed");
}

#[test]
fn runner_error_gate_uses_absence_first_line_and_padding_normalization() {
    let unique = format!(
        "tiara-process-curve-error-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    );
    let working_directory = std::env::temp_dir().join(unique);
    fs::create_dir_all(&working_directory).expect("error test directory must be created");
    let window = Window {
        working_directory: working_directory.clone(),
        prepared_runner: Some(PreparedPythonRunnerHandle(61)),
        ..Window::default()
    };
    let mut execution = Execution::default();

    assert_eq!(
        window
            .execute_prepared_runner(&mut execution)
            .expect("missing error output must be success"),
        RunnerOutcome::Success
    );

    fs::write(
        working_directory.join("errors.txt"),
        "general failure\nignored second line",
    )
    .expect("general error output must be written");
    assert_eq!(
        window
            .execute_prepared_runner(&mut execution)
            .expect("general error output must be read"),
        RunnerOutcome::Failed("general failure".to_owned())
    );

    fs::write(
        working_directory.join("errors.txt"),
        "input vector length is less than padlen",
    )
    .expect("padding error output must be written");
    assert_eq!(
        window
            .execute_prepared_runner(&mut execution)
            .expect("padding error output must be read"),
        RunnerOutcome::Failed("The input curve contains too few points!".to_owned())
    );
    assert_eq!(execution.0, [PreparedPythonRunnerHandle(61); 3]);
    fs::remove_dir_all(working_directory).expect("error test directory must be removed");
}

#[test]
fn configured_filter_run_writes_arguments_publishes_and_cleans_up() {
    let unique = format!(
        "tiara-process-curve-run-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    );
    let test_root = std::env::temp_dir().join(unique);
    let working_directory = test_root.join("work");
    let runtime_root = test_root.join("runtime");
    let script_path = RUNNER_RELATIVE_PATH
        .iter()
        .fold(runtime_root.clone(), |path, component| path.join(component));
    fs::create_dir_all(&working_directory).expect("working directory must be created");
    fs::create_dir_all(
        script_path
            .parent()
            .expect("script path must have a parent"),
    )
    .expect("script directory must be created");
    fs::write(&script_path, "print('process curve')").expect("runner test source must be written");
    let mut window = Window {
        working_directory: working_directory.clone(),
        ..Window::default()
    };
    window.accept().expect("default filter must be accepted");
    let mut runtime = Runtime::default();
    let mut host = Host::default();

    let outcome = window
        .run_configured_filter(&runtime_root, &mut runtime, &mut host)
        .expect("configured run must succeed");

    assert_eq!(outcome, RunnerOutcome::Success);
    let arguments = fs::read_to_string(working_directory.join("curve_prop.json"))
        .expect("argument JSON must be written");
    assert_eq!(arguments, r#"{"N":3,"Wn":0.03,"filter":"butterworth"}"#);
    assert_eq!(runtime.executions, [PreparedPythonRunnerHandle(61)]);
    assert_eq!(runtime.releases, [PreparedPythonRunnerHandle(61)]);
    assert_eq!(
        host.0,
        [
            "show:Working... please wait",
            "pump",
            "publish",
            "hide",
            "pump"
        ]
    );
    assert!(window.prepared_runner.is_none());
    assert!(window.accepted_request.is_none());
    fs::remove_dir_all(test_root).expect("configured-run test directory must be removed");
}

#[test]
fn staged_page_resolution_creates_reuses_and_reports_type_mismatch() {
    let mut window = Window::default();

    let created = window.resolve_staged_page("", "Curve A", CurveResultType(0));
    let reused = window.resolve_staged_page("Curve A", "Other", CurveResultType(0));
    let mismatch = window.resolve_staged_page("Curve A", "Other", CurveResultType(1));

    assert_eq!(
        created,
        StagedPageResolution {
            page_index: 0,
            mismatch_message: None,
        }
    );
    assert_eq!(reused, created);
    assert_eq!(mismatch.page_index, 0);
    assert_eq!(
        mismatch.mismatch_message.as_deref(),
        Some("Curve type mismatch: old page type: 0, new page type: 1")
    );
    assert_eq!(
        window.staged_pages(),
        [StagedResultPage {
            name: "Curve A".to_owned(),
            result_type: CurveResultType(0),
            curves: Vec::new(),
        }]
    );
}

#[test]
fn staged_result_publication_dispatches_known_types_in_list_order() {
    let window = Window {
        staged_pages: vec![
            StagedResultPage {
                name: "First".to_owned(),
                result_type: CurveResultType(0),
                curves: Vec::new(),
            },
            StagedResultPage {
                name: "Ignored".to_owned(),
                result_type: CurveResultType(7),
                curves: Vec::new(),
            },
            StagedResultPage {
                name: "Second".to_owned(),
                result_type: CurveResultType(1),
                curves: Vec::new(),
            },
        ],
        ..Window::default()
    };
    let mut publisher = Publisher::default();

    window.publish_staged_results(&mut publisher);

    assert_eq!(publisher.0, ["zero:First", "one:Second"]);
}

#[test]
fn processed_curve_import_pairs_rows_and_publishes_after_success() {
    let unique = format!(
        "tiara-process-curve-import-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    );
    let working_directory = std::env::temp_dir().join(unique);
    fs::create_dir_all(&working_directory).expect("import test directory must be created");
    fs::write(working_directory.join("curve_x.txt"), "1.5\n2.5\n")
        .expect("X output must be written");
    fs::write(working_directory.join("curve_y.txt"), "10\n20\n30\n")
        .expect("Y output must be written");
    let mut window = Window {
        working_directory: working_directory.clone(),
        ..Window::default()
    };
    let mut publisher = Publisher::default();

    let resolution = window
        .import_processed_curve("Filtered", "Filters", CurveResultType(1), &mut publisher)
        .expect("paired output must import");

    assert_eq!(resolution.page_index, 0);
    assert_eq!(publisher.0, ["one:Filters"]);
    assert_eq!(
        window.staged_pages[0].curves,
        [ProcessedCurve {
            name: "Filtered".to_owned(),
            samples: vec![(1.5, 10.0), (2.5, 20.0)],
        }]
    );
    fs::remove_dir_all(working_directory).expect("import test directory must be removed");
}

#[test]
fn short_y_output_keeps_partial_curve_without_publication() {
    let unique = format!(
        "tiara-process-curve-short-y-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    );
    let working_directory = std::env::temp_dir().join(unique);
    fs::create_dir_all(&working_directory).expect("import test directory must be created");
    fs::write(working_directory.join("curve_x.txt"), "1\n2\n").expect("X output must be written");
    fs::write(working_directory.join("curve_y.txt"), "10\n").expect("Y output must be written");
    let mut window = Window {
        working_directory: working_directory.clone(),
        ..Window::default()
    };
    let mut publisher = Publisher::default();

    let error = window
        .import_processed_curve("Partial", "", CurveResultType(0), &mut publisher)
        .expect_err("short Y output must fail");

    assert_eq!(error.kind(), io::ErrorKind::UnexpectedEof);
    assert!(publisher.0.is_empty());
    assert_eq!(window.staged_pages[0].name, "Partial");
    assert_eq!(window.staged_pages[0].curves[0].samples, [(1.0, 10.0)]);
    fs::remove_dir_all(working_directory).expect("import test directory must be removed");
}
