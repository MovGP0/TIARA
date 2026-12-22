use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
    time::{Duration, Instant},
};

use super::{
    AutoTestMessage, ChatSaveOutcome, CloseAction, ExitMessage, ExternalPictureMessage,
    ExternalPictureOutcome, ExternalPictureSelection, FILTER_TERMS, HELP_CONTEXT,
    LocalLlmAutoTestHost, LocalLlmChatSaveWorkflow, LocalLlmCloseWorkflow, LocalLlmConfiguration,
    LocalLlmCreateHost, LocalLlmCurrentPictureWorkflow, LocalLlmDestroyWorkflow,
    LocalLlmExternalPictureWorkflow, LocalLlmModelManagementHost, LocalLlmOptionsHost,
    LocalLlmOptionsWorkflow, LocalLlmPictureBatchHost, LocalLlmRequestWorkflow,
    LocalLlmSeedTextHost, LocalLlmShowWorkflow, LocalLlmStopWorkflow, LocalLlmTempCleanupHost,
    LocalLlmTimerWorkflow, LocalLlmWindow, LocalLlmWindowCloseWorkflow, LogSaveOutcome, Message,
    ModelManagementMessage, ModelManagementOutcome, NewChatMessage, OptionsApplyOutcome,
    PICTURE_BATCH_DELAY, PictureBatchMessage, PictureBatchStatus, PictureImportMessage,
    PictureImportOrigin, PictureImportSource, SHORT_LOG_FILE_NAME, SaveMessage, ShowOutcome,
    StopMessage, TempCleanupMessage, TimerFlow, TimerMessage, TimerTickOutcome,
    UserKeyPressMessage, UserKeyPressOutcome, UserSelectionMessage, load_log_for_export,
    write_selected_chat, write_selected_log,
};
use iced::keyboard::{Key, key::Named};

#[derive(Default)]
struct OptionsWorkflow {
    calls: usize,
}

struct OptionsHost {
    edited: Option<LocalLlmConfiguration>,
    voice_permitted: bool,
    prepared_model: String,
    calls: Vec<String>,
}

struct ModelManagementHost {
    refreshed_model: Option<String>,
    fail_at: Option<&'static str>,
    calls: Vec<String>,
}

impl ModelManagementHost {
    fn call(&mut self, name: &'static str) -> Result<(), &'static str> {
        self.calls.push(name.to_owned());
        if self.fail_at == Some(name) {
            Err(name)
        } else {
            Ok(())
        }
    }
}

impl LocalLlmModelManagementHost for ModelManagementHost {
    type Error = &'static str;

    fn explain_lm_studio_manual_download(&mut self) -> Result<(), Self::Error> {
        self.call("explain-manual-download")
    }

    fn show_model_manager(&mut self, mode: u32) -> Result<(), Self::Error> {
        self.calls.push(format!("show-model-manager:{mode}"));
        if self.fail_at == Some("show-model-manager") {
            Err("show-model-manager")
        } else {
            Ok(())
        }
    }

    fn refresh_models(&mut self) -> Result<Option<String>, Self::Error> {
        self.call("refresh-models")?;
        Ok(self.refreshed_model.clone())
    }
}

#[derive(Default)]
struct RequestWorkflow {
    fail: bool,
    calls: Vec<(String, bool)>,
}

impl LocalLlmRequestWorkflow for RequestWorkflow {
    type Error = &'static str;

    fn process_request(
        &mut self,
        selected_user: &str,
        force_preprocessing: bool,
    ) -> Result<(), Self::Error> {
        self.calls
            .push((selected_user.to_owned(), force_preprocessing));
        if self.fail {
            Err("request failed")
        } else {
            Ok(())
        }
    }
}

struct AutoTestHost {
    directory: PathBuf,
    fail_at: Option<&'static str>,
    calls: Vec<String>,
    stored_window: Option<u32>,
}

impl AutoTestHost {
    fn call(&mut self, name: &'static str) -> Result<(), &'static str> {
        self.calls.push(name.to_owned());
        if self.fail_at == Some(name) {
            Err(name)
        } else {
            Ok(())
        }
    }
}

impl LocalLlmStopWorkflow for AutoTestHost {
    type Error = &'static str;

    fn stop_request(&mut self, full_stop: bool) -> Result<(), Self::Error> {
        self.calls.push(format!("stop:{full_stop}"));
        if self.fail_at == Some("stop") {
            Err("stop")
        } else {
            Ok(())
        }
    }
}

impl LocalLlmAutoTestHost for AutoTestHost {
    type AutoTestWindow = u32;

    fn temporary_directory(&self) -> &Path {
        &self.directory
    }

    fn create_autotest_window(&mut self) -> Result<Self::AutoTestWindow, Self::Error> {
        self.call("create")?;
        Ok(7)
    }

    fn store_autotest_window(&mut self, window: Self::AutoTestWindow) -> Result<(), Self::Error> {
        self.call("store")?;
        self.stored_window = Some(window);
        Ok(())
    }

    fn enable_and_show_autotest_window(&mut self) -> Result<(), Self::Error> {
        self.call("enable-and-show")
    }
}

struct CurrentPictureWorkflow {
    document_path: PathBuf,
    fail: bool,
    calls: Vec<(PathBuf, PictureImportOrigin)>,
}

impl LocalLlmCurrentPictureWorkflow for CurrentPictureWorkflow {
    type Error = &'static str;

    fn current_document_path(&self) -> PathBuf {
        self.document_path.clone()
    }

    fn prepare_current_circuit_picture(
        &mut self,
        document_path: &Path,
        origin: PictureImportOrigin,
    ) -> Result<(), Self::Error> {
        self.calls.push((document_path.to_owned(), origin));
        if self.fail {
            Err("picture preparation failed")
        } else {
            Ok(())
        }
    }
}

struct ExternalPictureWorkflow {
    selection: Option<ExternalPictureSelection>,
    fail_at: Option<&'static str>,
    calls: Vec<&'static str>,
    requests: Vec<(Option<PathBuf>, PathBuf)>,
}

impl ExternalPictureWorkflow {
    fn call(&mut self, name: &'static str) -> Result<(), &'static str> {
        self.calls.push(name);
        if self.fail_at == Some(name) {
            Err(name)
        } else {
            Ok(())
        }
    }
}

impl LocalLlmExternalPictureWorkflow for ExternalPictureWorkflow {
    type Error = &'static str;

    fn select_external_picture(&mut self) -> Result<Option<ExternalPictureSelection>, Self::Error> {
        self.call("select")?;
        Ok(self.selection.clone())
    }

    fn show_missing_picture_error(&mut self) -> Result<(), Self::Error> {
        self.call("missing-picture")
    }

    fn show_missing_netlist_warning(&mut self) -> Result<(), Self::Error> {
        self.call("missing-netlist")
    }

    fn prepare_external_picture(
        &mut self,
        netlist_path: Option<&Path>,
        picture_path: &Path,
    ) -> Result<(), Self::Error> {
        self.call("prepare")?;
        self.requests
            .push((netlist_path.map(Path::to_owned), picture_path.to_owned()));
        Ok(())
    }
}

struct PictureBatchHost {
    busy: bool,
    fail_at: Option<&'static str>,
    calls: Vec<String>,
}

impl PictureBatchHost {
    fn record(&mut self, call: String, failure_name: &'static str) -> Result<(), &'static str> {
        self.calls.push(call);
        if self.fail_at == Some(failure_name) {
            Err(failure_name)
        } else {
            Ok(())
        }
    }
}

impl LocalLlmPictureBatchHost for PictureBatchHost {
    type Error = &'static str;

    fn open_document(&mut self, path: &Path) -> Result<(), Self::Error> {
        self.record(format!("open:{}", path.display()), "open")
    }

    fn start_current_picture(&mut self, path: &Path) -> Result<(), Self::Error> {
        self.record(format!("current:{}", path.display()), "current")
    }

    fn start_external_picture(
        &mut self,
        netlist_path: &Path,
        picture_path: &Path,
    ) -> Result<(), Self::Error> {
        self.record(
            format!(
                "external:{}:{}",
                netlist_path.display(),
                picture_path.display()
            ),
            "external",
        )
    }

    fn picture_request_busy(&self) -> bool {
        self.busy
    }
}

struct TempCleanupHost {
    directory: PathBuf,
    message_calls: usize,
    fail_message: bool,
}

impl LocalLlmTempCleanupHost for TempCleanupHost {
    type Error = &'static str;

    fn temporary_directory(&self) -> &Path {
        &self.directory
    }

    fn show_temp_files_deleted(&mut self) -> Result<(), Self::Error> {
        self.message_calls += 1;
        if self.fail_message {
            Err("message failed")
        } else {
            Ok(())
        }
    }
}

#[derive(Default)]
struct WindowCloseWorkflow {
    calls: usize,
}

impl LocalLlmWindowCloseWorkflow for WindowCloseWorkflow {
    fn request_close(&mut self) -> iced::Task<ExitMessage> {
        self.calls += 1;
        iced::Task::none()
    }
}

struct SeedTextHost {
    lines: Option<Vec<String>>,
    fail: bool,
    calls: usize,
}

impl LocalLlmSeedTextHost for SeedTextHost {
    type Error = &'static str;

    fn load_seed_lines(&mut self) -> Result<Option<Vec<String>>, Self::Error> {
        self.calls += 1;
        if self.fail {
            Err("seed load failed")
        } else {
            Ok(self.lines.clone())
        }
    }
}

fn test_temp_directory(name: &str) -> PathBuf {
    static NEXT_ID: AtomicUsize = AtomicUsize::new(0);
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join(".temp")
        .join(format!("local-llm-{name}-{}-{id}", std::process::id()))
}

impl LocalLlmOptionsHost for OptionsHost {
    type Error = &'static str;

    fn edit_options(
        &mut self,
        current: &LocalLlmConfiguration,
    ) -> Result<Option<LocalLlmConfiguration>, Self::Error> {
        self.calls.push(format!("edit:{}", current.interface_index));
        Ok(self.edited.clone())
    }

    fn voice_update_permitted(&mut self) -> bool {
        self.voice_permitted
    }
    fn apply_voice(&mut self, voice_index: i32) -> Result<(), Self::Error> {
        self.calls.push(format!("voice:{voice_index}"));
        Ok(())
    }
    fn stop_framework_two(&mut self) -> Result<(), Self::Error> {
        self.calls.push("stop-two".to_owned());
        Ok(())
    }
    fn request_framework_close(&mut self, name: &str) -> Result<(), Self::Error> {
        self.calls.push(format!("close:{name}"));
        Ok(())
    }
    fn prepare_framework_and_models(&mut self) -> Result<String, Self::Error> {
        self.calls.push("prepare".to_owned());
        Ok(self.prepared_model.clone())
    }
    fn rebuild_request_state(&mut self) -> Result<(), Self::Error> {
        self.calls.push("rebuild".to_owned());
        Ok(())
    }
    fn update_model_display(&mut self) -> Result<(), Self::Error> {
        self.calls.push("display".to_owned());
        Ok(())
    }
}

struct CreateHost {
    configuration: Option<LocalLlmConfiguration>,
    fail_load: bool,
}

impl LocalLlmCreateHost for CreateHost {
    type Error = &'static str;

    fn python_home(&mut self) -> Result<PathBuf, Self::Error> {
        Ok(PathBuf::from("python-home"))
    }

    fn load_configuration(&mut self) -> Result<Option<LocalLlmConfiguration>, Self::Error> {
        if self.fail_load {
            Err("settings unavailable")
        } else {
            Ok(self.configuration.clone())
        }
    }
}

struct ShowWorkflow {
    installed: bool,
    fail_at: Option<&'static str>,
    calls: Vec<&'static str>,
}

impl ShowWorkflow {
    fn call(&mut self, name: &'static str) -> Result<(), &'static str> {
        self.calls.push(name);
        if self.fail_at == Some(name) {
            Err(name)
        } else {
            Ok(())
        }
    }
}

impl LocalLlmShowWorkflow for ShowWorkflow {
    type Error = &'static str;

    fn prepare_controls_and_diagnostics(&mut self) -> Result<(), Self::Error> {
        self.call("prepare-controls")
    }

    fn load_sample_questions_if_present(&mut self) -> Result<(), Self::Error> {
        self.call("load-samples")
    }

    fn detect_and_apply_gpu(&mut self) -> Result<(), Self::Error> {
        self.call("detect-gpu")
    }

    fn prepare_runtime_endpoints(&mut self) -> Result<(), Self::Error> {
        self.call("prepare-runtime")
    }

    fn framework_is_installed(&mut self) -> Result<bool, Self::Error> {
        self.call("detect-framework")?;
        Ok(self.installed)
    }

    fn show_missing_environment_and_close(&mut self) -> Result<(), Self::Error> {
        self.call("missing-and-close")
    }

    fn initialize_installed_framework(&mut self) -> Result<(), Self::Error> {
        self.call("initialize-framework")
    }

    fn finish_show(&mut self) -> Result<(), Self::Error> {
        self.call("finish")
    }
}

struct CloseWorkflow {
    runtime_present: bool,
    fail_at: Option<&'static str>,
    calls: Vec<&'static str>,
}

impl CloseWorkflow {
    fn call(&mut self, name: &'static str) -> Result<(), &'static str> {
        self.calls.push(name);
        if self.fail_at == Some(name) {
            Err(name)
        } else {
            Ok(())
        }
    }
}

impl LocalLlmCloseWorkflow for CloseWorkflow {
    type Error = &'static str;

    fn stop_worker(&mut self) -> Result<(), Self::Error> {
        self.call("stop")
    }
    fn save_worker_state(&mut self) -> Result<(), Self::Error> {
        self.call("save-worker")
    }
    fn clear_python_home(&mut self) -> Result<(), Self::Error> {
        self.call("clear-python-home")
    }
    fn release_shared_runtime_if_present(&mut self) -> Result<bool, Self::Error> {
        self.call("release-runtime")?;
        Ok(self.runtime_present)
    }
    fn clean_up_windows(&mut self) -> Result<(), Self::Error> {
        self.call("cleanup-windows")
    }
    fn shut_down_services(&mut self) -> Result<(), Self::Error> {
        self.call("shutdown-services")
    }
    fn persist_configuration(&mut self) -> Result<(), Self::Error> {
        self.call("persist")
    }
}

#[derive(Default)]
struct DestroyWorkflow {
    calls: Vec<&'static str>,
}

impl LocalLlmDestroyWorkflow for DestroyWorkflow {
    fn clear_global_form_reference(&mut self) {
        self.calls.push("clear-global-form");
    }

    fn finish_destroy(&mut self) {
        self.calls.push("finish-destroy");
    }
}

impl LocalLlmOptionsWorkflow for OptionsWorkflow {
    fn show_options(&mut self) {
        self.calls += 1;
    }
}

#[derive(Default)]
struct StopWorkflow {
    flags: Vec<bool>,
}

impl LocalLlmStopWorkflow for StopWorkflow {
    type Error = ();

    fn stop_request(&mut self, full_stop: bool) -> Result<(), Self::Error> {
        self.flags.push(full_stop);
        Ok(())
    }
}

#[derive(Default)]
struct SaveWorkflow {
    calls: usize,
}

impl LocalLlmChatSaveWorkflow for SaveWorkflow {
    type Error = ();

    fn save_chat(&mut self) -> Result<(), Self::Error> {
        self.calls += 1;
        Ok(())
    }
}

struct TimerWorkflow {
    finish_at: Option<&'static str>,
    fail_at: Option<&'static str>,
    calls: Vec<&'static str>,
}

impl TimerWorkflow {
    fn phase(&mut self, name: &'static str) -> Result<TimerFlow, &'static str> {
        self.calls.push(name);
        if self.fail_at == Some(name) {
            Err(name)
        } else if self.finish_at == Some(name) {
            Ok(TimerFlow::FinishTick)
        } else {
            Ok(TimerFlow::Continue)
        }
    }
}

impl LocalLlmTimerWorkflow for TimerWorkflow {
    type Error = &'static str;

    fn inspect_python_error_marker(&mut self) -> Result<(), Self::Error> {
        self.phase("python-error").map(drop)
    }
    fn poll_framework_and_log(&mut self) -> Result<TimerFlow, Self::Error> {
        self.phase("framework-log")
    }
    fn handle_timeout_state(&mut self) -> Result<TimerFlow, Self::Error> {
        self.phase("timeout")
    }
    fn update_progress_window(&mut self) -> Result<(), Self::Error> {
        self.phase("progress").map(drop)
    }
    fn consume_answer_file(&mut self) -> Result<TimerFlow, Self::Error> {
        self.phase("answer")
    }
    fn consume_completion_marker(&mut self) -> Result<(), Self::Error> {
        self.phase("completion").map(drop)
    }
    fn finish_timer_tick(&mut self) -> Result<(), Self::Error> {
        self.phase("finish").map(drop)
    }
}

fn configuration(interface_index: i32, voice_index: i32) -> LocalLlmConfiguration {
    LocalLlmConfiguration {
        model: "old-model".to_owned(),
        embeddings_model: "embeddings".to_owned(),
        flags: 7,
        interface_index,
        voice_index,
    }
}

#[test]
fn options_menu_message_delegates_once_to_the_shared_workflow() {
    let mut window = LocalLlmWindow::default();
    let mut workflow = OptionsWorkflow::default();

    drop(window.update(Message::OptionsSelected, &mut workflow));

    assert_eq!(workflow.calls, 1);
}

#[test]
fn exit_menu_delegates_once_to_the_shared_close_coordinator() {
    let window = LocalLlmWindow::default();
    let mut workflow = WindowCloseWorkflow::default();

    drop(window.exit_clicked(&mut workflow));

    assert_eq!(workflow.calls, 1);
}

#[test]
fn new_chat_without_seed_path_clears_chat_and_sets_reset_state() {
    let mut window = LocalLlmWindow {
        chat_lines: vec!["old chat".to_owned()],
        ..LocalLlmWindow::default()
    };
    let mut host = SeedTextHost {
        lines: None,
        fail: false,
        calls: 0,
    };

    drop(
        window
            .update_new_chat(NewChatMessage::Requested, &mut host)
            .expect("new chat succeeds"),
    );

    assert!(window.chat_reset_pending());
    assert!(window.chat_lines().is_empty());
    assert_eq!(host.calls, 1);
}

#[test]
fn new_chat_wraps_loaded_seed_lines_with_assistant_and_blank_lines() {
    let mut window = LocalLlmWindow {
        chat_lines: vec!["old chat".to_owned()],
        ..LocalLlmWindow::default()
    };
    let mut host = SeedTextHost {
        lines: Some(vec!["first".to_owned(), "second".to_owned()]),
        fail: false,
        calls: 0,
    };

    window.new_chat_clicked(&mut host).expect("seed text loads");

    assert_eq!(
        window.chat_lines(),
        &[
            "Assistant:".to_owned(),
            "first".to_owned(),
            "second".to_owned(),
            String::new()
        ]
    );
}

#[test]
fn new_chat_load_error_does_not_restore_cleared_chat() {
    let mut window = LocalLlmWindow {
        chat_lines: vec!["old chat".to_owned()],
        ..LocalLlmWindow::default()
    };
    let mut host = SeedTextHost {
        lines: None,
        fail: true,
        calls: 0,
    };

    assert_eq!(window.new_chat_clicked(&mut host), Err("seed load failed"));
    assert!(window.chat_reset_pending());
    assert!(window.chat_lines().is_empty());
}

#[test]
fn model_click_message_delegates_once_to_the_shared_workflow() {
    let mut window = LocalLlmWindow::default();
    let mut workflow = OptionsWorkflow::default();

    drop(window.update(Message::ModelClicked, &mut workflow));

    assert_eq!(workflow.calls, 1);
    assert_eq!(window.configuration(), &LocalLlmConfiguration::default());
}

#[test]
fn stop_message_delegates_with_full_cleanup_enabled() {
    let mut window = LocalLlmWindow::default();
    let mut workflow = StopWorkflow::default();

    drop(
        window
            .update_stop(StopMessage::StopRequested, &mut workflow)
            .expect("stop succeeds"),
    );

    assert_eq!(workflow.flags, vec![true]);
}

#[test]
fn autotest_stops_deletes_named_logs_and_launches_stored_window_in_order() {
    let directory = test_temp_directory("autotest-launch");
    fs::create_dir_all(&directory).expect("test directory is created");
    fs::write(directory.join("log_short.json"), b"short").expect("short log is written");
    fs::write(directory.join("log.json"), b"full").expect("full log is written");
    fs::write(directory.join("keep.txt"), b"keep").expect("unrelated file is written");
    let mut host = AutoTestHost {
        directory: directory.clone(),
        fail_at: None,
        calls: Vec::new(),
        stored_window: None,
    };
    let mut window = LocalLlmWindow::default();

    drop(
        window
            .update_autotest(AutoTestMessage::Launch, &mut host)
            .expect("autotest launches"),
    );

    assert!(!directory.join("log_short.json").exists());
    assert!(!directory.join("log.json").exists());
    assert!(directory.join("keep.txt").exists());
    assert_eq!(
        host.calls,
        vec!["stop:true", "create", "store", "enable-and-show"]
    );
    assert_eq!(host.stored_window, Some(7));
    fs::remove_dir_all(&directory).expect("test directory is removed");
}

#[test]
fn autotest_launches_when_prior_logs_are_absent() {
    let directory = test_temp_directory("autotest-no-logs");
    let mut host = AutoTestHost {
        directory,
        fail_at: None,
        calls: Vec::new(),
        stored_window: None,
    };
    let window = LocalLlmWindow::default();

    assert_eq!(window.autotest_clicked(&mut host), Ok(()));
    assert_eq!(
        host.calls,
        vec!["stop:true", "create", "store", "enable-and-show"]
    );
}

#[test]
fn autotest_stop_error_preserves_logs_and_prevents_window_creation() {
    let directory = test_temp_directory("autotest-stop-error");
    fs::create_dir_all(&directory).expect("test directory is created");
    let log = directory.join("log.json");
    fs::write(&log, b"full").expect("full log is written");
    let mut host = AutoTestHost {
        directory: directory.clone(),
        fail_at: Some("stop"),
        calls: Vec::new(),
        stored_window: None,
    };
    let window = LocalLlmWindow::default();

    assert_eq!(window.autotest_clicked(&mut host), Err("stop"));
    assert!(log.exists());
    assert_eq!(host.calls, vec!["stop:true"]);
    assert_eq!(host.stored_window, None);
    fs::remove_dir_all(&directory).expect("test directory is removed");
}

#[test]
fn autotest_creation_error_occurs_after_log_cleanup() {
    let directory = test_temp_directory("autotest-create-error");
    fs::create_dir_all(&directory).expect("test directory is created");
    let log = directory.join("log_short.json");
    fs::write(&log, b"short").expect("short log is written");
    let mut host = AutoTestHost {
        directory: directory.clone(),
        fail_at: Some("create"),
        calls: Vec::new(),
        stored_window: None,
    };
    let window = LocalLlmWindow::default();

    assert_eq!(window.autotest_clicked(&mut host), Err("create"));
    assert!(!log.exists());
    assert_eq!(host.calls, vec!["stop:true", "create"]);
    assert_eq!(host.stored_window, None);
    fs::remove_dir_all(&directory).expect("test directory is removed");
}

#[test]
fn current_picture_menu_clears_external_mode_and_prepares_interactive_request() {
    let mut window = LocalLlmWindow {
        picture_import_source: PictureImportSource::External,
        picture_import_origin: PictureImportOrigin::Batch,
        picture_document_path: PathBuf::from("old.cir"),
        ..LocalLlmWindow::default()
    };
    let mut workflow = CurrentPictureWorkflow {
        document_path: PathBuf::from("current.tsc"),
        fail: false,
        calls: Vec::new(),
    };

    drop(
        window
            .update_current_picture(
                PictureImportMessage::CurrentCircuit(PictureImportOrigin::Interactive),
                &mut workflow,
            )
            .expect("picture preparation succeeds"),
    );

    assert_eq!(
        window.picture_import_source(),
        PictureImportSource::CurrentCircuit
    );
    assert_eq!(
        window.picture_import_origin(),
        PictureImportOrigin::Interactive
    );
    assert_eq!(window.picture_document_path(), Path::new("current.tsc"));
    assert_eq!(
        workflow.calls,
        vec![(
            PathBuf::from("current.tsc"),
            PictureImportOrigin::Interactive
        )]
    );
}

#[test]
fn current_picture_batch_origin_is_forwarded_to_shared_workflow() {
    let mut window = LocalLlmWindow::default();
    let mut workflow = CurrentPictureWorkflow {
        document_path: PathBuf::from("batch.tsc"),
        fail: false,
        calls: Vec::new(),
    };

    assert_eq!(
        window.import_current_circuit_picture(PictureImportOrigin::Batch, &mut workflow),
        Ok(())
    );
    assert_eq!(
        workflow.calls,
        vec![(PathBuf::from("batch.tsc"), PictureImportOrigin::Batch)]
    );
}

#[test]
fn current_picture_workflow_error_keeps_copied_request_state() {
    let mut window = LocalLlmWindow {
        picture_import_source: PictureImportSource::External,
        ..LocalLlmWindow::default()
    };
    let mut workflow = CurrentPictureWorkflow {
        document_path: PathBuf::from("current.tsc"),
        fail: true,
        calls: Vec::new(),
    };

    assert_eq!(
        window.import_current_circuit_picture(PictureImportOrigin::Interactive, &mut workflow),
        Err("picture preparation failed")
    );
    assert_eq!(
        window.picture_import_source(),
        PictureImportSource::CurrentCircuit
    );
    assert_eq!(window.picture_document_path(), Path::new("current.tsc"));
}

#[test]
fn external_picture_cancel_is_a_complete_noop() {
    let mut window = LocalLlmWindow {
        picture_import_source: PictureImportSource::CurrentCircuit,
        picture_document_path: PathBuf::from("current.tsc"),
        ..LocalLlmWindow::default()
    };
    let mut workflow = ExternalPictureWorkflow {
        selection: None,
        fail_at: None,
        calls: Vec::new(),
        requests: Vec::new(),
    };

    assert_eq!(
        window.import_external_picture(&mut workflow),
        Ok(ExternalPictureOutcome::Cancelled)
    );
    assert_eq!(workflow.calls, vec!["select"]);
    assert_eq!(
        window.picture_import_source(),
        PictureImportSource::CurrentCircuit
    );
    assert_eq!(window.picture_document_path(), Path::new("current.tsc"));
}

#[test]
fn external_picture_missing_picture_reports_error_without_state_change() {
    let mut window = LocalLlmWindow {
        picture_import_source: PictureImportSource::CurrentCircuit,
        picture_document_path: PathBuf::from("current.tsc"),
        ..LocalLlmWindow::default()
    };
    let mut workflow = ExternalPictureWorkflow {
        selection: Some(ExternalPictureSelection {
            picture_path: None,
            netlist_path: Some(PathBuf::from("external.cir")),
        }),
        fail_at: None,
        calls: Vec::new(),
        requests: Vec::new(),
    };

    assert_eq!(
        window.import_external_picture(&mut workflow),
        Ok(ExternalPictureOutcome::PictureMissing)
    );
    assert_eq!(workflow.calls, vec!["select", "missing-picture"]);
    assert_eq!(
        window.picture_import_source(),
        PictureImportSource::CurrentCircuit
    );
    assert!(workflow.requests.is_empty());
}

#[test]
fn external_picture_missing_netlist_warns_then_continues() {
    let mut window = LocalLlmWindow::default();
    let mut workflow = ExternalPictureWorkflow {
        selection: Some(ExternalPictureSelection {
            picture_path: Some(PathBuf::from("picture.png")),
            netlist_path: None,
        }),
        fail_at: None,
        calls: Vec::new(),
        requests: Vec::new(),
    };

    let (task, outcome) = window
        .update_external_picture(ExternalPictureMessage::Open, &mut workflow)
        .expect("external request succeeds");
    drop(task);

    assert_eq!(outcome, ExternalPictureOutcome::Requested);
    assert_eq!(workflow.calls, vec!["select", "missing-netlist", "prepare"]);
    assert_eq!(
        workflow.requests,
        vec![(None, PathBuf::from("picture.png"))]
    );
    assert_eq!(
        window.picture_import_source(),
        PictureImportSource::External
    );
    assert_eq!(window.picture_document_path(), Path::new("picture.png"));
}

#[test]
fn external_picture_with_netlist_skips_warning_and_forwards_both_paths() {
    let mut window = LocalLlmWindow::default();
    let mut workflow = ExternalPictureWorkflow {
        selection: Some(ExternalPictureSelection {
            picture_path: Some(PathBuf::from("picture.png")),
            netlist_path: Some(PathBuf::from("external.cir")),
        }),
        fail_at: None,
        calls: Vec::new(),
        requests: Vec::new(),
    };

    assert_eq!(
        window.import_external_picture(&mut workflow),
        Ok(ExternalPictureOutcome::Requested)
    );
    assert_eq!(workflow.calls, vec!["select", "prepare"]);
    assert_eq!(
        workflow.requests,
        vec![(
            Some(PathBuf::from("external.cir")),
            PathBuf::from("picture.png")
        )]
    );
}

#[test]
fn external_picture_prepare_error_keeps_validated_picture_state() {
    let mut window = LocalLlmWindow::default();
    let mut workflow = ExternalPictureWorkflow {
        selection: Some(ExternalPictureSelection {
            picture_path: Some(PathBuf::from("picture.png")),
            netlist_path: Some(PathBuf::from("external.cir")),
        }),
        fail_at: Some("prepare"),
        calls: Vec::new(),
        requests: Vec::new(),
    };

    assert_eq!(
        window.import_external_picture(&mut workflow),
        Err("prepare")
    );
    assert_eq!(
        window.picture_import_source(),
        PictureImportSource::External
    );
    assert_eq!(window.picture_document_path(), Path::new("picture.png"));
    assert_eq!(workflow.calls, vec!["select", "prepare"]);
}

#[test]
fn picture_batch_runs_tsc_then_external_png_with_idle_and_delay_gates() {
    let root = test_temp_directory("picture-batch");
    let ext = root.join("Ext");
    fs::create_dir_all(&ext).expect("batch directories are created");
    let document = root.join("first.TSC");
    let picture = ext.join("second.PNG");
    fs::write(&document, b"document").expect("document is written");
    fs::write(&picture, b"picture").expect("picture is written");
    fs::write(root.join("ignored.txt"), b"ignored").expect("other file is written");
    fs::create_dir(root.join("directory.tsc")).expect("matching directory is created");
    let mut host = PictureBatchHost {
        busy: true,
        fail_at: None,
        calls: Vec::new(),
    };
    let mut window = LocalLlmWindow::default();

    window
        .start_picture_batch_from(&root, &mut host)
        .expect("first request starts");
    assert_eq!(
        window.picture_batch_status(),
        PictureBatchStatus::WaitingForRequest
    );
    assert_eq!(window.remaining_picture_batch_items(), 1);
    assert_eq!(
        host.calls,
        vec![
            format!("open:{}", document.display()),
            format!("current:{}", document.display())
        ]
    );
    drop(window.picture_batch_subscription());

    let now = Instant::now();
    window
        .tick_picture_batch(now, &mut host)
        .expect("busy poll succeeds");
    assert_eq!(
        window.picture_batch_status(),
        PictureBatchStatus::WaitingForRequest
    );

    host.busy = false;
    window
        .tick_picture_batch(now, &mut host)
        .expect("idle poll succeeds");
    assert_eq!(
        window.picture_batch_status(),
        PictureBatchStatus::DelayUntil(now + PICTURE_BATCH_DELAY)
    );
    window
        .tick_picture_batch(now + Duration::from_millis(499), &mut host)
        .expect("early delay poll succeeds");
    assert_eq!(host.calls.len(), 2);

    window
        .tick_picture_batch(now + PICTURE_BATCH_DELAY, &mut host)
        .expect("external request starts");
    assert_eq!(
        host.calls[2],
        format!(
            "external:{}:{}",
            picture.with_extension("cir").display(),
            picture.display()
        )
    );
    assert_eq!(
        window.picture_import_source(),
        PictureImportSource::External
    );
    assert_eq!(window.picture_document_path(), picture.as_path());

    window
        .tick_picture_batch(now + PICTURE_BATCH_DELAY, &mut host)
        .expect("second idle poll succeeds");
    window
        .tick_picture_batch(now + PICTURE_BATCH_DELAY * 2, &mut host)
        .expect("batch completion succeeds");
    assert_eq!(window.picture_batch_status(), PictureBatchStatus::Complete);
    fs::remove_dir_all(&root).expect("test directory is removed");
}

#[test]
fn picture_batch_stop_is_honored_after_current_request_delay() {
    let root = test_temp_directory("picture-batch-stop");
    let ext = root.join("Ext");
    fs::create_dir_all(&ext).expect("batch directories are created");
    fs::write(root.join("first.tsc"), b"document").expect("document is written");
    fs::write(ext.join("second.png"), b"picture").expect("picture is written");
    let mut host = PictureBatchHost {
        busy: false,
        fail_at: None,
        calls: Vec::new(),
    };
    let mut window = LocalLlmWindow::default();
    window
        .start_picture_batch_from(&root, &mut host)
        .expect("first request starts");
    let now = Instant::now();
    window
        .tick_picture_batch(now, &mut host)
        .expect("idle poll succeeds");
    window.request_picture_batch_stop();

    window
        .tick_picture_batch(now + PICTURE_BATCH_DELAY, &mut host)
        .expect("stop completes batch");

    assert_eq!(window.picture_batch_status(), PictureBatchStatus::Complete);
    assert_eq!(window.remaining_picture_batch_items(), 0);
    assert_eq!(host.calls.len(), 2);
    fs::remove_dir_all(&root).expect("test directory is removed");
}

#[test]
fn picture_batch_missing_root_completes_without_host_calls() {
    let root = test_temp_directory("picture-batch-missing");
    let mut host = PictureBatchHost {
        busy: false,
        fail_at: None,
        calls: Vec::new(),
    };
    let mut window = LocalLlmWindow::default();

    assert_eq!(window.start_picture_batch_from(&root, &mut host), Ok(()));
    assert_eq!(window.picture_batch_status(), PictureBatchStatus::Complete);
    assert!(host.calls.is_empty());
}

#[test]
fn picture_batch_tick_message_routes_through_the_iced_adapter() {
    let mut host = PictureBatchHost {
        busy: false,
        fail_at: None,
        calls: Vec::new(),
    };
    let mut window = LocalLlmWindow::default();

    drop(
        window
            .update_picture_batch(PictureBatchMessage::Tick(Instant::now()), &mut host)
            .expect("idle tick succeeds"),
    );

    assert!(host.calls.is_empty());
}

#[test]
fn save_as_message_delegates_once_to_the_shared_chat_exporter() {
    let mut window = LocalLlmWindow::default();
    let mut workflow = SaveWorkflow::default();

    drop(
        window
            .update_save(SaveMessage::SaveAsRequested, &mut workflow)
            .expect("save succeeds"),
    );

    assert_eq!(workflow.calls, 1);
}

#[test]
fn chat_text_preserves_lines_with_windows_line_endings() {
    let window = LocalLlmWindow {
        chat_lines: vec!["Assistant:".to_owned(), "Grüße".to_owned(), String::new()],
        ..LocalLlmWindow::default()
    };

    assert_eq!(window.chat_text(), "Assistant:\r\nGrüße\r\n\r\n");
    drop(window.save_chat_clicked());
}

#[test]
fn chat_save_cancellation_is_a_file_system_noop() {
    assert_eq!(
        write_selected_chat(None, "chat text").expect("cancellation succeeds"),
        ChatSaveOutcome::Cancelled
    );
}

#[test]
fn accepted_chat_save_writes_utf8_text() {
    let directory = test_temp_directory("chat-save");
    fs::create_dir_all(&directory).expect("test directory is created");
    let path = directory.join("chat.txt");

    assert_eq!(
        write_selected_chat(Some(&path), "Assistant:\r\nGrüße\r\n").expect("chat is saved"),
        ChatSaveOutcome::Saved
    );
    assert_eq!(
        fs::read(&path).expect("saved file is read"),
        "Assistant:\r\nGrüße\r\n".as_bytes()
    );
    fs::remove_dir_all(&directory).expect("test directory is removed");
}

#[test]
fn accepted_empty_chat_creates_an_empty_file() {
    let directory = test_temp_directory("empty-chat-save");
    fs::create_dir_all(&directory).expect("test directory is created");
    let path = directory.join("chat.txt");

    assert_eq!(
        write_selected_chat(Some(&path), "").expect("empty chat is saved"),
        ChatSaveOutcome::Saved
    );
    assert_eq!(
        fs::read(&path).expect("saved file is read"),
        Vec::<u8>::new()
    );
    fs::remove_dir_all(&directory).expect("test directory is removed");
}

#[test]
fn full_log_export_suppresses_missing_and_invalid_utf8_sources() {
    let directory = test_temp_directory("full-log-source-errors");
    fs::create_dir_all(&directory).expect("test directory is created");
    assert_eq!(load_log_for_export(&directory.join("missing.json")), None);
    let invalid = directory.join("invalid.json");
    fs::write(&invalid, [0xFF, 0xFE]).expect("invalid UTF-8 file is written");
    assert_eq!(load_log_for_export(&invalid), None);
    fs::remove_dir_all(&directory).expect("test directory is removed");
}

#[test]
fn full_log_export_loads_existing_utf8_source_before_dialog() {
    let directory = test_temp_directory("full-log-load");
    fs::create_dir_all(&directory).expect("test directory is created");
    let source = directory.join("log.json");
    fs::write(&source, "{\"message\":\"Grüße\"}").expect("UTF-8 source file is written");
    let window = LocalLlmWindow::default();

    assert_eq!(
        load_log_for_export(&source).as_deref(),
        Some("{\"message\":\"Grüße\"}")
    );
    drop(window.save_full_log_clicked(&directory));
    fs::remove_dir_all(&directory).expect("test directory is removed");
}

#[test]
fn full_log_save_cancellation_is_a_file_system_noop() {
    assert_eq!(
        write_selected_log(None, "{}\r\n").expect("cancellation succeeds"),
        LogSaveOutcome::Cancelled
    );
}

#[test]
fn accepted_full_log_save_writes_loaded_utf8_text() {
    let directory = test_temp_directory("full-log-save");
    fs::create_dir_all(&directory).expect("test directory is created");
    let destination = directory.join("export.log");

    assert_eq!(
        write_selected_log(Some(&destination), "{\"message\":\"Grüße\"}\r\n")
            .expect("log is saved"),
        LogSaveOutcome::Saved
    );
    assert_eq!(
        fs::read(&destination).expect("saved log is read"),
        "{\"message\":\"Grüße\"}\r\n".as_bytes()
    );
    fs::remove_dir_all(&directory).expect("test directory is removed");
}

#[test]
fn short_log_export_targets_distinct_recovered_source_name() {
    let directory = PathBuf::from("runtime-logs");
    let window = LocalLlmWindow::default();

    assert_eq!(
        directory.join(SHORT_LOG_FILE_NAME),
        PathBuf::from("runtime-logs").join("log_short.json")
    );
    drop(window.save_short_log_clicked(&directory));
}

#[test]
fn timer_tick_runs_all_recovered_phases_and_clears_guard() {
    let mut window = LocalLlmWindow::default();
    let mut host = TimerWorkflow {
        finish_at: None,
        fail_at: None,
        calls: Vec::new(),
    };

    let (task, outcome) = window
        .update_timer(TimerMessage::Tick, &mut host)
        .expect("tick succeeds");
    drop(task);

    assert_eq!(outcome, TimerTickOutcome::Completed);
    assert!(!window.timer_in_progress());
    assert_eq!(
        host.calls,
        vec![
            "python-error",
            "framework-log",
            "timeout",
            "progress",
            "answer",
            "completion",
            "finish"
        ]
    );
}

#[test]
fn timer_tick_honors_early_exit_and_reentrancy_guard() {
    let mut window = LocalLlmWindow::default();
    let mut early = TimerWorkflow {
        finish_at: Some("framework-log"),
        fail_at: None,
        calls: Vec::new(),
    };
    assert_eq!(
        window.timer_tick(&mut early),
        Ok(TimerTickOutcome::FinishedEarly)
    );
    assert_eq!(early.calls, vec!["python-error", "framework-log"]);
    assert!(!window.timer_in_progress());

    window.timer_in_progress = true;
    let mut skipped = TimerWorkflow {
        finish_at: None,
        fail_at: None,
        calls: Vec::new(),
    };
    assert_eq!(
        window.timer_tick(&mut skipped),
        Ok(TimerTickOutcome::SkippedReentrant)
    );
    assert!(skipped.calls.is_empty());
}

#[test]
fn timer_host_error_stops_later_phases_and_retains_guard() {
    let mut window = LocalLlmWindow::default();
    let mut host = TimerWorkflow {
        finish_at: None,
        fail_at: Some("progress"),
        calls: Vec::new(),
    };

    assert_eq!(window.timer_tick(&mut host), Err("progress"));
    assert!(window.timer_in_progress());
    assert_eq!(
        host.calls,
        vec!["python-error", "framework-log", "timeout", "progress"]
    );
}

#[test]
fn temp_cleanup_deletes_files_continues_past_directory_and_reports_success() {
    let directory = test_temp_directory("files");
    let nested = directory.join("nested");
    fs::create_dir_all(&nested).expect("test directory is created");
    fs::write(directory.join("first.tmp"), b"first").expect("first file is written");
    fs::write(directory.join("second"), b"second").expect("second file is written");
    let mut host = TempCleanupHost {
        directory: directory.clone(),
        message_calls: 0,
        fail_message: false,
    };
    let window = LocalLlmWindow::default();

    window
        .delete_temp_files_clicked(&mut host)
        .expect("completion message succeeds");

    assert!(!directory.join("first.tmp").exists());
    assert!(!directory.join("second").exists());
    assert!(nested.exists());
    assert_eq!(host.message_calls, 1);
    fs::remove_dir_all(&directory).expect("test directory is removed");
}

#[test]
fn temp_cleanup_reports_success_when_directory_is_absent() {
    let directory = test_temp_directory("absent");
    let mut host = TempCleanupHost {
        directory,
        message_calls: 0,
        fail_message: false,
    };
    let mut window = LocalLlmWindow::default();

    drop(
        window
            .update_temp_cleanup(TempCleanupMessage::DeleteFiles, &mut host)
            .expect("completion message succeeds"),
    );

    assert_eq!(host.message_calls, 1);
}

#[test]
fn temp_cleanup_returns_completion_message_error_after_deleting_files() {
    let directory = test_temp_directory("message-error");
    fs::create_dir_all(&directory).expect("test directory is created");
    let file = directory.join("file.tmp");
    fs::write(&file, b"temporary").expect("test file is written");
    let mut host = TempCleanupHost {
        directory: directory.clone(),
        message_calls: 0,
        fail_message: true,
    };
    let window = LocalLlmWindow::default();

    assert_eq!(
        window.delete_temp_files_clicked(&mut host),
        Err("message failed")
    );
    assert!(!file.exists());
    assert_eq!(host.message_calls, 1);
    fs::remove_dir_all(&directory).expect("test directory is removed");
}

#[test]
fn model_downloader_explains_lm_studio_without_opening_or_refreshing() {
    let mut window = LocalLlmWindow {
        configuration: configuration(1, 0),
        ..LocalLlmWindow::default()
    };
    let mut host = ModelManagementHost {
        refreshed_model: Some("new-model".to_owned()),
        fail_at: None,
        calls: Vec::new(),
    };

    let (task, outcome) = window
        .update_model_management(ModelManagementMessage::Open, &mut host)
        .expect("manual-download guidance succeeds");
    drop(task);

    assert_eq!(outcome, ModelManagementOutcome::ManualDownloadExplained);
    assert_eq!(host.calls, vec!["explain-manual-download"]);
    assert_eq!(window.configuration().model, "old-model");
}

#[test]
fn model_downloader_opens_mode_four_then_stores_refreshed_model() {
    let mut window = LocalLlmWindow {
        configuration: configuration(0, 0),
        ..LocalLlmWindow::default()
    };
    let mut host = ModelManagementHost {
        refreshed_model: Some("new-model".to_owned()),
        fail_at: None,
        calls: Vec::new(),
    };

    assert_eq!(
        window.model_downloader_clicked(&mut host),
        Ok(ModelManagementOutcome::ModelUpdated)
    );
    assert_eq!(host.calls, vec!["show-model-manager:4", "refresh-models"]);
    assert_eq!(window.configuration().model, "new-model");
}

#[test]
fn model_downloader_keeps_prior_model_when_refresh_has_no_selection() {
    let mut window = LocalLlmWindow {
        configuration: configuration(2, 0),
        ..LocalLlmWindow::default()
    };
    let mut host = ModelManagementHost {
        refreshed_model: None,
        fail_at: None,
        calls: Vec::new(),
    };

    assert_eq!(
        window.model_downloader_clicked(&mut host),
        Ok(ModelManagementOutcome::PriorModelKept)
    );
    assert_eq!(window.configuration().model, "old-model");
}

#[test]
fn model_downloader_stops_after_dialog_error() {
    let mut window = LocalLlmWindow {
        configuration: configuration(0, 0),
        ..LocalLlmWindow::default()
    };
    let mut host = ModelManagementHost {
        refreshed_model: Some("new-model".to_owned()),
        fail_at: Some("show-model-manager"),
        calls: Vec::new(),
    };

    assert_eq!(
        window.model_downloader_clicked(&mut host),
        Err("show-model-manager")
    );
    assert_eq!(host.calls, vec!["show-model-manager:4"]);
    assert_eq!(window.configuration().model, "old-model");
}

#[test]
fn user_selection_updates_display_then_forces_request_preprocessing() {
    let mut window = LocalLlmWindow::default();
    let mut workflow = RequestWorkflow::default();

    drop(
        window
            .update_user_selection(
                UserSelectionMessage::Selected("Circuit designer".to_owned()),
                &mut workflow,
            )
            .expect("request succeeds"),
    );

    assert_eq!(window.selected_user(), "Circuit designer");
    assert_eq!(workflow.calls, vec![("Circuit designer".to_owned(), true)]);
}

#[test]
fn user_selection_remains_applied_when_request_pipeline_fails() {
    let mut window = LocalLlmWindow::default();
    let mut workflow = RequestWorkflow {
        fail: true,
        calls: Vec::new(),
    };

    assert_eq!(
        window.user_selected("Reviewer".to_owned(), &mut workflow),
        Err("request failed")
    );
    assert_eq!(window.selected_user(), "Reviewer");
    assert_eq!(workflow.calls, vec![("Reviewer".to_owned(), true)]);
}

#[test]
fn user_key_press_ignores_non_enter_keys() {
    let mut window = LocalLlmWindow {
        selected_user: "Reviewer".to_owned(),
        ..LocalLlmWindow::default()
    };
    let mut workflow = RequestWorkflow::default();

    assert_eq!(
        window.user_key_pressed(&Key::Character("r".into()), &mut workflow),
        Ok(UserKeyPressOutcome::Ignored)
    );
    assert!(window.user_entries().is_empty());
    assert!(workflow.calls.is_empty());
}

#[test]
fn user_enter_adds_missing_text_and_submits_forced_request() {
    let mut window = LocalLlmWindow {
        selected_user: "Reviewer".to_owned(),
        user_entries: vec!["Circuit designer".to_owned()],
        ..LocalLlmWindow::default()
    };
    let mut workflow = RequestWorkflow::default();

    let (task, outcome) = window
        .update_user_key_press(
            UserKeyPressMessage::Pressed(Key::Named(Named::Enter)),
            &mut workflow,
        )
        .expect("request succeeds");
    drop(task);

    assert_eq!(outcome, UserKeyPressOutcome::Submitted);
    assert_eq!(
        window.user_entries(),
        &["Circuit designer".to_owned(), "Reviewer".to_owned()]
    );
    assert_eq!(workflow.calls, vec![("Reviewer".to_owned(), true)]);
}

#[test]
fn user_enter_does_not_duplicate_an_existing_entry() {
    let mut window = LocalLlmWindow {
        selected_user: "Reviewer".to_owned(),
        user_entries: vec!["Reviewer".to_owned()],
        ..LocalLlmWindow::default()
    };
    let mut workflow = RequestWorkflow::default();

    assert_eq!(
        window.user_key_pressed(&Key::Named(Named::Enter), &mut workflow),
        Ok(UserKeyPressOutcome::Submitted)
    );
    assert_eq!(window.user_entries(), &["Reviewer".to_owned()]);
}

#[test]
fn user_enter_keeps_new_entry_when_request_pipeline_fails() {
    let mut window = LocalLlmWindow {
        selected_user: "Reviewer".to_owned(),
        ..LocalLlmWindow::default()
    };
    let mut workflow = RequestWorkflow {
        fail: true,
        calls: Vec::new(),
    };

    assert_eq!(
        window.user_key_pressed(&Key::Named(Named::Enter), &mut workflow),
        Err("request failed")
    );
    assert_eq!(window.user_entries(), &["Reviewer".to_owned()]);
    assert_eq!(workflow.calls, vec![("Reviewer".to_owned(), true)]);
}

#[test]
fn options_button_cancel_is_a_complete_noop() {
    let mut window = LocalLlmWindow {
        configuration: configuration(0, 1),
        ..LocalLlmWindow::default()
    };
    let before = window.configuration.clone();
    let mut host = OptionsHost {
        edited: None,
        voice_permitted: true,
        prepared_model: "prepared".to_owned(),
        calls: Vec::new(),
    };

    assert_eq!(
        window.options_button_clicked(&mut host),
        Ok(OptionsApplyOutcome::Cancelled)
    );
    assert_eq!(window.configuration(), &before);
    assert_eq!(host.calls, vec!["edit:0"]);
}

#[test]
fn options_button_applies_voice_and_changed_framework_workflow() {
    let mut window = LocalLlmWindow {
        configuration: configuration(2, 1),
        ..LocalLlmWindow::default()
    };
    let mut host = OptionsHost {
        edited: Some(configuration(0, 3)),
        voice_permitted: true,
        prepared_model: "prepared".to_owned(),
        calls: Vec::new(),
    };

    assert_eq!(
        window.options_button_clicked(&mut host),
        Ok(OptionsApplyOutcome::Applied)
    );
    assert_eq!(window.configuration().interface_index, 0);
    assert_eq!(window.configuration().voice_index, 3);
    assert_eq!(window.configuration().model, "prepared");
    assert_eq!(
        host.calls,
        vec![
            "edit:2", "voice:3", "stop-two", "prepare", "rebuild", "display"
        ]
    );
}

#[test]
fn options_button_prompts_for_old_external_framework_and_skips_voice_guard() {
    let mut window = LocalLlmWindow {
        configuration: configuration(1, 1),
        ..LocalLlmWindow::default()
    };
    let mut host = OptionsHost {
        edited: Some(configuration(2, 4)),
        voice_permitted: false,
        prepared_model: "new".to_owned(),
        calls: Vec::new(),
    };

    assert_eq!(
        window.options_button_clicked(&mut host),
        Ok(OptionsApplyOutcome::Applied)
    );
    assert_eq!(
        host.calls,
        vec!["edit:1", "close:LM Studio", "prepare", "rebuild", "display"]
    );
}

#[test]
fn form_create_uses_recovered_defaults_when_configuration_is_absent() {
    let mut window = LocalLlmWindow::default();
    let mut host = CreateHost {
        configuration: None,
        fail_load: false,
    };

    assert_eq!(window.form_create(&mut host), Ok(()));

    assert_eq!(window.configuration().model, "llama3.1");
    assert_eq!(window.configuration().embeddings_model, "nomic-embed-text");
    assert_eq!(window.filter_terms(), FILTER_TERMS);
    assert_eq!(window.python_home(), &PathBuf::from("python-home"));
    assert_eq!(
        window.runner_directory(),
        &PathBuf::from("python-home")
            .join("Lib")
            .join("site-packages")
            .join("tpack_t")
            .join("runner")
    );
    assert!(window.setup_complete());
    assert_eq!(window.help_context(), HELP_CONTEXT);
}

#[test]
fn form_create_keeps_loaded_configuration_values() {
    let configuration = LocalLlmConfiguration {
        model: "custom-model".to_owned(),
        embeddings_model: "custom-embeddings".to_owned(),
        flags: 0,
        interface_index: 0,
        voice_index: 0,
    };
    let mut host = CreateHost {
        configuration: Some(configuration.clone()),
        fail_load: false,
    };
    let mut window = LocalLlmWindow::default();

    assert_eq!(window.form_create(&mut host), Ok(()));
    assert_eq!(window.configuration(), &configuration);
}

#[test]
fn form_create_leaves_setup_incomplete_when_settings_loading_fails() {
    let mut host = CreateHost {
        configuration: None,
        fail_load: true,
    };
    let mut window = LocalLlmWindow::default();

    assert_eq!(window.form_create(&mut host), Err("settings unavailable"));
    assert!(!window.setup_complete());
    assert_eq!(window.help_context(), 0);
    assert_eq!(window.filter_terms(), FILTER_TERMS);
}

#[test]
fn aloud_click_is_guarded_and_changes_only_flag_bit_zero() {
    let mut window = LocalLlmWindow::default();
    window.aloud_clicked(true);
    assert!(window.aloud_checked());
    assert_eq!(window.configuration().flags, 0);

    let mut host = CreateHost {
        configuration: Some(LocalLlmConfiguration {
            model: "model".to_owned(),
            embeddings_model: "embeddings".to_owned(),
            flags: 0b1010,
            interface_index: 0,
            voice_index: 0,
        }),
        fail_load: false,
    };
    assert_eq!(window.form_create(&mut host), Ok(()));

    window.aloud_clicked(true);
    assert!(window.aloud_checked());
    assert_eq!(window.configuration().flags, 0b1011);

    window.aloud_clicked(false);
    assert!(!window.aloud_checked());
    assert_eq!(window.configuration().flags, 0b1010);
}

#[test]
fn form_show_closes_after_missing_framework_and_finishes_diagnostics() {
    let mut window = LocalLlmWindow::default();
    let mut host = ShowWorkflow {
        installed: false,
        fail_at: None,
        calls: Vec::new(),
    };

    assert_eq!(
        window.form_show(&mut host),
        Ok(ShowOutcome::ClosedForMissingFramework)
    );
    assert_eq!(
        host.calls,
        vec![
            "prepare-controls",
            "load-samples",
            "detect-gpu",
            "prepare-runtime",
            "detect-framework",
            "missing-and-close",
            "finish",
        ]
    );
}

#[test]
fn form_show_initializes_ready_framework_and_stops_after_host_error() {
    let mut window = LocalLlmWindow::default();
    let mut ready = ShowWorkflow {
        installed: true,
        fail_at: None,
        calls: Vec::new(),
    };
    assert_eq!(window.form_show(&mut ready), Ok(ShowOutcome::Ready));
    assert_eq!(ready.calls.last(), Some(&"finish"));
    assert!(ready.calls.contains(&"initialize-framework"));
    assert!(!ready.calls.contains(&"missing-and-close"));

    let mut failing = ShowWorkflow {
        installed: true,
        fail_at: Some("detect-gpu"),
        calls: Vec::new(),
    };
    assert_eq!(window.form_show(&mut failing), Err("detect-gpu"));
    assert_eq!(
        failing.calls,
        vec!["prepare-controls", "load-samples", "detect-gpu"]
    );
}

#[test]
fn form_close_saves_mode_two_state_and_runs_cleanup_in_order() {
    let mut window = LocalLlmWindow::default();
    window.configuration.interface_index = 2;
    window.close_state_mut().worker_active = true;
    window.close_state_mut().save_requested = true;
    let mut action = CloseAction::Hide;
    let mut host = CloseWorkflow {
        runtime_present: true,
        fail_at: None,
        calls: Vec::new(),
    };

    assert_eq!(window.form_close(&mut action, &mut host), Ok(()));
    assert_eq!(action, CloseAction::Free);
    assert!(window.close_state.shared_runtime_released);
    assert_eq!(
        host.calls,
        vec![
            "stop",
            "save-worker",
            "clear-python-home",
            "release-runtime",
            "cleanup-windows",
            "shutdown-services",
            "persist"
        ]
    );
}

#[test]
fn form_close_skips_save_outside_guard_and_stops_on_error() {
    let mut window = LocalLlmWindow::default();
    window.configuration.interface_index = 1;
    window.close_state_mut().worker_active = true;
    window.close_state_mut().save_requested = true;
    let mut action = CloseAction::Minimize;
    let mut host = CloseWorkflow {
        runtime_present: false,
        fail_at: Some("cleanup-windows"),
        calls: Vec::new(),
    };

    assert_eq!(
        window.form_close(&mut action, &mut host),
        Err("cleanup-windows")
    );
    assert_eq!(action, CloseAction::Minimize);
    assert_eq!(
        host.calls,
        vec![
            "stop",
            "clear-python-home",
            "release-runtime",
            "cleanup-windows"
        ]
    );
}

#[test]
fn form_destroy_clears_global_reference_then_finishes_host_cleanup() {
    let window = LocalLlmWindow::default();
    let mut host = DestroyWorkflow::default();

    window.form_destroy(&mut host);

    assert_eq!(host.calls, vec!["clear-global-form", "finish-destroy"]);
}

#[test]
fn resize_message_is_a_complete_noop() {
    let mut window = LocalLlmWindow::default();
    let mut workflow = OptionsWorkflow::default();

    drop(window.update(Message::Resized, &mut workflow));

    assert_eq!(window, LocalLlmWindow::default());
    assert_eq!(workflow.calls, 0);
}
