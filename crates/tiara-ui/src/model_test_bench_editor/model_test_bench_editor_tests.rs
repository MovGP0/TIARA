use super::*;

fn temporary_test_directory(label: &str) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../.temp")
        .join(format!("tiara-ui-{label}-{}-{nonce}", std::process::id()));
    fs::create_dir_all(&directory)?;
    Ok(directory)
}

#[derive(Default)]
struct Loader {
    requested_path: Option<String>,
    result: Option<LoadedTestBench>,
}

impl TestBenchLoader for Loader {
    fn load(&mut self, path: &str) -> Option<LoadedTestBench> {
        self.requested_path = Some(path.to_owned());
        self.result.take()
    }
}

#[derive(Default)]
struct CurveStore {
    rename: Option<(PathBuf, usize, String)>,
    fail: bool,
}

impl AnalysisResultCurveStore for CurveStore {
    fn rename_curve(
        &mut self,
        path: &Path,
        curve_index: usize,
        new_name: &str,
    ) -> std::io::Result<()> {
        if self.fail {
            return Err(std::io::Error::other("rename failed"));
        }
        self.rename = Some((path.to_path_buf(), curve_index, new_name.to_owned()));
        Ok(())
    }
}

#[test]
fn create_initializes_one_worker_and_registers_the_form() {
    let mut window = Window::default();

    window.initialize_model_test_bench_editor(StoredSettings::default());

    assert!(window.is_registered());
    assert_eq!(window.model.expect("model").max_threads, 1);
}

#[test]
fn close_releases_model_registration_and_transient_items() {
    let mut window = Window::default();
    window.initialize_model_test_bench_editor(StoredSettings::default());
    window.tree_items.push("Result".to_owned());

    let disposition = window.release_model_test_bench_editor();

    assert_eq!(disposition, CloseDisposition::Release);
    assert!(!window.is_registered());
    assert!(window.model.is_none());
    assert!(window.tree_items.is_empty());
}

#[test]
fn accepted_close_is_blocked_until_a_nonempty_tree_has_been_saved() {
    let mut window = Window::default();
    window.tree_items.push("Test".to_owned());

    assert!(!window.can_close(ModalCloseReason::Accepted));
    assert!(window.can_close(ModalCloseReason::Other));

    window.mark_save_started();
    assert!(window.can_close(ModalCloseReason::Accepted));
}

#[test]
fn destroy_drops_only_the_settings_session() {
    let mut window = Window::default();
    window.initialize_model_test_bench_editor(StoredSettings::default());

    window.destroy_model_test_bench_editor();

    assert!(window.settings_session.is_none());
    assert!(window.model.is_some());
}

#[test]
fn hide_returns_the_current_testbench_path_for_persistence() {
    let mut window = Window {
        testbench_path: "D:/Tests/bench.tsc".to_owned(),
        ..Window::default()
    };

    let settings = window.persist_last_testbench_on_hide();

    assert_eq!(settings.testbench_path, "D:/Tests/bench.tsc");
}

#[test]
fn resize_uses_the_recovered_split_and_clamps_the_active_column() {
    let mut window = Window::default();

    window.resize_model_test_bench_editor(1_000.0, 4);

    assert!((window.layout.left_region_width - 467.0).abs() < f32::EPSILON);
    assert!((window.layout.right_region_width - 532.0).abs() < f32::EPSILON);
    assert_eq!(window.layout.active_column, 1);
}

#[test]
fn first_show_defaults_empty_setting_loads_once_and_refreshes_actions() {
    let mut window = Window::default();
    let mut loader = Loader {
        result: Some(LoadedTestBench {
            path: "Bench.tsc".to_owned(),
            root_folder: "circuits".to_owned(),
            result_folder: "results".to_owned(),
            data_file_name: "data.csv".to_owned(),
            tree_items: vec!["Case 1".to_owned()],
        }),
        ..Loader::default()
    };

    window.show_model_test_bench_editor(&StoredSettings::default(), 1_280.0, &mut loader);

    assert_eq!(
        loader.requested_path.as_deref(),
        Some(DEFAULT_TESTBENCH_NAME)
    );
    assert_eq!(window.testbench_name, "Bench.tsc");
    assert!((window.layout.window_width - 1_080.0).abs() < f32::EPSILON);
    assert_eq!(
        window.action_availability(),
        ActionAvailability {
            create_testbench: true,
            load_reference: true,
            load_result: true,
        }
    );

    loader.requested_path = None;
    window.show_model_test_bench_editor(
        &StoredSettings {
            testbench_path: "Other.tsc".to_owned(),
            ..StoredSettings::default()
        },
        1_000.0,
        &mut loader,
    );
    assert!(loader.requested_path.is_none());
}

#[test]
fn new_testbench_cancel_is_noop_and_acceptance_applies_recovered_defaults() {
    let mut window = Window {
        testbench_name: "Existing".to_owned(),
        root_folder: "old".to_owned(),
        ..Window::default()
    };

    assert!(!window.create_new_testbench(None));
    assert_eq!(window.testbench_name, "Existing");

    assert!(window.create_new_testbench(Some(NewTestBench {
        folder: PathBuf::from("D:/Circuits"),
        circuits: vec!["A.tsc".to_owned(), "nested/B.TSC".to_owned()],
    })));
    assert_eq!(window.testbench_name, DEFAULT_TESTBENCH_NAME);
    assert_eq!(window.root_folder, "D:/Circuits");
    assert_eq!(window.result_folder, "D:/Circuits");
    assert_eq!(window.tree_items.len(), 2);
    assert_eq!(
        window.model,
        Some(ModelState {
            samples: 1_024,
            max_threads: 1,
            timeout: 0,
            copy_reference_results: true,
        })
    );
}

#[test]
fn options_commit_updates_settings_and_current_model_only_after_acceptance() {
    let mut window = Window::default();
    window.initialize_model_test_bench_editor(StoredSettings::default());

    assert!(!window.apply_model_test_options(None));
    assert!(
        window.apply_model_test_options(Some(ModelTestOptionsRequest {
            timeout: 45,
            copy_reference_results: false,
        }))
    );

    let settings = window.settings_session.expect("settings");
    let model = window.model.expect("model");
    assert_eq!(settings.timeout, 45);
    assert!(!settings.copy_reference_results);
    assert_eq!(model.timeout, 45);
    assert!(!model.copy_reference_results);
}

#[test]
fn modify_replication_menu_creates_one_fresh_modal_request_without_editor_changes() {
    let mut window = Window {
        testbench_name: "Bench".to_owned(),
        testbench_path: "Bench.mtb".to_owned(),
        tree_items: vec!["Filter".to_owned()],
        ..Window::default()
    };

    let _ = window.update(Message::OpenReplicationModifier);

    assert!(window.take_replication_file_modifier().is_some());
    assert!(window.take_replication_file_modifier().is_none());
    assert_eq!(window.testbench_name, "Bench");
    assert_eq!(window.testbench_path, "Bench.mtb");
    assert_eq!(window.tree_items, ["Filter"]);
}

#[derive(Default)]
struct Runner {
    paths: Vec<String>,
    message_cycles: usize,
    delays: Vec<Duration>,
}

impl TestBenchRunner for Runner {
    fn run(&mut self, path: &str, batch_mode: bool) {
        assert!(batch_mode);
        self.paths.push(path.to_owned());
    }

    fn process_messages(&mut self) {
        self.message_cycles += 1;
    }

    fn wait_between_runs(&mut self, delay: Duration) {
        self.delays.push(delay);
    }
}

#[test]
fn multiple_run_preserves_order_and_stops_between_entries_on_cancel() {
    let mut window = Window::default();
    let mut runner = Runner::default();
    let paths = vec!["one.tsc".to_owned(), "two.tsc".to_owned()];
    let mut cancellation_checks = 0;

    let result = window.run_multiple_testbenches(Some(&paths), &mut runner, || {
        let cancelled = cancellation_checks >= 1;
        cancellation_checks += 1;
        cancelled
    });

    assert_eq!(
        result,
        BatchRunResult {
            selected: 2,
            completed: 1,
            cancelled: true,
        }
    );
    assert_eq!(runner.paths, ["one.tsc"]);
    assert_eq!(runner.message_cycles, 1);
    assert_eq!(runner.delays, [Duration::from_millis(200)]);
}

#[test]
fn canceled_multiple_file_selection_starts_no_runs() {
    let mut window = Window::default();
    let mut runner = Runner::default();

    let result = window.run_multiple_testbenches(None, &mut runner, || false);

    assert_eq!(result, BatchRunResult::default());
    assert!(runner.paths.is_empty());
}

#[derive(Default)]
struct Cloner {
    pairs: Vec<ClonePair>,
}

impl CloneTestBenchService for Cloner {
    fn clone_pair(&mut self, pair: &ClonePair) -> Result<(), String> {
        self.pairs.push(pair.clone());
        Ok(())
    }
}

#[test]
fn clone_cancel_is_noop_and_equal_lists_are_processed_in_order() {
    let mut window = Window::default();
    let mut cloner = Cloner::default();

    assert_eq!(window.clone_accepted_testbench(None, &mut cloner), Ok(0));
    let count = window
        .clone_accepted_testbench(
            Some(&CloneTestBenchRequest {
                source_folder: "source".to_owned(),
                circuit_folders: "folder one,\"folder,two\"".to_owned(),
                source_prefix: "OLD".to_owned(),
                target_prefixes: "NEW1,NEW2".to_owned(),
            }),
            &mut cloner,
        )
        .expect("clone pairs");

    assert_eq!(count, 2);
    assert_eq!(cloner.pairs[0].circuit_folder, "folder one");
    assert_eq!(cloner.pairs[1].circuit_folder, "folder,two");
    assert_eq!(cloner.pairs[1].target_prefix, "NEW2");
}

#[test]
fn clone_rejects_mismatched_lists_before_copying() {
    let mut window = Window::default();
    let mut cloner = Cloner::default();
    let request = CloneTestBenchRequest {
        source_folder: "source".to_owned(),
        circuit_folders: "one,two".to_owned(),
        source_prefix: "OLD".to_owned(),
        target_prefixes: "NEW".to_owned(),
    };

    let error = window
        .clone_accepted_testbench(Some(&request), &mut cloner)
        .expect_err("mismatch");

    assert!(error.contains("mismatch"));
    assert!(cloner.pairs.is_empty());
}

#[test]
fn load_cancel_preserves_state_and_accepted_invalid_file_leaves_defaults() {
    let mut window = Window {
        testbench_name: "Current".to_owned(),
        root_folder: "root".to_owned(),
        ..Window::default()
    };
    let mut loader = Loader::default();

    assert!(!window.load_selected_testbench(None, &mut loader));
    assert_eq!(window.testbench_name, "Current");
    assert!(window.load_selected_testbench(Some(Path::new("missing.mtb")), &mut loader));
    assert_eq!(window.testbench_name, DEFAULT_TESTBENCH_NAME);
    assert!(window.root_folder.is_empty());
    assert_eq!(loader.requested_path.as_deref(), Some("missing.mtb"));
}

#[derive(Default)]
struct Saver {
    writes: Vec<(PathBuf, TestBenchSnapshot)>,
}

impl TestBenchSaver for Saver {
    fn save(&mut self, path: &Path, snapshot: &TestBenchSnapshot) -> Result<(), String> {
        self.writes.push((path.to_path_buf(), snapshot.clone()));
        Ok(())
    }
}

struct StartValidator {
    accepted: bool,
    circuits: Vec<String>,
}

impl ReferenceCurveValidator for StartValidator {
    fn validate(
        &mut self,
        circuit_name: &str,
        _settings: &CircuitSettings,
    ) -> Result<bool, String> {
        self.circuits.push(circuit_name.to_owned());
        Ok(self.accepted)
    }
}

#[derive(Default)]
struct ReportWriter {
    folders: Vec<PathBuf>,
}

impl ReportDescriptionWriter for ReportWriter {
    fn write_description(&mut self, circuit_folder: &Path) -> Result<(), String> {
        self.folders.push(circuit_folder.to_path_buf());
        Ok(())
    }
}

#[derive(Default)]
struct StartRunner {
    runs: Vec<(String, bool)>,
}

impl TestBenchRunner for StartRunner {
    fn run(&mut self, path: &str, batch_mode: bool) {
        self.runs.push((path.to_owned(), batch_mode));
    }

    fn process_messages(&mut self) {}

    fn wait_between_runs(&mut self, _delay: Duration) {}
}

#[test]
fn save_uses_existing_path_and_unnamed_cancel_writes_nothing() {
    let mut window = Window::default();
    let mut saver = Saver::default();

    assert_eq!(
        window.save_testbench(None, &mut saver),
        Ok(SaveOutcome::Cancelled)
    );
    assert!(saver.writes.is_empty());

    window.testbench_name = "Bench".to_owned();
    window.testbench_path = "saved/Bench.mtb".to_owned();
    window.root_folder = "circuits".to_owned();
    assert_eq!(
        window.save_testbench(None, &mut saver),
        Ok(SaveOutcome::Saved(PathBuf::from("saved/Bench.mtb")))
    );
    assert_eq!(saver.writes[0].1.root_folder, "circuits");
    assert!(window.saved_once);
}

#[test]
fn save_as_cancel_preserves_path_and_acceptance_updates_name_before_write() {
    let mut window = Window {
        testbench_name: "Old".to_owned(),
        testbench_path: "old.mtb".to_owned(),
        ..Window::default()
    };
    let mut saver = Saver::default();

    assert_eq!(
        window.save_testbench_as(None, &mut saver),
        Ok(SaveOutcome::Cancelled)
    );
    assert_eq!(window.testbench_path, "old.mtb");

    let new_path = PathBuf::from("new/New Bench.mtb");
    assert_eq!(
        window.save_testbench_as(Some(new_path.clone()), &mut saver),
        Ok(SaveOutcome::Saved(new_path.clone()))
    );
    assert_eq!(window.testbench_name, "New Bench");
    assert_eq!(window.testbench_path, new_path.to_string_lossy());
    assert_eq!(saver.writes[0].0, new_path);
}

#[test]
fn start_test_stages_from_iced_and_empty_tree_performs_no_work() {
    let mut window = Window::default();
    let mut saver = Saver::default();
    let mut validator = StartValidator {
        accepted: true,
        circuits: Vec::new(),
    };
    let mut report_writer = ReportWriter::default();
    let mut runner = StartRunner::default();

    let _ = window.update(Message::StartTest);
    assert!(window.take_start_test_request());
    assert!(!window.take_start_test_request());
    assert_eq!(
        window.start_model_test(
            None,
            &mut saver,
            &mut validator,
            &mut report_writer,
            &mut runner,
        ),
        Ok(StartTestOutcome::NoCircuit)
    );
    assert!(saver.writes.is_empty());
    assert!(validator.circuits.is_empty());
    assert!(report_writer.folders.is_empty());
    assert!(runner.runs.is_empty());
    assert!(window.is_visible());
}

#[test]
fn start_test_saves_validates_writes_report_hides_and_runs()
-> Result<(), Box<dyn std::error::Error>> {
    let circuit_folder = temporary_test_directory("start-model-test")?;
    let active = CircuitSettings {
        test_mode: CircuitTestMode::Compare,
        references: vec![ReferenceSetting {
            selected: true,
            ..ReferenceSetting::default()
        }],
        ..CircuitSettings::default()
    };
    let mut window = Window {
        testbench_name: "Bench".to_owned(),
        testbench_path: "tests/Bench.mtb".to_owned(),
        root_folder: circuit_folder.to_string_lossy().into_owned(),
        tree_items: vec!["Filter".to_owned()],
        circuit_items: vec![true],
        circuit_settings: vec![CircuitSettings::default()],
        active_circuit_settings: Some(active.clone()),
        ..Window::default()
    };
    let mut saver = Saver::default();
    let mut validator = StartValidator {
        accepted: true,
        circuits: Vec::new(),
    };
    let mut report_writer = ReportWriter::default();
    let mut runner = StartRunner::default();

    assert_eq!(
        window.start_model_test(
            None,
            &mut saver,
            &mut validator,
            &mut report_writer,
            &mut runner,
        )?,
        StartTestOutcome::Started(PathBuf::from("tests/Bench.mtb"))
    );
    assert_eq!(window.circuit_settings[0], active);
    assert_eq!(saver.writes.len(), 1);
    assert_eq!(validator.circuits, ["Filter"]);
    assert_eq!(
        report_writer.folders.as_slice(),
        std::slice::from_ref(&circuit_folder)
    );
    assert_eq!(runner.runs, [("tests/Bench.mtb".to_owned(), false)]);
    assert!(!window.is_visible());

    fs::remove_dir(circuit_folder)?;
    Ok(())
}

#[test]
fn validation_rejection_stops_report_and_worker_after_save() {
    let mut window = Window {
        testbench_name: "Bench".to_owned(),
        testbench_path: "Bench.mtb".to_owned(),
        tree_items: vec!["Filter".to_owned()],
        circuit_items: vec![true],
        circuit_settings: vec![CircuitSettings {
            test_mode: CircuitTestMode::Compare,
            ..CircuitSettings::default()
        }],
        active_circuit_settings: Some(CircuitSettings {
            test_mode: CircuitTestMode::Compare,
            ..CircuitSettings::default()
        }),
        ..Window::default()
    };
    let mut saver = Saver::default();
    let mut validator = StartValidator {
        accepted: false,
        circuits: Vec::new(),
    };
    let mut report_writer = ReportWriter::default();
    let mut runner = StartRunner::default();

    assert_eq!(
        window.start_model_test(
            None,
            &mut saver,
            &mut validator,
            &mut report_writer,
            &mut runner,
        ),
        Ok(StartTestOutcome::ValidationRejected)
    );
    assert_eq!(saver.writes.len(), 1);
    assert_eq!(validator.circuits, ["Filter"]);
    assert!(report_writer.folders.is_empty());
    assert!(runner.runs.is_empty());
    assert!(window.is_visible());
}

#[test]
fn canceled_first_save_does_not_stop_the_recovered_start_path() {
    let mut window = Window {
        tree_items: vec!["Filter".to_owned()],
        circuit_items: vec![true],
        circuit_settings: vec![CircuitSettings::default()],
        active_circuit_settings: Some(CircuitSettings::default()),
        ..Window::default()
    };
    let mut saver = Saver::default();
    let mut validator = StartValidator {
        accepted: true,
        circuits: Vec::new(),
    };
    let mut report_writer = ReportWriter::default();
    let mut runner = StartRunner::default();

    assert_eq!(
        window.start_model_test(
            None,
            &mut saver,
            &mut validator,
            &mut report_writer,
            &mut runner,
        ),
        Ok(StartTestOutcome::Started(PathBuf::new()))
    );
    assert!(saver.writes.is_empty());
    assert_eq!(runner.runs, [(String::new(), false)]);
    assert!(!window.is_visible());
}

#[test]
fn circuit_folder_selection_syncs_after_accept_or_cancel_without_reloading_tree() {
    let mut window = Window {
        root_folder: "old".to_owned(),
        tree_items: vec!["existing.tsc".to_owned()],
        circuit_items: vec![true],
        ..Window::default()
    };

    window.apply_circuit_folder_selection(None);
    assert_eq!(window.root_folder, "old");
    assert_eq!(window.synchronized_root_folder, "old");
    assert_eq!(window.tree_items, ["existing.tsc"]);

    window.apply_circuit_folder_selection(Some(Path::new("new")));
    assert_eq!(window.root_folder, "new");
    assert_eq!(window.synchronized_root_folder, "new");
    assert_eq!(window.tree_items, ["existing.tsc"]);
}

#[test]
fn result_folder_selection_updates_only_after_acceptance() {
    let mut window = Window {
        result_folder: "old".to_owned(),
        ..Window::default()
    };

    window.apply_result_folder_selection(None);
    assert_eq!(window.result_folder, "old");

    window.apply_result_folder_selection(Some(Path::new("new")));
    assert_eq!(window.result_folder, "new");
}

#[test]
fn select_deselect_and_invert_apply_only_to_circuit_items() {
    let mut window = Window {
        tree_items: vec![
            "root".to_owned(),
            "one.tsc".to_owned(),
            "two.tsc".to_owned(),
            "folder".to_owned(),
        ],
        circuit_items: vec![false, true, true, false],
        ..Window::default()
    };

    window.select_all_circuits();
    assert_eq!(window.selected_tree_items, BTreeSet::from([1, 2]));

    window.deselect_all_circuits();
    assert!(window.selected_tree_items.is_empty());

    window.selected_tree_items.insert(1);
    window.invert_circuit_selection();
    assert_eq!(window.selected_tree_items, BTreeSet::from([2]));
}

#[test]
fn tree_prechange_commits_outgoing_state_and_rejects_invalid_target_range() {
    let first = CircuitSettings {
        options: BTreeSet::from([CircuitOption::AddSpiceResult]),
        ..CircuitSettings::default()
    };
    let mut second = CircuitSettings {
        comparison_from: 2.0,
        comparison_to: 1.0,
        run_scope: RunScope::CurrentCircuit,
        ..CircuitSettings::default()
    };
    let mut window = Window {
        tree_items: vec!["first".to_owned(), "second".to_owned()],
        circuit_items: vec![true, true],
        bold_tree_items: vec![false, false],
        circuit_settings: vec![CircuitSettings::default(), second.clone()],
        active_circuit_settings: Some(first.clone()),
        ..Window::default()
    };

    assert!(!window.prepare_tree_selection_change(1));
    assert_eq!(window.circuit_settings[0], first);
    assert_eq!(window.circuit_settings[1].run_scope, RunScope::AllCircuits);
    assert_eq!(
        window.last_error.as_deref(),
        Some("Invalid comparison range!")
    );

    second.comparison_from = -1.0;
    window.circuit_settings[1] = second.clone();
    assert!(window.try_select_tree_item(1));
    second.run_scope = RunScope::AllCircuits;
    assert_eq!(window.selected_tree_item, 1);
    assert_eq!(window.active_circuit_settings, Some(second));
}

#[test]
fn tree_change_loads_all_recovered_circuit_controls_and_units() {
    let settings = CircuitSettings {
        simulation_type: SimulationType::AlternatingCurrent,
        options: BTreeSet::from([
            CircuitOption::UseCustomComparisonRange,
            CircuitOption::AddSpiceResult,
            CircuitOption::IncludeLtspiceResult,
            CircuitOption::IncludePspiceResult,
            CircuitOption::IncludeSimetrixResult,
            CircuitOption::UseDatasheetMinMax,
        ]),
        comparison_from: 10.0,
        comparison_to: 20.0,
        samples: 4_096,
        run_scope: RunScope::CurrentCircuit,
        test_mode: CircuitTestMode::Compare,
        references: vec![ReferenceSetting {
            selected: true,
            ..ReferenceSetting::default()
        }],
    };
    let mut window = Window {
        tree_items: vec!["filter".to_owned()],
        circuit_items: vec![true],
        bold_tree_items: vec![false],
        circuit_settings: vec![settings.clone()],
        ..Window::default()
    };

    assert!(window.load_tree_selection(0));
    assert_eq!(window.active_circuit_settings, Some(settings));
    assert_eq!(window.comparison_unit, "Hz");
    assert_eq!(
        window.reference_control_state,
        ReferenceControlState::Enabled
    );
}

#[test]
fn custom_tree_draw_uses_bold_only_for_flagged_rows() {
    let window = Window {
        tree_items: vec!["Group".to_owned(), "Circuit".to_owned()],
        circuit_items: vec![false, true],
        bold_tree_items: vec![true, false],
        ..Window::default()
    };

    assert_eq!(window.tree_item_font(0).weight, Weight::Bold);
    assert_eq!(window.tree_item_font(1).weight, Weight::Normal);
}

#[test]
fn second_tree_press_stages_selected_tsc_path_for_schematic_editor() {
    let start = Instant::now();
    let mut window = Window {
        root_folder: PathBuf::from("circuits").to_string_lossy().into_owned(),
        tree_items: vec![
            PathBuf::from("nested")
                .join("amplifier")
                .to_string_lossy()
                .into_owned(),
        ],
        circuit_items: vec![true],
        bold_tree_items: vec![false],
        circuit_settings: vec![CircuitSettings::default()],
        active_circuit_settings: Some(CircuitSettings::default()),
        ..Window::default()
    };

    window.handle_tree_item_press(0, start);
    assert!(window.take_pending_circuit_open().is_none());
    window.handle_tree_item_press(0, start + Duration::from_millis(100));

    assert_eq!(
        window.take_pending_circuit_open(),
        Some(
            PathBuf::from("circuits")
                .join("nested")
                .join("amplifier.TSC")
        )
    );
}

#[test]
fn delete_key_removes_selected_circuits_in_reverse_index_order() {
    let settings = (0..4)
        .map(|index| CircuitSettings {
            samples: 100 + index,
            ..CircuitSettings::default()
        })
        .collect();
    let mut window = Window {
        tree_items: vec![
            "root".to_owned(),
            "first".to_owned(),
            "group".to_owned(),
            "second".to_owned(),
        ],
        circuit_items: vec![false, true, false, true],
        bold_tree_items: vec![true, false, true, false],
        circuit_settings: settings,
        selected_tree_items: BTreeSet::from([0, 1, 2, 3]),
        selected_tree_item: 3,
        active_circuit_settings: Some(CircuitSettings::default()),
        ..Window::default()
    };

    assert_eq!(window.delete_selected_circuits(), 2);
    assert_eq!(window.tree_items, ["root", "group"]);
    assert_eq!(window.circuit_items, [false, false]);
    assert_eq!(window.bold_tree_items, [true, true]);
    assert_eq!(window.circuit_settings[0].samples, 100);
    assert_eq!(window.circuit_settings[1].samples, 102);
    assert!(window.selected_tree_items.is_empty());
    assert_eq!(window.selected_tree_item, 1);
    assert!(window.active_circuit_settings.is_none());
}

#[test]
fn reload_reconciles_direct_circuit_names_without_losing_retained_settings() {
    let retained_settings = CircuitSettings {
        samples: 4_096,
        ..CircuitSettings::default()
    };
    let mut window = Window {
        tree_items: vec![
            "Test bench".to_owned(),
            "Retained.TSC".to_owned(),
            "Stale".to_owned(),
        ],
        circuit_items: vec![false, true, true],
        bold_tree_items: vec![true, false, false],
        circuit_settings: vec![
            CircuitSettings::default(),
            retained_settings.clone(),
            CircuitSettings::default(),
        ],
        selected_tree_items: BTreeSet::from([1, 2]),
        ..Window::default()
    };

    let result =
        window.apply_discovered_circuit_files(vec!["new".to_owned(), "retained".to_owned()]);

    assert_eq!(
        result,
        CircuitReload {
            added: 1,
            removed: 1
        }
    );
    assert_eq!(window.tree_items, ["Test bench", "new", "retained"]);
    assert_eq!(window.circuit_items, [false, true, true]);
    assert_eq!(window.circuit_settings[2], retained_settings);
    assert!(window.selected_tree_items.is_empty());
    assert_eq!(window.selected_tree_item, 0);
}

#[test]
fn sample_and_simulation_changes_update_only_a_selected_circuit() {
    let mut window = Window {
        tree_items: vec!["root".to_owned(), "amplifier".to_owned()],
        circuit_items: vec![false, true],
        bold_tree_items: vec![true, false],
        circuit_settings: vec![CircuitSettings::default(); 2],
        selected_tree_item: 1,
        active_circuit_settings: Some(CircuitSettings::default()),
        ..Window::default()
    };

    assert!(window.set_sample_count(8_192));
    assert!(!window.set_simulation_type(SimulationType::AlternatingCurrent));
    window.selected_tree_items.insert(1);
    assert!(window.set_simulation_type(SimulationType::AlternatingCurrent));

    assert_eq!(window.circuit_settings[1].samples, 8_192);
    assert_eq!(
        window.circuit_settings[1].simulation_type,
        SimulationType::AlternatingCurrent
    );
    assert_eq!(window.comparison_unit, "Hz");
    assert_eq!(
        window.active_circuit_settings,
        Some(window.circuit_settings[1].clone())
    );
}

#[test]
fn circuit_option_handlers_store_and_clear_each_recovered_record_flag() {
    let mut window = Window {
        tree_items: vec!["filter".to_owned()],
        circuit_items: vec![true],
        bold_tree_items: vec![false],
        circuit_settings: vec![CircuitSettings::default()],
        active_circuit_settings: Some(CircuitSettings::default()),
        ..Window::default()
    };

    assert!(window.set_add_spice_result(true));
    assert!(window.set_custom_comparison_range(true));
    assert!(window.set_include_ltspice_result(true));
    assert!(window.set_include_pspice_result(true));
    assert!(window.set_include_simetrix_result(true));
    assert!(window.set_datasheet_min_max(true));
    assert_eq!(window.circuit_settings[0].options.len(), 6);
    assert_eq!(
        window
            .active_circuit_settings
            .as_ref()
            .unwrap()
            .options
            .len(),
        6
    );

    assert!(window.set_include_pspice_result(false));
    assert!(
        !window.circuit_settings[0]
            .options
            .contains(&CircuitOption::IncludePspiceResult)
    );
}

#[test]
fn show_report_handler_keeps_filter_good_in_the_same_state() {
    let mut window = Window::default();

    window.set_show_report(true);
    assert_eq!(
        window.report_options,
        ReportOptions {
            show_report: true,
            filter_good: true,
        }
    );

    window.set_show_report(false);
    assert_eq!(window.report_options, ReportOptions::default());
}

#[test]
fn idle_handler_synchronizes_the_represented_control_groups() {
    let mut window = Window {
        report_options: ReportOptions {
            show_report: true,
            filter_good: true,
        },
        active_circuit_settings: Some(CircuitSettings {
            test_mode: CircuitTestMode::Compare,
            options: BTreeSet::from([
                CircuitOption::UseCustomComparisonRange,
                CircuitOption::AddSpiceResult,
            ]),
            ..CircuitSettings::default()
        }),
        ..Window::default()
    };

    window.refresh_idle_control_availability(803.0);

    assert_eq!(
        window.idle_control_groups,
        BTreeSet::from([
            IdleControlGroup::FilterGood,
            IdleControlGroup::Comparison,
            IdleControlGroup::ComparisonOrSave,
            IdleControlGroup::ComparisonOrRunWithout,
            IdleControlGroup::CustomComparisonRange,
            IdleControlGroup::SpiceFormats,
            IdleControlGroup::CompactLayoutAction,
        ])
    );

    window.report_options.show_report = false;
    window.active_circuit_settings = Some(CircuitSettings::default());
    window.refresh_idle_control_availability(804.0);

    assert!(window.idle_control_groups.is_empty());
}

#[test]
fn global_comparison_edits_parse_only_for_a_current_circuit() {
    let mut window = Window {
        tree_items: vec!["filter".to_owned()],
        circuit_items: vec![true],
        circuit_settings: vec![CircuitSettings::default()],
        active_circuit_settings: Some(CircuitSettings::default()),
        ..Window::default()
    };

    assert_eq!(window.set_comparison_from_text(" 2.5 "), Ok(true));
    assert_eq!(window.set_comparison_to_text("8"), Ok(true));
    assert!((window.circuit_settings[0].comparison_from - 2.5).abs() < f64::EPSILON);
    assert!((window.circuit_settings[0].comparison_to - 8.0).abs() < f64::EPSILON);
    assert_eq!(
        window
            .active_circuit_settings
            .as_ref()
            .map(|settings| settings.comparison_from),
        Some(2.5)
    );

    assert!(window.set_comparison_from_text("invalid").is_err());
    assert!((window.circuit_settings[0].comparison_from - 2.5).abs() < f64::EPSILON);
    assert_eq!(window.global_comparison_controls.from, "invalid");

    window.circuit_items[0] = false;
    assert_eq!(window.set_comparison_to_text("not parsed"), Ok(false));
    assert!((window.circuit_settings[0].comparison_to - 8.0).abs() < f64::EPSILON);
    assert_eq!(window.global_comparison_controls.to, "not parsed");
}

#[test]
fn selected_csv_is_loaded_and_associated_only_after_acceptance()
-> Result<(), Box<dyn std::error::Error>> {
    let directory = temporary_test_directory("reference-data")?;
    let path = directory.join("reference.csv");
    fs::write(&path, "Circuit,Curve\r\nFilter,Out\r\n")?;
    let loaded = read_reference_csv(&path)?;
    assert_eq!(
        loaded.records,
        [
            vec!["Circuit".to_owned(), "Curve".to_owned()],
            vec!["Filter".to_owned(), "Out".to_owned()],
        ]
    );

    let mut window = Window {
        tree_items: vec!["Filter".to_owned()],
        circuit_items: vec![true],
        circuit_settings: vec![CircuitSettings::default()],
        active_circuit_settings: Some(CircuitSettings::default()),
        ..Window::default()
    };
    assert!(!window.associate_selected_reference_data(None));
    assert!(window.data_file_name.is_empty());

    assert!(window.associate_selected_reference_data(Some(loaded.clone())));
    assert_eq!(window.data_file_name, path.to_string_lossy());
    assert_eq!(window.reference_data, Some(loaded));
    assert_eq!(window.circuit_settings[0].references.len(), 1);
    assert_eq!(
        window
            .active_circuit_settings
            .as_ref()
            .map(|settings| settings.references.len()),
        Some(1)
    );

    fs::remove_file(path)?;
    fs::remove_dir(directory)?;
    Ok(())
}

#[test]
fn reference_loader_stages_curve_or_existing_figure() -> Result<(), Box<dyn std::error::Error>> {
    let directory = temporary_test_directory("reference-display")?;
    let result_folder = directory.join("results");
    fs::create_dir_all(&result_folder)?;
    let mut window = Window {
        root_folder: directory.to_string_lossy().into_owned(),
        result_folder: result_folder.to_string_lossy().into_owned(),
        tree_items: vec!["Filter.TSC".to_owned()],
        circuit_items: vec![true],
        circuit_settings: vec![CircuitSettings {
            simulation_type: SimulationType::Transient,
            options: BTreeSet::from([CircuitOption::CornerTest]),
            ..CircuitSettings::default()
        }],
        reference_display_kind: Some(ReferenceDisplayKind::Curve),
        ..Window::default()
    };

    assert_eq!(
        window.load_selected_reference()?,
        Some(DisplayRequest::AnalysisResult {
            path: result_folder.join("Filter.corner.refresult.tr"),
            kind: AnalysisResultKind::Reference,
        })
    );

    window.reference_display_kind = Some(ReferenceDisplayKind::Figure);
    assert_eq!(
        window.load_selected_reference(),
        Err("Figure does not exist.".to_owned())
    );
    let figure = directory.join("Filter Figure.jpg");
    fs::write(&figure, [])?;
    assert_eq!(
        window.load_selected_reference()?,
        Some(DisplayRequest::Image {
            path: figure.clone(),
            title: "Reference figure - Filter".to_owned(),
        })
    );

    fs::remove_file(figure)?;
    fs::remove_dir(result_folder)?;
    fs::remove_dir(directory)?;
    Ok(())
}

#[test]
fn result_loader_stages_test_result_and_each_existing_spice_image()
-> Result<(), Box<dyn std::error::Error>> {
    let directory = temporary_test_directory("result-display")?;
    let result_folder = directory.join("results");
    fs::create_dir_all(&result_folder)?;
    let mut window = Window {
        root_folder: directory.to_string_lossy().into_owned(),
        result_folder: result_folder.to_string_lossy().into_owned(),
        tree_items: vec!["Filter".to_owned()],
        circuit_items: vec![true],
        circuit_settings: vec![CircuitSettings {
            simulation_type: SimulationType::AlternatingCurrent,
            ..CircuitSettings::default()
        }],
        result_display_kind: Some(ResultDisplayKind::TestResult),
        ..Window::default()
    };

    assert_eq!(
        window.load_selected_result()?,
        Some(DisplayRequest::AnalysisResult {
            path: result_folder.join("Filter.testresult.ac"),
            kind: AnalysisResultKind::Test,
        })
    );

    for (kind, suffix) in [
        (ResultDisplayKind::Ltspice, "-LTSpice.png"),
        (ResultDisplayKind::Pspice, "-PSpice.png"),
        (ResultDisplayKind::Simetrix, " (SIMetrix format)-graph.png"),
    ] {
        window.result_display_kind = Some(kind);
        assert_eq!(
            window.load_selected_result(),
            Err("Spice result does not exist.".to_owned())
        );
        let image = directory.join(format!("Filter{suffix}"));
        fs::write(&image, [])?;
        assert_eq!(
            window.load_selected_result()?,
            Some(DisplayRequest::Image {
                path: image.clone(),
                title: "Spice result - Filter".to_owned(),
            })
        );
        fs::remove_file(image)?;
    }

    window.result_display_kind = None;
    assert_eq!(window.load_selected_result()?, None);
    fs::remove_dir(result_folder)?;
    fs::remove_dir(directory)?;
    Ok(())
}

#[test]
fn curve_rename_validates_selection_and_persists_one_checked_curve() {
    let selected_curve = ReferenceSetting {
        name: "Old".to_owned(),
        selected: true,
        ..ReferenceSetting::default()
    };
    let mut window = Window {
        result_folder: "results".to_owned(),
        tree_items: vec!["Filter".to_owned()],
        circuit_items: vec![true],
        circuit_settings: vec![CircuitSettings {
            simulation_type: SimulationType::AlternatingCurrent,
            references: vec![selected_curve.clone()],
            ..CircuitSettings::default()
        }],
        active_circuit_settings: Some(CircuitSettings {
            simulation_type: SimulationType::AlternatingCurrent,
            references: vec![selected_curve],
            ..CircuitSettings::default()
        }),
        ..Window::default()
    };
    let mut store = CurveStore::default();

    assert_eq!(
        window.rename_selected_reference_curve(None, &mut store),
        Ok(CurveRenameOutcome::Cancelled)
    );
    assert!(store.rename.is_none());
    assert_eq!(
        window.rename_selected_reference_curve(Some("Output"), &mut store),
        Ok(CurveRenameOutcome::Renamed)
    );
    assert_eq!(
        store.rename,
        Some((
            PathBuf::from("results").join("Filter.refresult.ac"),
            0,
            "Output".to_owned(),
        ))
    );
    assert_eq!(window.circuit_settings[0].references[0].name, "Output");
    assert_eq!(
        window
            .active_circuit_settings
            .as_ref()
            .map(|settings| settings.references[0].name.as_str()),
        Some("Output")
    );

    window.circuit_settings[0].references = vec![ReferenceSetting {
        kind: ReferenceEntryKind::Data,
        selected: true,
        ..ReferenceSetting::default()
    }];
    assert_eq!(
        window.rename_selected_reference_curve(Some("Data"), &mut store),
        Err("There is no reference curve to this circuit.".to_owned())
    );

    window.circuit_settings[0].references = vec![
        ReferenceSetting {
            selected: true,
            ..ReferenceSetting::default()
        },
        ReferenceSetting {
            selected: true,
            ..ReferenceSetting::default()
        },
    ];
    assert_eq!(
        window.rename_selected_reference_curve(Some("Many"), &mut store),
        Err("Check only one reference CURVE!".to_owned())
    );
}

#[test]
fn failed_curve_store_write_preserves_the_current_curve_name() {
    let mut window = Window {
        result_folder: "results".to_owned(),
        tree_items: vec!["Filter".to_owned()],
        circuit_items: vec![true],
        circuit_settings: vec![CircuitSettings {
            references: vec![ReferenceSetting {
                name: "Old".to_owned(),
                selected: true,
                ..ReferenceSetting::default()
            }],
            ..CircuitSettings::default()
        }],
        ..Window::default()
    };
    let mut store = CurveStore {
        fail: true,
        ..CurveStore::default()
    };

    assert_eq!(
        window.rename_selected_reference_curve(Some("New"), &mut store),
        Err("rename failed".to_owned())
    );
    assert_eq!(window.circuit_settings[0].references[0].name, "Old");
}

#[test]
fn test_mode_handlers_store_each_typed_mode_without_starting_a_run() {
    let mut window = Window {
        tree_items: vec!["filter".to_owned()],
        circuit_items: vec![true],
        bold_tree_items: vec![false],
        circuit_settings: vec![CircuitSettings::default()],
        active_circuit_settings: Some(CircuitSettings::default()),
        ..Window::default()
    };

    assert!(window.select_save_reference_mode());
    assert_eq!(
        window.circuit_settings[0].test_mode,
        CircuitTestMode::SaveReference
    );
    assert!(window.select_run_without_comparison_mode());
    assert_eq!(
        window.circuit_settings[0].test_mode,
        CircuitTestMode::RunWithoutComparison
    );
    assert!(window.select_do_not_run_mode());
    assert_eq!(
        window.circuit_settings[0].test_mode,
        CircuitTestMode::DoNotRun
    );
    assert!(window.select_comparison_mode());
    assert_eq!(
        window.circuit_settings[0].test_mode,
        CircuitTestMode::Compare
    );
    assert_eq!(window.circuit_settings[0].references.len(), 1);
    assert_eq!(
        window.reference_control_state,
        ReferenceControlState::Disabled
    );
}

#[test]
fn apply_test_mode_to_all_changes_only_circuit_modes() {
    let untouched_reference = ReferenceSetting {
        tolerance: 12.5,
        ..ReferenceSetting::default()
    };
    let mut window = Window {
        tree_items: vec!["root".to_owned(), "one".to_owned(), "two".to_owned()],
        circuit_items: vec![false, true, true],
        bold_tree_items: vec![true, false, false],
        circuit_settings: vec![
            CircuitSettings::default(),
            CircuitSettings {
                test_mode: CircuitTestMode::Compare,
                references: vec![untouched_reference.clone()],
                ..CircuitSettings::default()
            },
            CircuitSettings {
                test_mode: CircuitTestMode::SaveReference,
                references: vec![untouched_reference.clone()],
                ..CircuitSettings::default()
            },
        ],
        selected_tree_item: 1,
        active_circuit_settings: Some(CircuitSettings {
            test_mode: CircuitTestMode::RunWithoutComparison,
            references: vec![untouched_reference.clone()],
            ..CircuitSettings::default()
        }),
        ..Window::default()
    };

    assert_eq!(window.apply_test_mode_to_all_circuits(), 2);
    assert_eq!(
        window.circuit_settings[1].test_mode,
        CircuitTestMode::RunWithoutComparison
    );
    assert_eq!(
        window.circuit_settings[2].test_mode,
        CircuitTestMode::RunWithoutComparison
    );
    assert_eq!(
        window.circuit_settings[1].references,
        std::slice::from_ref(&untouched_reference)
    );
    assert_eq!(
        window.circuit_settings[2].references,
        std::slice::from_ref(&untouched_reference)
    );
}

#[test]
fn run_scope_handlers_clear_and_set_only_current_circuit_markers() {
    let mut window = Window {
        tree_items: vec!["one".to_owned(), "group".to_owned(), "two".to_owned()],
        circuit_items: vec![true, false, true],
        bold_tree_items: vec![false, true, false],
        circuit_settings: vec![
            CircuitSettings {
                run_scope: RunScope::CurrentCircuit,
                ..CircuitSettings::default()
            },
            CircuitSettings::default(),
            CircuitSettings {
                run_scope: RunScope::CurrentCircuit,
                ..CircuitSettings::default()
            },
        ],
        selected_tree_item: 0,
        active_circuit_settings: Some(CircuitSettings {
            run_scope: RunScope::CurrentCircuit,
            ..CircuitSettings::default()
        }),
        ..Window::default()
    };

    assert!(window.select_run_all_circuits());
    assert_eq!(window.circuit_settings[0].run_scope, RunScope::AllCircuits);
    assert_eq!(
        window.circuit_settings[2].run_scope,
        RunScope::CurrentCircuit
    );

    assert!(window.select_run_current_circuit());
    assert_eq!(
        window.circuit_settings[0].run_scope,
        RunScope::CurrentCircuit
    );
    assert_eq!(window.circuit_settings[2].run_scope, RunScope::AllCircuits);
}

#[test]
fn remove_reference_data_clears_association_and_rows_without_touching_disk() {
    let mut window = Window {
        data_file_name: "reference.csv".to_owned(),
        tree_items: vec!["one".to_owned(), "two".to_owned()],
        circuit_items: vec![true, true],
        bold_tree_items: vec![false, false],
        circuit_settings: vec![
            CircuitSettings {
                references: vec![ReferenceSetting::default()],
                ..CircuitSettings::default()
            },
            CircuitSettings {
                references: vec![ReferenceSetting::default()],
                ..CircuitSettings::default()
            },
        ],
        active_circuit_settings: Some(CircuitSettings {
            references: vec![ReferenceSetting::default()],
            ..CircuitSettings::default()
        }),
        ..Window::default()
    };

    assert_eq!(window.remove_reference_data_file(), 2);
    assert!(window.data_file_name.is_empty());
    assert!(
        window
            .circuit_settings
            .iter()
            .all(|settings| settings.references.is_empty())
    );
    assert!(
        window
            .active_circuit_settings
            .as_ref()
            .unwrap()
            .references
            .is_empty()
    );
}

#[test]
fn check_and_uncheck_all_apply_only_the_chosen_reference_block() {
    let mut window = Window {
        tree_items: vec!["filter".to_owned()],
        circuit_items: vec![true],
        bold_tree_items: vec![false],
        circuit_settings: vec![CircuitSettings {
            references: vec![ReferenceSetting::default(), ReferenceSetting::default()],
            ..CircuitSettings::default()
        }],
        active_circuit_settings: Some(CircuitSettings::default()),
        ..Window::default()
    };

    assert_eq!(
        window.select_all_references(ReferenceBlock::ReferenceName),
        2
    );
    assert!(
        window.circuit_settings[0]
            .references
            .iter()
            .all(|reference| reference.selected && !reference.compare_time)
    );

    assert_eq!(window.select_all_references(ReferenceBlock::LocalRange), 2);
    assert!(
        window.circuit_settings[0]
            .references
            .iter()
            .all(|reference| reference.compare_time)
    );

    assert_eq!(
        window.deselect_all_references(ReferenceBlock::ReferenceName),
        2
    );
    assert!(
        window.circuit_settings[0]
            .references
            .iter()
            .all(|reference| !reference.selected && reference.compare_time)
    );
}

#[test]
fn bulk_time_and_tolerance_edits_parse_once_and_update_every_local_row() {
    let mut window = Window {
        tree_items: vec!["filter".to_owned()],
        circuit_items: vec![true],
        bold_tree_items: vec![false],
        circuit_settings: vec![CircuitSettings {
            references: vec![ReferenceSetting::default(), ReferenceSetting::default()],
            ..CircuitSettings::default()
        }],
        active_circuit_settings: Some(CircuitSettings::default()),
        ..Window::default()
    };

    assert_eq!(
        window.apply_time_to_all_references(TimeField::Start, "2.5"),
        Ok(2)
    );
    assert_eq!(
        window.apply_time_to_all_references(TimeField::End, "8"),
        Ok(2)
    );
    assert_eq!(window.apply_tolerance_to_all_references("12.5"), Ok(2));
    assert!(
        window.circuit_settings[0]
            .references
            .iter()
            .all(|reference| {
                (reference.time_from - 2.5).abs() < f64::EPSILON
                    && (reference.time_to - 8.0).abs() < f64::EPSILON
                    && (reference.tolerance - 12.5).abs() < f64::EPSILON
            })
    );
    assert!(
        window
            .apply_time_to_all_references(TimeField::Start, "invalid")
            .is_err()
    );
}

#[test]
fn default_local_settings_restore_every_recovered_row_default() {
    let changed = ReferenceSetting {
        selected: true,
        include_name: true,
        compare_time: true,
        time_from: 4.0,
        time_to: 9.0,
        tolerance: 17.0,
        ..ReferenceSetting::default()
    };
    let mut window = Window {
        tree_items: vec!["filter".to_owned()],
        circuit_items: vec![true],
        bold_tree_items: vec![false],
        circuit_settings: vec![CircuitSettings {
            references: vec![changed.clone(), changed],
            ..CircuitSettings::default()
        }],
        active_circuit_settings: Some(CircuitSettings::default()),
        ..Window::default()
    };

    assert_eq!(window.reset_current_local_settings(), 2);
    assert_eq!(
        window.circuit_settings[0].references,
        [ReferenceSetting::default(), ReferenceSetting::default()]
    );
}

#[test]
fn setup_corner_test_constructs_and_discards_the_current_circuit_path() {
    let window = Window {
        root_folder: "circuits".to_owned(),
        tree_items: vec!["nested/filter".to_owned()],
        circuit_items: vec![true],
        bold_tree_items: vec![false],
        circuit_settings: vec![CircuitSettings::default()],
        ..Window::default()
    };

    assert_eq!(
        window.construct_corner_test_path(),
        Some(PathBuf::from("circuits").join("nested/filter.TSC"))
    );
    assert!(window.pending_circuit_to_open.is_none());
}

#[test]
fn main_scroll_maps_the_full_content_range_to_a_negative_panel_offset() {
    let mut window = Window::default();

    assert!(
        (window.apply_main_scroll_position(5, 1_100.0, 800.0, 15) + 100.0).abs() < f64::EPSILON
    );
    assert!((window.apply_main_scroll_position(5, 1_100.0, 800.0, 0)).abs() < f64::EPSILON);
}

#[test]
fn local_reference_wheel_uses_recovered_fifteen_unit_steps() {
    let mut window = Window::default();

    assert!((window.apply_reference_mouse_wheel(30) + 2.0).abs() < f64::EPSILON);
    window.reference_scroll_exit();
    assert!((window.reference_scroll_position + 2.0).abs() < f64::EPSILON);
}

#[test]
fn reference_filter_commits_and_updates_all_matching_rows() {
    let active = CircuitSettings {
        references: vec![
            ReferenceSetting {
                name: "zero".to_owned(),
                selection_mode: ReferenceSelectionMode::ModeZero,
                ..ReferenceSetting::default()
            },
            ReferenceSetting {
                name: "one".to_owned(),
                selection_mode: ReferenceSelectionMode::ModeOne,
                ..ReferenceSetting::default()
            },
            ReferenceSetting {
                name: "two".to_owned(),
                selection_mode: ReferenceSelectionMode::ModeTwo,
                ..ReferenceSetting::default()
            },
        ],
        ..CircuitSettings::default()
    };
    let mut window = Window {
        tree_items: vec!["filter".to_owned()],
        circuit_items: vec![true],
        circuit_settings: vec![CircuitSettings::default()],
        active_circuit_settings: Some(active),
        ..Window::default()
    };

    assert_eq!(
        window.apply_reference_visibility_filter(ReferenceVisibilityFilter::ModeOne),
        1
    );
    assert_eq!(
        window.circuit_settings[0]
            .references
            .iter()
            .map(|reference| reference.visibility)
            .collect::<Vec<_>>(),
        [
            ReferenceVisibility::Hidden,
            ReferenceVisibility::Visible,
            ReferenceVisibility::Hidden,
        ]
    );
    assert_eq!(
        window
            .active_circuit_settings
            .as_ref()
            .map(|settings| settings.references.len()),
        Some(3)
    );
}

#[test]
fn update_routes_general_editor_messages() {
    let mut window = Window::default();

    let _ = window.update(Message::RootFolderChanged("circuits".to_owned()));
    let _ = window.update(Message::ResultFolderChanged("results".to_owned()));
    let _ = window.update(Message::DataFileChanged("measurements.csv".to_owned()));
    let _ = window.update(Message::ShowReportChanged(true));
    let _ = window.update(Message::FilterGoodChanged(true));
    let _ = window.update(Message::Idle {
        client_height: 720.0,
    });
    let _ = window.update(Message::Load);
    let _ = window.update(Message::Save);
    let _ = window.update(Message::SaveAs);
    let _ = window.update(Message::Options);
    let _ = window.update(Message::NoOp);

    assert_eq!(window.root_folder, "circuits");
    assert_eq!(window.result_folder, "results");
    assert_eq!(window.data_file_name, "measurements.csv");
    assert!(window.report_options.show_report);
    assert!(window.report_options.filter_good);
    assert!((window.client_height - 720.0).abs() < f32::EPSILON);
}

#[test]
fn update_routes_testbench_actions_and_results() {
    let mut window = Window::default();
    window.initialize_model_test_bench_editor(StoredSettings::default());

    let _ = window.update(Message::New);
    let _ = window.update(Message::NewFolderSelected(Ok(Some(NewTestBench {
        folder: PathBuf::from("circuits"),
        circuits: vec!["first.tsc".to_owned()],
    }))));
    let _ = window.update(Message::NewFolderSelected(Err("new failed".to_owned())));
    let _ = window.update(Message::OptionsAccepted(Some(ModelTestOptionsRequest {
        timeout: 30,
        copy_reference_results: false,
    })));
    let _ = window.update(Message::RunMultiple);
    let _ = window.update(Message::MultipleFileSelected(Ok(Some(vec![
        "one.mtb".to_owned(),
        "two.mtb".to_owned(),
    ]))));
    let _ = window.update(Message::MultipleFileSelected(Ok(None)));
    let _ = window.update(Message::MultipleFileSelected(
        Err("batch failed".to_owned()),
    ));
    let _ = window.update(Message::StartTest);
    let _ = window.update(Message::OpenReplicationModifier);

    assert_eq!(window.pending_batch_paths, ["one.mtb", "two.mtb"]);
    assert_eq!(window.model.expect("model").timeout, 30);
    assert!(window.take_replication_file_modifier().is_some());
    assert_eq!(window.last_error.as_deref(), Some("batch failed"));
}

#[test]
fn update_routes_file_selection_and_discovery_messages() {
    let mut window = Window::default();

    let _ = window.update(Message::ModifyCircuitFolder);
    let _ = window.update(Message::CircuitFolderSelected(Some(PathBuf::from(
        "circuits",
    ))));
    let _ = window.update(Message::CircuitFolderSelected(None));
    let _ = window.update(Message::SelectResultFolder);
    let _ = window.update(Message::ResultFolderSelected(Some(PathBuf::from(
        "results",
    ))));
    let _ = window.update(Message::ResultFolderSelected(None));
    let _ = window.update(Message::ReloadCircuitFiles);
    let _ = window.update(Message::CircuitFilesDiscovered(Ok(vec![
        "first.tsc".to_owned(),
        "second.tsc".to_owned(),
    ])));
    let _ = window.update(Message::CircuitFilesDiscovered(Err(
        "discovery failed".to_owned()
    )));

    assert_eq!(window.root_folder, "circuits");
    assert_eq!(window.synchronized_root_folder, "circuits");
    assert_eq!(window.result_folder, "results");
    assert_eq!(window.last_error.as_deref(), Some("discovery failed"));
}

#[test]
fn update_routes_circuit_selection_and_setting_messages() {
    let mut window = Window {
        root_folder: "circuits".to_owned(),
        tree_items: vec!["first.tsc".to_owned()],
        circuit_items: vec![true],
        bold_tree_items: vec![false],
        circuit_settings: vec![CircuitSettings::default()],
        active_circuit_settings: Some(CircuitSettings::default()),
        ..Window::default()
    };

    let _ = window.update(Message::SelectAllCircuits);
    let _ = window.update(Message::DeselectAllCircuits);
    let _ = window.update(Message::InvertCircuitSelection);
    let _ = window.update(Message::TreeItemPressed(0));
    let _ = window.update(Message::OpenSelectedCircuit);
    let _ = window.update(Message::SampleCountChanged(2_048));
    let _ = window.update(Message::SimulationTypeChanged(
        SimulationType::AlternatingCurrent,
    ));
    let _ = window.update(Message::CircuitOptionChanged(
        CircuitOption::CornerTest,
        true,
    ));
    let _ = window.update(Message::TestModeChanged(CircuitTestMode::Compare));
    let _ = window.update(Message::ApplyTestModeToAll);
    let _ = window.update(Message::RunScopeChanged(RunScope::CurrentCircuit));
    let _ = window.update(Message::RunScopeChanged(RunScope::AllCircuits));

    assert_eq!(
        window.pending_circuit_to_open,
        Some(PathBuf::from("circuits/first.tsc"))
    );
    let _ = window.update(Message::DeleteSelectedCircuits);
    assert!(window.tree_items.is_empty());
}

#[test]
fn update_routes_reference_and_display_messages() {
    let mut window = Window {
        tree_items: vec!["first.tsc".to_owned()],
        circuit_items: vec![true],
        circuit_settings: vec![CircuitSettings {
            references: vec![ReferenceSetting {
                name: "curve".to_owned(),
                selected: true,
                ..ReferenceSetting::default()
            }],
            ..CircuitSettings::default()
        }],
        active_circuit_settings: Some(CircuitSettings {
            references: vec![ReferenceSetting {
                name: "curve".to_owned(),
                selected: true,
                ..ReferenceSetting::default()
            }],
            ..CircuitSettings::default()
        }),
        ..Window::default()
    };

    let local_messages = [
        LocalReferenceMessage::ReferenceBlockChanged(ReferenceBlock::LocalRange),
        LocalReferenceMessage::SelectAll,
        LocalReferenceMessage::DeselectAll,
        LocalReferenceMessage::TimeFieldChanged(TimeField::End),
        LocalReferenceMessage::TimeChanged("2".to_owned()),
        LocalReferenceMessage::ApplyTime,
        LocalReferenceMessage::ToleranceChanged("10".to_owned()),
        LocalReferenceMessage::ApplyTolerance,
        LocalReferenceMessage::Reset,
        LocalReferenceMessage::RemoveDataFile,
        LocalReferenceMessage::SetupCornerTest,
        LocalReferenceMessage::CurveNameChanged("renamed".to_owned()),
        LocalReferenceMessage::ChangeCurveName,
    ];
    for message in local_messages {
        let _ = window.update(Message::LocalReference(message));
    }

    let _ = window.update(Message::ReferenceVisibilityFilterChanged(
        ReferenceVisibilityFilter::All,
    ));
    let _ = window.update(Message::GlobalComparison(
        GlobalComparisonMessage::FromChanged("0".to_owned()),
    ));
    let _ = window.update(Message::GlobalComparison(
        GlobalComparisonMessage::ToChanged("2".to_owned()),
    ));
    let _ = window.update(Message::ReferenceData(ReferenceDataMessage::Select));
    let _ = window.update(Message::ReferenceData(ReferenceDataMessage::Selected(Ok(
        None,
    ))));
    let _ = window.update(Message::ReferenceData(ReferenceDataMessage::Selected(Err(
        "reference failed".to_owned(),
    ))));
    assert_eq!(window.last_error.as_deref(), Some("reference failed"));
    let _ = window.update(Message::ResultDisplay(
        ResultDisplayMessage::ReferenceKindChanged(ReferenceDisplayKind::Figure),
    ));
    let _ = window.update(Message::ResultDisplay(ResultDisplayMessage::LoadReference));
    let _ = window.update(Message::ResultDisplay(
        ResultDisplayMessage::ResultKindChanged(ResultDisplayKind::Pspice),
    ));
    let _ = window.update(Message::ResultDisplay(ResultDisplayMessage::LoadResult));

    assert_eq!(
        window.reference_display_kind,
        Some(ReferenceDisplayKind::Figure)
    );
    assert_eq!(window.result_display_kind, Some(ResultDisplayKind::Pspice));
    assert_eq!(
        window.last_error.as_deref(),
        Some("Spice result does not exist.")
    );
}

#[test]
fn display_labels_cover_every_model_test_choice() {
    let circuit_options = [
        CircuitOption::UseCustomComparisonRange,
        CircuitOption::CornerTest,
        CircuitOption::AddSpiceResult,
        CircuitOption::IncludeLtspiceResult,
        CircuitOption::IncludePspiceResult,
        CircuitOption::IncludeSimetrixResult,
        CircuitOption::UseDatasheetMinMax,
    ];
    assert!(
        circuit_options
            .into_iter()
            .all(|option| !option.label().is_empty())
    );

    assert_eq!(SimulationType::Transient.to_string(), "Transient");
    assert_eq!(SimulationType::DirectCurrent.to_string(), "DC");
    assert_eq!(SimulationType::AlternatingCurrent.to_string(), "AC");
    assert_eq!(ReferenceSelectionMode::ModeZero.to_string(), "Mode 0");
    assert_eq!(ReferenceSelectionMode::ModeOne.to_string(), "Mode 1");
    assert_eq!(ReferenceSelectionMode::ModeTwo.to_string(), "Mode 2");
    assert_eq!(ReferenceVisibilityFilter::All.to_string(), "All references");
    assert_eq!(
        ReferenceVisibilityFilter::ModeOne.to_string(),
        "Selection mode 1"
    );
    assert_eq!(
        ReferenceVisibilityFilter::ModeTwo.to_string(),
        "Selection mode 2"
    );
    assert_eq!(
        ReferenceVisibilityFilter::ModeZero.to_string(),
        "Selection mode 0"
    );
}

#[test]
fn circuit_option_messages_cover_every_option_route() {
    let options = [
        CircuitOption::UseCustomComparisonRange,
        CircuitOption::CornerTest,
        CircuitOption::AddSpiceResult,
        CircuitOption::IncludeLtspiceResult,
        CircuitOption::IncludePspiceResult,
        CircuitOption::IncludeSimetrixResult,
        CircuitOption::UseDatasheetMinMax,
    ];
    let mut window = Window {
        tree_items: vec!["first.tsc".to_owned()],
        circuit_items: vec![true],
        circuit_settings: vec![CircuitSettings::default()],
        active_circuit_settings: Some(CircuitSettings::default()),
        ..Window::default()
    };

    for option in options {
        let _ = window.update(Message::CircuitOptionChanged(option, true));
    }
    assert_eq!(window.circuit_settings[0].options.len(), options.len());

    for option in options {
        let _ = window.update(Message::CircuitOptionChanged(option, false));
    }
    assert!(window.circuit_settings[0].options.is_empty());
}

#[test]
fn circuit_discovery_covers_direct_and_recursive_tsc_files()
-> Result<(), Box<dyn std::error::Error>> {
    let directory = temporary_test_directory("circuit-discovery")?;
    let nested = directory.join("nested");
    fs::create_dir_all(&nested)?;
    fs::write(directory.join("alpha.TSC"), "")?;
    fs::write(directory.join("beta.tsc"), "")?;
    fs::write(directory.join("ignored.txt"), "")?;
    fs::write(nested.join("gamma.tsc"), "")?;

    let mut direct = discover_direct_circuit_files(&directory.to_string_lossy())?;
    direct.sort_unstable();
    assert_eq!(direct, ["alpha", "beta"]);

    let recursive = find_tsc_files(&directory)?;
    let recursive_paths = recursive.iter().map(PathBuf::from).collect::<Vec<_>>();
    assert_eq!(recursive_paths.len(), 3);
    assert!(recursive_paths.contains(&PathBuf::from("alpha.TSC")));
    assert!(recursive_paths.contains(&PathBuf::from("beta.tsc")));
    assert!(recursive_paths.contains(&PathBuf::from("nested").join("gamma.tsc")));

    fs::remove_dir_all(directory)?;
    Ok(())
}
