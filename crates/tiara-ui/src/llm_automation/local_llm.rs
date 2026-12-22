use std::{
    collections::VecDeque,
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use iced::{
    Subscription, Task,
    keyboard::{Key, key::Named},
};
use rfd::AsyncFileDialog;

pub const FORM_RESOURCE: &str = "LocalLLMForm";
pub const LIBRARY_EVALUATION: &str = "iced supplies typed messages and update tasks. Rust Default, Vec, String, Option, and PathBuf replace native zeroing, owned string-list allocation, optional configuration loading, and path concatenation. Application settings and Python discovery remain narrow host adapters.";
pub const HELP_CONTEXT: u32 = 0x4B4;
pub const DEFAULT_MODEL: &str = "llama3.1";
pub const DEFAULT_EMBEDDINGS_MODEL: &str = "nomic-embed-text";
pub const CHAT_SAVE_DEFAULT_FILE_NAME: &str = "file.txt";
pub const LOG_SAVE_DEFAULT_FILE_NAME: &str = "file.log";
pub const FULL_LOG_FILE_NAME: &str = "log.json";
pub const SHORT_LOG_FILE_NAME: &str = "log_short.json";
pub const PICTURE_BATCH_ROOT: &str = r"c:\Attila\Devel Files\Other\ImportPic Test\";
pub const PICTURE_BATCH_DELAY: Duration = Duration::from_millis(500);
pub const PICTURE_BATCH_POLL_INTERVAL: Duration = Duration::from_millis(25);
pub const FILTER_TERMS: [&str; 4] = [
    "passband",
    "stopband",
    "passband frequency",
    "stopband frequency",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message {
    AloudChanged(bool),
    ModelClicked,
    OptionsSelected,
    Resized,
}

pub trait LocalLlmOptionsWorkflow {
    fn show_options(&mut self);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelManagementMessage {
    Open,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelManagementOutcome {
    ManualDownloadExplained,
    PriorModelKept,
    ModelUpdated,
}

pub trait LocalLlmModelManagementHost {
    type Error;

    /// # Errors
    /// Returns the host message error.
    fn explain_lm_studio_manual_download(&mut self) -> Result<(), Self::Error>;
    /// # Errors
    /// Returns the modal model-management dialog error.
    fn show_model_manager(&mut self, mode: u32) -> Result<(), Self::Error>;
    /// Returns the selected model when the model refresh succeeds.
    ///
    /// # Errors
    /// Returns the host model-refresh error.
    fn refresh_models(&mut self) -> Result<Option<String>, Self::Error>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UserSelectionMessage {
    Selected(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UserKeyPressMessage {
    Pressed(Key),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserKeyPressOutcome {
    Ignored,
    Submitted,
}

pub trait LocalLlmRequestWorkflow {
    type Error;

    /// Starts the shared local-LLM request pipeline for the selected user.
    ///
    /// # Errors
    /// Returns the shared request validation or start error.
    fn process_request(
        &mut self,
        selected_user: &str,
        force_preprocessing: bool,
    ) -> Result<(), Self::Error>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TempCleanupMessage {
    DeleteFiles,
}

pub trait LocalLlmTempCleanupHost {
    type Error;

    fn temporary_directory(&self) -> &Path;
    /// # Errors
    /// Returns the completion-message error.
    fn show_temp_files_deleted(&mut self) -> Result<(), Self::Error>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitMessage {
    Requested,
}

pub trait LocalLlmWindowCloseWorkflow {
    fn request_close(&mut self) -> Task<ExitMessage>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NewChatMessage {
    Requested,
}

pub trait LocalLlmSeedTextHost {
    type Error;

    /// Loads the configured seed-text lines, or returns `None` when no path is
    /// configured.
    ///
    /// # Errors
    /// Returns the configured-path normalization or file-load error.
    fn load_seed_lines(&mut self) -> Result<Option<Vec<String>>, Self::Error>;
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ChatResetState {
    #[default]
    Idle,
    Pending,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopMessage {
    StopRequested,
}

pub trait LocalLlmStopWorkflow {
    type Error;

    /// # Errors
    /// Returns the shared request-stop or marker-file cleanup error.
    fn stop_request(&mut self, full_stop: bool) -> Result<(), Self::Error>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoTestMessage {
    Launch,
}

pub trait LocalLlmAutoTestHost: LocalLlmStopWorkflow {
    type AutoTestWindow;

    fn temporary_directory(&self) -> &Path;
    /// # Errors
    /// Returns the autotest window construction error.
    fn create_autotest_window(&mut self) -> Result<Self::AutoTestWindow, Self::Error>;
    /// # Errors
    /// Returns the application-window storage error.
    fn store_autotest_window(&mut self, window: Self::AutoTestWindow) -> Result<(), Self::Error>;
    /// # Errors
    /// Returns the Iced enable or show error.
    fn enable_and_show_autotest_window(&mut self) -> Result<(), Self::Error>;
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PictureImportOrigin {
    #[default]
    Interactive,
    Batch,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PictureImportSource {
    #[default]
    CurrentCircuit,
    External,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PictureImportMessage {
    CurrentCircuit(PictureImportOrigin),
}

pub trait LocalLlmCurrentPictureWorkflow {
    type Error;

    fn current_document_path(&self) -> PathBuf;
    /// Prepares the current-circuit graph and generated image, then enters the
    /// shared local-LLM request pipeline.
    ///
    /// # Errors
    /// Returns the graph, image, compatibility-message, or request error.
    fn prepare_current_circuit_picture(
        &mut self,
        document_path: &Path,
        origin: PictureImportOrigin,
    ) -> Result<(), Self::Error>;
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExternalPictureSelection {
    pub picture_path: Option<PathBuf>,
    pub netlist_path: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExternalPictureMessage {
    Open,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExternalPictureOutcome {
    Cancelled,
    PictureMissing,
    Requested,
}

pub trait LocalLlmExternalPictureWorkflow {
    type Error;

    /// # Errors
    /// Returns the modal selection error.
    fn select_external_picture(&mut self) -> Result<Option<ExternalPictureSelection>, Self::Error>;
    /// # Errors
    /// Returns the missing-picture message error.
    fn show_missing_picture_error(&mut self) -> Result<(), Self::Error>;
    /// # Errors
    /// Returns the missing-netlist warning error.
    fn show_missing_netlist_warning(&mut self) -> Result<(), Self::Error>;
    /// # Errors
    /// Returns the shared picture preparation or request error.
    fn prepare_external_picture(
        &mut self,
        netlist_path: Option<&Path>,
        picture_path: &Path,
    ) -> Result<(), Self::Error>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum PictureBatchItem {
    CurrentCircuit(PathBuf),
    ExternalPicture { picture: PathBuf, netlist: PathBuf },
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PictureBatchStatus {
    #[default]
    Idle,
    WaitingForRequest,
    DelayUntil(Instant),
    Complete,
}

#[derive(Debug, Default, PartialEq, Eq)]
struct PictureBatchState {
    items: VecDeque<PictureBatchItem>,
    status: PictureBatchStatus,
    stop_requested: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PictureBatchMessage {
    Start,
    Tick(Instant),
}

pub trait LocalLlmPictureBatchHost {
    type Error;

    /// # Errors
    /// Returns the application document-open error.
    fn open_document(&mut self, path: &Path) -> Result<(), Self::Error>;
    /// # Errors
    /// Returns the current-circuit picture-start error.
    fn start_current_picture(&mut self, path: &Path) -> Result<(), Self::Error>;
    /// # Errors
    /// Returns the external-picture start error.
    fn start_external_picture(
        &mut self,
        netlist_path: &Path,
        picture_path: &Path,
    ) -> Result<(), Self::Error>;
    fn picture_request_busy(&self) -> bool;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveMessage {
    SaveAsRequested,
}

pub trait LocalLlmChatSaveWorkflow {
    type Error;

    /// # Errors
    /// Returns the shared save-dialog or text-file output error.
    fn save_chat(&mut self) -> Result<(), Self::Error>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatSaveOutcome {
    Cancelled,
    Saved,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatSaveMessage {
    Completed(Result<ChatSaveOutcome, String>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogSaveOutcome {
    SourceUnavailable,
    Cancelled,
    Saved,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogSaveMessage {
    Completed(Result<LogSaveOutcome, String>),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LocalLlmConfiguration {
    pub model: String,
    pub embeddings_model: String,
    pub flags: u32,
    pub interface_index: i32,
    pub voice_index: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionsApplyOutcome {
    Cancelled,
    Applied,
}

pub trait LocalLlmOptionsHost {
    type Error;

    /// # Errors
    /// Returns the modal dialog error.
    fn edit_options(
        &mut self,
        current: &LocalLlmConfiguration,
    ) -> Result<Option<LocalLlmConfiguration>, Self::Error>;
    fn voice_update_permitted(&mut self) -> bool;
    /// # Errors
    /// Returns the host voice update error.
    fn apply_voice(&mut self, voice_index: i32) -> Result<(), Self::Error>;
    /// # Errors
    /// Returns the framework stop error.
    fn stop_framework_two(&mut self) -> Result<(), Self::Error>;
    /// # Errors
    /// Returns the host close-prompt error.
    fn request_framework_close(&mut self, framework_name: &str) -> Result<(), Self::Error>;
    /// # Errors
    /// Returns the framework preparation error.
    fn prepare_framework_and_models(&mut self) -> Result<String, Self::Error>;
    /// # Errors
    /// Returns the request-state rebuild error.
    fn rebuild_request_state(&mut self) -> Result<(), Self::Error>;
    /// # Errors
    /// Returns the model-display update error.
    fn update_model_display(&mut self) -> Result<(), Self::Error>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseAction {
    None,
    Hide,
    Free,
    Minimize,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CloseState {
    pub worker_active: bool,
    pub save_requested: bool,
    pub shared_runtime_released: bool,
}

pub trait LocalLlmCloseWorkflow {
    type Error;

    /// # Errors
    /// Returns the host worker-stop error.
    fn stop_worker(&mut self) -> Result<(), Self::Error>;
    /// # Errors
    /// Returns the host state-save error.
    fn save_worker_state(&mut self) -> Result<(), Self::Error>;
    /// # Errors
    /// Returns the host environment update error.
    fn clear_python_home(&mut self) -> Result<(), Self::Error>;
    /// # Errors
    /// Returns the host runtime-release error.
    fn release_shared_runtime_if_present(&mut self) -> Result<bool, Self::Error>;
    /// # Errors
    /// Returns the host window cleanup error.
    fn clean_up_windows(&mut self) -> Result<(), Self::Error>;
    /// # Errors
    /// Returns the host service-shutdown error.
    fn shut_down_services(&mut self) -> Result<(), Self::Error>;
    /// # Errors
    /// Returns the host configuration persistence error.
    fn persist_configuration(&mut self) -> Result<(), Self::Error>;
}

pub trait LocalLlmDestroyWorkflow {
    fn clear_global_form_reference(&mut self);
    fn finish_destroy(&mut self);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimerMessage {
    Tick,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimerFlow {
    Continue,
    FinishTick,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimerTickOutcome {
    SkippedReentrant,
    FinishedEarly,
    Completed,
}

pub trait LocalLlmTimerWorkflow {
    type Error;

    /// Deletes and reports the Python error marker when it exists.
    ///
    /// # Errors
    /// Returns the host file or message error.
    fn inspect_python_error_marker(&mut self) -> Result<(), Self::Error>;
    /// Polls the selected framework and its incremental log.
    ///
    /// # Errors
    /// Returns the host framework or log error.
    fn poll_framework_and_log(&mut self) -> Result<TimerFlow, Self::Error>;
    /// Advances the recovered timeout and retry state.
    ///
    /// # Errors
    /// Returns the host timeout-recovery error.
    fn handle_timeout_state(&mut self) -> Result<TimerFlow, Self::Error>;
    /// Refreshes the optional progress message window.
    ///
    /// # Errors
    /// Returns the host message-window error.
    fn update_progress_window(&mut self) -> Result<(), Self::Error>;
    /// Consumes and normalizes the current answer file when it is ready.
    ///
    /// # Errors
    /// Returns the host answer parsing or editor update error.
    fn consume_answer_file(&mut self) -> Result<TimerFlow, Self::Error>;
    /// Processes completion timing, structured answers, and follow-up state.
    ///
    /// # Errors
    /// Returns the host completion or follow-up error.
    fn consume_completion_marker(&mut self) -> Result<(), Self::Error>;
    /// Performs the recovered final timer housekeeping.
    ///
    /// # Errors
    /// Returns the host housekeeping error.
    fn finish_timer_tick(&mut self) -> Result<(), Self::Error>;
}

pub trait LocalLlmCreateHost {
    type Error;

    /// Returns the active Python installation directory.
    ///
    /// # Errors
    ///
    /// Returns the host discovery error when the directory is unavailable.
    fn python_home(&mut self) -> Result<PathBuf, Self::Error>;

    /// Loads the optional persisted local-LLM configuration.
    ///
    /// # Errors
    ///
    /// Returns the host settings error when configuration cannot be read.
    fn load_configuration(&mut self) -> Result<Option<LocalLlmConfiguration>, Self::Error>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShowOutcome {
    ClosedForMissingFramework,
    Ready,
}

pub trait LocalLlmShowWorkflow {
    type Error;

    /// # Errors
    /// Returns the host control-preparation error.
    fn prepare_controls_and_diagnostics(&mut self) -> Result<(), Self::Error>;
    /// # Errors
    /// Returns the host sample-question loading error.
    fn load_sample_questions_if_present(&mut self) -> Result<(), Self::Error>;
    /// # Errors
    /// Returns the host GPU detection error.
    fn detect_and_apply_gpu(&mut self) -> Result<(), Self::Error>;
    /// # Errors
    /// Returns the host runtime preparation error.
    fn prepare_runtime_endpoints(&mut self) -> Result<(), Self::Error>;
    /// # Errors
    /// Returns the host framework detection error.
    fn framework_is_installed(&mut self) -> Result<bool, Self::Error>;
    /// # Errors
    /// Returns the host warning or close error.
    fn show_missing_environment_and_close(&mut self) -> Result<(), Self::Error>;
    /// # Errors
    /// Returns the host installed-framework initialization error.
    fn initialize_installed_framework(&mut self) -> Result<(), Self::Error>;
    /// # Errors
    /// Returns the host final diagnostic error.
    fn finish_show(&mut self) -> Result<(), Self::Error>;
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct LocalLlmWindow {
    configuration: LocalLlmConfiguration,
    selected_user: String,
    user_entries: Vec<String>,
    chat_lines: Vec<String>,
    chat_reset_state: ChatResetState,
    picture_import_origin: PictureImportOrigin,
    picture_import_source: PictureImportSource,
    picture_document_path: PathBuf,
    picture_batch: PictureBatchState,
    filter_terms: Vec<String>,
    python_home: PathBuf,
    runner_directory: PathBuf,
    close_state: CloseState,
    aloud_checked: bool,
    setup_complete: bool,
    timer_in_progress: bool,
    help_context: u32,
}

impl LocalLlmWindow {
    /// Implements Ghidra function `FUN_01a5bd40` at `0x01A5BD40`.
    ///
    /// The developer batch uses the recovered hard-coded root and queues all
    /// non-directory TSC documents before `Ext` PNG pictures. Iced timer ticks
    /// replace the recovered message-pump loops. Each request must become idle
    /// and remain separated from the next item by 500 ms. The stop request is
    /// honored after the current request and delay. External PNG files use a
    /// sibling `.cir` path.
    ///
    /// # Errors
    ///
    /// Returns the first document-open or picture-start error.
    pub fn start_picture_batch<H>(&mut self, host: &mut H) -> Result<(), H::Error>
    where
        H: LocalLlmPictureBatchHost,
    {
        self.start_picture_batch_from(Path::new(PICTURE_BATCH_ROOT), host)
    }

    fn start_picture_batch_from<H>(&mut self, root: &Path, host: &mut H) -> Result<(), H::Error>
    where
        H: LocalLlmPictureBatchHost,
    {
        self.picture_batch = PictureBatchState {
            items: collect_picture_batch_items(root),
            status: PictureBatchStatus::Idle,
            stop_requested: false,
        };
        self.start_next_picture_batch_item(host)
    }

    /// Applies an Iced start or timer message for the picture batch.
    ///
    /// # Errors
    ///
    /// Returns the first document-open or picture-start error.
    pub fn update_picture_batch<H>(
        &mut self,
        message: PictureBatchMessage,
        host: &mut H,
    ) -> Result<Task<PictureBatchMessage>, H::Error>
    where
        H: LocalLlmPictureBatchHost,
    {
        match message {
            PictureBatchMessage::Start => self.start_picture_batch(host)?,
            PictureBatchMessage::Tick(now) => self.tick_picture_batch(now, host)?,
        }
        Ok(Task::none())
    }

    /// Returns the timer subscription needed while a batch waits for a request
    /// or for the recovered 500 ms separation delay.
    pub fn picture_batch_subscription(&self) -> Subscription<PictureBatchMessage> {
        match self.picture_batch.status {
            PictureBatchStatus::WaitingForRequest | PictureBatchStatus::DelayUntil(_) => {
                iced::time::every(PICTURE_BATCH_POLL_INTERVAL).map(PictureBatchMessage::Tick)
            }
            PictureBatchStatus::Idle | PictureBatchStatus::Complete => Subscription::none(),
        }
    }

    /// Requests that the active batch stop after its current item and delay.
    pub const fn request_picture_batch_stop(&mut self) {
        self.picture_batch.stop_requested = true;
    }

    #[must_use]
    pub const fn picture_batch_status(&self) -> PictureBatchStatus {
        self.picture_batch.status
    }

    #[must_use]
    pub fn remaining_picture_batch_items(&self) -> usize {
        self.picture_batch.items.len()
    }

    fn tick_picture_batch<H>(&mut self, now: Instant, host: &mut H) -> Result<(), H::Error>
    where
        H: LocalLlmPictureBatchHost,
    {
        match self.picture_batch.status {
            PictureBatchStatus::WaitingForRequest => {
                if !host.picture_request_busy() {
                    self.picture_batch.status =
                        PictureBatchStatus::DelayUntil(now + PICTURE_BATCH_DELAY);
                }
            }
            PictureBatchStatus::DelayUntil(deadline) if now >= deadline => {
                self.start_next_picture_batch_item(host)?;
            }
            PictureBatchStatus::Idle
            | PictureBatchStatus::DelayUntil(_)
            | PictureBatchStatus::Complete => {}
        }
        Ok(())
    }

    fn start_next_picture_batch_item<H>(&mut self, host: &mut H) -> Result<(), H::Error>
    where
        H: LocalLlmPictureBatchHost,
    {
        if self.picture_batch.stop_requested {
            self.picture_batch.items.clear();
            self.picture_batch.status = PictureBatchStatus::Complete;
            return Ok(());
        }
        let Some(item) = self.picture_batch.items.pop_front() else {
            self.picture_batch.status = PictureBatchStatus::Complete;
            return Ok(());
        };
        match item {
            PictureBatchItem::CurrentCircuit(path) => {
                self.picture_import_origin = PictureImportOrigin::Batch;
                self.picture_import_source = PictureImportSource::CurrentCircuit;
                self.picture_document_path.clone_from(&path);
                host.open_document(&path)?;
                host.start_current_picture(&path)?;
            }
            PictureBatchItem::ExternalPicture { picture, netlist } => {
                self.picture_import_origin = PictureImportOrigin::Batch;
                self.picture_import_source = PictureImportSource::External;
                self.picture_document_path.clone_from(&picture);
                host.start_external_picture(&netlist, &picture)?;
            }
        }
        self.picture_batch.status = PictureBatchStatus::WaitingForRequest;
        Ok(())
    }

    /// Applies the typed Iced external-picture import command.
    ///
    /// # Errors
    ///
    /// Returns the first dialog, message, or picture-workflow error.
    pub fn update_external_picture<H>(
        &mut self,
        message: ExternalPictureMessage,
        host: &mut H,
    ) -> Result<(Task<ExternalPictureMessage>, ExternalPictureOutcome), H::Error>
    where
        H: LocalLlmExternalPictureWorkflow,
    {
        let outcome = match message {
            ExternalPictureMessage::Open => self.import_external_picture(host)?,
        };
        Ok((Task::none(), outcome))
    }

    /// Implements Ghidra function `FUN_01a5bb80` at `0x01A5BB80`.
    ///
    /// Modal cancellation changes no state. An accepted selection without a
    /// picture reports an error and stops. A missing netlist reports a warning
    /// but continues. A valid picture then enables external mode, stores the
    /// picture path, and enters the shared picture workflow with the optional
    /// netlist.
    ///
    /// # Errors
    ///
    /// Returns the first host error. State changes occur only after selection
    /// validation and remain applied if shared picture preparation fails.
    pub fn import_external_picture<H>(
        &mut self,
        host: &mut H,
    ) -> Result<ExternalPictureOutcome, H::Error>
    where
        H: LocalLlmExternalPictureWorkflow,
    {
        let Some(selection) = host.select_external_picture()? else {
            return Ok(ExternalPictureOutcome::Cancelled);
        };
        let Some(picture_path) = selection.picture_path else {
            host.show_missing_picture_error()?;
            return Ok(ExternalPictureOutcome::PictureMissing);
        };
        if selection.netlist_path.is_none() {
            host.show_missing_netlist_warning()?;
        }
        self.picture_import_source = PictureImportSource::External;
        self.picture_document_path.clone_from(&picture_path);
        host.prepare_external_picture(selection.netlist_path.as_deref(), &picture_path)?;
        Ok(ExternalPictureOutcome::Requested)
    }

    /// Applies the typed Iced current-circuit picture command.
    ///
    /// # Errors
    ///
    /// Returns the shared picture-request workflow error.
    pub fn update_current_picture<H>(
        &mut self,
        message: PictureImportMessage,
        host: &mut H,
    ) -> Result<Task<PictureImportMessage>, H::Error>
    where
        H: LocalLlmCurrentPictureWorkflow,
    {
        match message {
            PictureImportMessage::CurrentCircuit(origin) => {
                self.import_current_circuit_picture(origin, host)?;
            }
        }
        Ok(Task::none())
    }

    /// Implements Ghidra function `FUN_01a5bad0` at `0x01A5BAD0`.
    ///
    /// The command records interactive or batch origin, clears external-picture
    /// mode, copies the current application document path, and invokes the
    /// shared current-circuit picture workflow without an external netlist or
    /// picture. That workflow owns graph preparation, `circuit.jpg`
    /// generation, compatibility messages, and request startup.
    ///
    /// # Errors
    ///
    /// Returns the shared picture-request workflow error. The source, origin,
    /// and copied document path remain applied.
    pub fn import_current_circuit_picture<H>(
        &mut self,
        origin: PictureImportOrigin,
        host: &mut H,
    ) -> Result<(), H::Error>
    where
        H: LocalLlmCurrentPictureWorkflow,
    {
        self.picture_import_origin = origin;
        self.picture_import_source = PictureImportSource::CurrentCircuit;
        self.picture_document_path = host.current_document_path();
        host.prepare_current_circuit_picture(&self.picture_document_path, origin)
    }

    #[must_use]
    pub const fn picture_import_origin(&self) -> PictureImportOrigin {
        self.picture_import_origin
    }

    #[must_use]
    pub const fn picture_import_source(&self) -> PictureImportSource {
        self.picture_import_source
    }

    #[must_use]
    pub fn picture_document_path(&self) -> &Path {
        self.picture_document_path.as_path()
    }

    /// Applies the typed Iced autotest launch command.
    ///
    /// # Errors
    ///
    /// Returns the first stop or autotest-window lifecycle error.
    pub fn update_autotest<H>(
        &mut self,
        message: AutoTestMessage,
        host: &mut H,
    ) -> Result<Task<AutoTestMessage>, H::Error>
    where
        H: LocalLlmAutoTestHost,
    {
        match message {
            AutoTestMessage::Launch => self.autotest_clicked(host)?,
        }
        Ok(Task::none())
    }

    /// Implements Ghidra function `FUN_01a58f90` at `0x01A58F90`.
    ///
    /// The launch first runs the full stop path. It then removes
    /// `log_short.json` and `log.json` when present and ignores delete results.
    /// Finally, it creates the recovered autotest window, stores application
    /// ownership, and enables and shows the stored Iced window in that order.
    ///
    /// # Errors
    ///
    /// Returns the first stop, construction, storage, enable, or show error.
    /// Later steps do not run after an error.
    pub fn autotest_clicked<H>(&self, host: &mut H) -> Result<(), H::Error>
    where
        H: LocalLlmAutoTestHost,
    {
        host.stop_request(true)?;
        let temporary_directory = host.temporary_directory().to_owned();
        for file_name in [SHORT_LOG_FILE_NAME, FULL_LOG_FILE_NAME] {
            let path = temporary_directory.join(file_name);
            if path.exists() {
                drop(fs::remove_file(path));
            }
        }
        let window = host.create_autotest_window()?;
        host.store_autotest_window(window)?;
        host.enable_and_show_autotest_window()
    }

    /// Implements Ghidra function `FUN_01a54d10` at `0x01A54D10`.
    ///
    /// This is the `log_short.json` counterpart of full-log export. It uses
    /// the same Iced, rfd, UTF-8 load, cancellation, and destination-write
    /// pipeline. Only the internal source file differs.
    pub fn save_short_log_clicked(&self, log_directory: &Path) -> Task<LogSaveMessage> {
        Task::perform(
            select_and_save_log(log_directory.join(SHORT_LOG_FILE_NAME)),
            LogSaveMessage::Completed,
        )
    }

    /// Implements Ghidra function `FUN_01a54ae0` at `0x01A54AE0`.
    ///
    /// The Iced task loads `log.json` before `rfd::AsyncFileDialog` is opened.
    /// An absent or unreadable UTF-8 source stops without a dialog. The dialog
    /// uses the recovered LOG filter and `file.log` proposal. Cancellation is
    /// a no-op; acceptance writes the loaded text as UTF-8.
    pub fn save_full_log_clicked(&self, log_directory: &Path) -> Task<LogSaveMessage> {
        Task::perform(
            select_and_save_log(log_directory.join(FULL_LOG_FILE_NAME)),
            LogSaveMessage::Completed,
        )
    }

    /// Implements Ghidra function `FUN_01a54930` at `0x01A54930`.
    ///
    /// `rfd::AsyncFileDialog` supplies the maintained native save dialog with
    /// the recovered TXT filter and `file.txt` proposal. Cancellation does not
    /// write. Acceptance saves the complete chat as UTF-8 through an Iced task,
    /// including an accepted empty chat.
    pub fn save_chat_clicked(&self) -> Task<ChatSaveMessage> {
        Task::perform(
            select_and_save_chat(self.chat_text()),
            ChatSaveMessage::Completed,
        )
    }

    #[must_use]
    pub fn chat_text(&self) -> String {
        if self.chat_lines.is_empty() {
            String::new()
        } else {
            let mut text = self.chat_lines.join("\r\n");
            text.push_str("\r\n");
            text
        }
    }

    /// Applies the typed Iced New Chat command.
    ///
    /// # Errors
    ///
    /// Returns the seed-text loading error.
    pub fn update_new_chat<H>(
        &mut self,
        message: NewChatMessage,
        host: &mut H,
    ) -> Result<Task<NewChatMessage>, H::Error>
    where
        H: LocalLlmSeedTextHost,
    {
        match message {
            NewChatMessage::Requested => self.new_chat_clicked(host)?,
        }
        Ok(Task::none())
    }

    /// Implements Ghidra function `FUN_01a53180` at `0x01A53180`.
    ///
    /// A new chat sets the recovered reset state and clears all current chat
    /// lines before it loads optional configured seed text. With no configured
    /// path, the chat stays empty. Loaded text is preceded by `Assistant:` and
    /// followed by one blank line.
    ///
    /// # Errors
    ///
    /// Returns the host path or file-load error. The reset state and earlier
    /// chat clear are not rolled back.
    pub fn new_chat_clicked<H>(&mut self, host: &mut H) -> Result<(), H::Error>
    where
        H: LocalLlmSeedTextHost,
    {
        self.chat_reset_state = ChatResetState::Pending;
        self.chat_lines.clear();
        let Some(seed_lines) = host.load_seed_lines()? else {
            return Ok(());
        };
        self.chat_lines.push("Assistant:".to_owned());
        self.chat_lines.extend(seed_lines);
        self.chat_lines.push(String::new());
        Ok(())
    }

    #[must_use]
    pub fn chat_lines(&self) -> &[String] {
        &self.chat_lines
    }

    #[must_use]
    pub const fn chat_reset_pending(&self) -> bool {
        matches!(self.chat_reset_state, ChatResetState::Pending)
    }

    /// Implements Ghidra function `FUN_01a53170` at `0x01A53170`.
    ///
    /// The Exit menu delegates to the shared Iced close coordinator. That
    /// coordinator retains ownership of close-query vetoes, close actions,
    /// cleanup, and the final native window-close task. This wrapper does not
    /// force release or set a modal result.
    pub fn exit_clicked(&self, host: &mut impl LocalLlmWindowCloseWorkflow) -> Task<ExitMessage> {
        host.request_close()
    }

    /// Applies the typed Iced temporary-file cleanup command.
    ///
    /// # Errors
    ///
    /// Returns the host completion-message error.
    pub fn update_temp_cleanup<H>(
        &mut self,
        message: TempCleanupMessage,
        host: &mut H,
    ) -> Result<Task<TempCleanupMessage>, H::Error>
    where
        H: LocalLlmTempCleanupHost,
    {
        match message {
            TempCleanupMessage::DeleteFiles => self.delete_temp_files_clicked(host)?,
        }
        Ok(Task::none())
    }

    /// Implements Ghidra function `FUN_01a530e0` at `0x01A530E0`.
    ///
    /// The standard library enumerates one temporary-directory level and
    /// attempts to remove each entry as a file. Enumeration-entry and delete
    /// errors are ignored, and subdirectories are not removed recursively.
    /// The completion message is shown after every cleanup attempt, including
    /// an unreadable or empty directory.
    ///
    /// # Errors
    ///
    /// Returns the host completion-message error.
    pub fn delete_temp_files_clicked<H>(&self, host: &mut H) -> Result<(), H::Error>
    where
        H: LocalLlmTempCleanupHost,
    {
        delete_temp_files(host.temporary_directory());
        host.show_temp_files_deleted()
    }

    /// Applies the typed Iced keypress event for the user combo.
    ///
    /// # Errors
    ///
    /// Returns the shared request-pipeline error.
    pub fn update_user_key_press<H>(
        &mut self,
        message: UserKeyPressMessage,
        host: &mut H,
    ) -> Result<(Task<UserKeyPressMessage>, UserKeyPressOutcome), H::Error>
    where
        H: LocalLlmRequestWorkflow,
    {
        let outcome = match message {
            UserKeyPressMessage::Pressed(key) => self.user_key_pressed(&key, host)?,
        };
        Ok((Task::none(), outcome))
    }

    /// Implements Ghidra function `FUN_01a53000` at `0x01A53000`.
    ///
    /// Non-Enter keys are unchanged. Enter adds the current user text when it
    /// is absent, invokes the shared request pipeline with forced
    /// preprocessing, and reports the key as submitted so the Iced event is
    /// consumed. Existing entries keep their position and are not duplicated.
    ///
    /// # Errors
    ///
    /// Returns the shared request-pipeline error. A newly added user remains
    /// in the list when that later operation fails.
    pub fn user_key_pressed<H>(
        &mut self,
        key: &Key,
        host: &mut H,
    ) -> Result<UserKeyPressOutcome, H::Error>
    where
        H: LocalLlmRequestWorkflow,
    {
        if !matches!(key, Key::Named(Named::Enter)) {
            return Ok(UserKeyPressOutcome::Ignored);
        }

        if !self
            .user_entries
            .iter()
            .any(|entry| entry == &self.selected_user)
        {
            self.user_entries.push(self.selected_user.clone());
        }
        host.process_request(&self.selected_user, true)?;
        Ok(UserKeyPressOutcome::Submitted)
    }

    #[must_use]
    pub fn user_entries(&self) -> &[String] {
        &self.user_entries
    }

    /// Applies the typed Iced user-selection event.
    ///
    /// # Errors
    ///
    /// Returns the shared request-pipeline error.
    pub fn update_user_selection<H>(
        &mut self,
        message: UserSelectionMessage,
        host: &mut H,
    ) -> Result<Task<UserSelectionMessage>, H::Error>
    where
        H: LocalLlmRequestWorkflow,
    {
        match message {
            UserSelectionMessage::Selected(selected_user) => {
                self.user_selected(selected_user, host)?;
            }
        }
        Ok(Task::none())
    }

    /// Implements Ghidra function `FUN_01a52f60` at `0x01A52F60`.
    ///
    /// Iced supplies the selected combo value directly, replacing the VCL
    /// index and item-list lookup. The value becomes the displayed selection
    /// before the shared request pipeline starts with forced preprocessing.
    ///
    /// # Errors
    ///
    /// Returns the shared request-pipeline error. The selected value remains
    /// applied when that later operation fails.
    pub fn user_selected<H>(&mut self, selected_user: String, host: &mut H) -> Result<(), H::Error>
    where
        H: LocalLlmRequestWorkflow,
    {
        self.selected_user = selected_user;
        host.process_request(&self.selected_user, true)
    }

    #[must_use]
    pub fn selected_user(&self) -> &str {
        &self.selected_user
    }

    /// Applies the typed Iced model-management command.
    ///
    /// # Errors
    ///
    /// Returns the first model-management host error.
    pub fn update_model_management<H>(
        &mut self,
        message: ModelManagementMessage,
        host: &mut H,
    ) -> Result<(Task<ModelManagementMessage>, ModelManagementOutcome), H::Error>
    where
        H: LocalLlmModelManagementHost,
    {
        let outcome = match message {
            ModelManagementMessage::Open => self.model_downloader_clicked(host)?,
        };
        Ok((Task::none(), outcome))
    }

    /// Implements Ghidra function `FUN_01a47b10` at `0x01A47B10`.
    ///
    /// LM Studio owns its downloads, so that interface only receives manual
    /// download guidance. Other interfaces open the modal model manager in
    /// mode `4` and refresh models after the dialog closes, independent of its
    /// modal result. A successful refresh replaces the configured model. A
    /// refresh with no selection keeps the prior model.
    ///
    /// # Errors
    ///
    /// Returns the first host message, dialog, or refresh error. Later steps
    /// do not run after an error.
    pub fn model_downloader_clicked<H>(
        &mut self,
        host: &mut H,
    ) -> Result<ModelManagementOutcome, H::Error>
    where
        H: LocalLlmModelManagementHost,
    {
        if self.configuration.interface_index == 1 {
            host.explain_lm_studio_manual_download()?;
            return Ok(ModelManagementOutcome::ManualDownloadExplained);
        }

        host.show_model_manager(4)?;
        let Some(selected_model) = host.refresh_models()? else {
            return Ok(ModelManagementOutcome::PriorModelKept);
        };
        self.configuration.model = selected_model;
        Ok(ModelManagementOutcome::ModelUpdated)
    }

    /// Applies the iced timer message and returns the observable tick outcome.
    ///
    /// # Errors
    ///
    /// Returns the first timer-workflow error.
    pub fn update_timer<H>(
        &mut self,
        message: TimerMessage,
        host: &mut H,
    ) -> Result<(Task<TimerMessage>, TimerTickOutcome), H::Error>
    where
        H: LocalLlmTimerWorkflow,
    {
        let outcome = match message {
            TimerMessage::Tick => self.timer_tick(host)?,
        };
        Ok((Task::none(), outcome))
    }

    /// Implements Ghidra function `FUN_01a45e10` at `0x01A45E10`.
    ///
    /// The timer rejects reentrant calls, then processes the Python error
    /// marker, framework and log polling, timeout recovery, progress window,
    /// answer file, completion marker, structured-answer state, and follow-up
    /// housekeeping in recovered order. Normal and deliberate early exits
    /// clear the guard. A host error escapes without clearing it, matching the
    /// recovered absence of a local exception handler.
    ///
    /// # Errors
    ///
    /// Returns the first host phase error and does not execute later phases.
    pub fn timer_tick<H>(&mut self, host: &mut H) -> Result<TimerTickOutcome, H::Error>
    where
        H: LocalLlmTimerWorkflow,
    {
        if self.timer_in_progress {
            return Ok(TimerTickOutcome::SkippedReentrant);
        }
        self.timer_in_progress = true;
        host.inspect_python_error_marker()?;
        if host.poll_framework_and_log()? == TimerFlow::FinishTick {
            self.timer_in_progress = false;
            return Ok(TimerTickOutcome::FinishedEarly);
        }
        if host.handle_timeout_state()? == TimerFlow::FinishTick {
            self.timer_in_progress = false;
            return Ok(TimerTickOutcome::FinishedEarly);
        }
        host.update_progress_window()?;
        if host.consume_answer_file()? == TimerFlow::FinishTick {
            self.timer_in_progress = false;
            return Ok(TimerTickOutcome::FinishedEarly);
        }
        host.consume_completion_marker()?;
        host.finish_timer_tick()?;
        self.timer_in_progress = false;
        Ok(TimerTickOutcome::Completed)
    }

    #[must_use]
    pub const fn timer_in_progress(&self) -> bool {
        self.timer_in_progress
    }

    /// Applies the typed iced Save As command through the shared exporter.
    ///
    /// # Errors
    ///
    /// Returns the shared dialog or file output error.
    pub fn update_save<H>(
        &mut self,
        message: SaveMessage,
        host: &mut H,
    ) -> Result<Task<SaveMessage>, H::Error>
    where
        H: LocalLlmChatSaveWorkflow,
    {
        match message {
            SaveMessage::SaveAsRequested => self.save_as_clicked(host)?,
        }
        Ok(Task::none())
    }

    /// Implements Ghidra function `FUN_01a43120` at `0x01A43120`.
    ///
    /// The File > Save As command delegates directly to the shared chat text
    /// exporter. The wrapper adds no dialog, cancellation, or file branch.
    ///
    /// # Errors
    ///
    /// Returns the shared dialog or text-file output error.
    pub fn save_as_clicked<H>(&mut self, host: &mut H) -> Result<(), H::Error>
    where
        H: LocalLlmChatSaveWorkflow,
    {
        host.save_chat()
    }

    /// Applies the typed iced stop command through the shared stop workflow.
    ///
    /// # Errors
    ///
    /// Returns the shared stop error.
    pub fn update_stop<H>(
        &mut self,
        message: StopMessage,
        host: &mut H,
    ) -> Result<Task<StopMessage>, H::Error>
    where
        H: LocalLlmStopWorkflow,
    {
        match message {
            StopMessage::StopRequested => self.stop_clicked(host)?,
        }
        Ok(Task::none())
    }

    /// Implements Ghidra function `FUN_01a43000` at `0x01A43000`.
    ///
    /// The Stop button delegates to the shared request stop with full cleanup
    /// enabled. The wrapper adds no worker-state branch or file decision.
    ///
    /// # Errors
    ///
    /// Returns the shared stop or marker-file cleanup error.
    pub fn stop_clicked<H>(&mut self, host: &mut H) -> Result<(), H::Error>
    where
        H: LocalLlmStopWorkflow,
    {
        host.stop_request(true)
    }

    pub fn update(
        &mut self,
        message: Message,
        options: &mut impl LocalLlmOptionsWorkflow,
    ) -> Task<Message> {
        match message {
            Message::OptionsSelected => self.options_menu_clicked(options),
            Message::AloudChanged(checked) => self.aloud_clicked(checked),
            Message::ModelClicked => self.model_clicked(options),
            Message::Resized => self.form_resize(),
        }
        Task::none()
    }

    /// Implements Ghidra function `FUN_01a40130` at `0x01A40130`.
    ///
    /// The File > Options command delegates directly to the shared local-LLM
    /// options transaction. The wrapper adds no sender branch, setting change,
    /// cancellation rule, refresh operation, or error handling of its own.
    pub fn options_menu_clicked(&self, options: &mut impl LocalLlmOptionsWorkflow) {
        options.show_options();
    }

    /// Implements Ghidra function `FUN_01a42420` at `0x01A42420`.
    ///
    /// Clicking the model field delegates directly to the same local-LLM
    /// options transaction as the menu command. It does not read or edit the
    /// model text and adds no sender-dependent behavior.
    pub fn model_clicked(&self, options: &mut impl LocalLlmOptionsWorkflow) {
        options.show_options();
    }

    /// Implements Ghidra function `FUN_01a42840` at `0x01A42840`.
    ///
    /// The current configuration is staged in a modal edit. Cancellation is a
    /// complete no-op. Acceptance applies a permitted voice change and commits
    /// the edit. A framework change stops framework 2 or requests closure of
    /// another old framework before model preparation. Every accepted edit
    /// rebuilds request state and refreshes the displayed model.
    ///
    /// # Errors
    ///
    /// Returns the first modal or host-operation error. Changes completed after
    /// acceptance remain applied.
    pub fn options_button_clicked<H>(
        &mut self,
        host: &mut H,
    ) -> Result<OptionsApplyOutcome, H::Error>
    where
        H: LocalLlmOptionsHost,
    {
        let Some(edited) = host.edit_options(&self.configuration)? else {
            return Ok(OptionsApplyOutcome::Cancelled);
        };
        let old_interface = self.configuration.interface_index;
        if self.configuration.voice_index != edited.voice_index && host.voice_update_permitted() {
            host.apply_voice(edited.voice_index)?;
        }
        self.configuration = edited;
        if old_interface != self.configuration.interface_index {
            if old_interface == 2 {
                host.stop_framework_two()?;
            } else {
                host.request_framework_close(framework_name(old_interface))?;
            }
            self.configuration.model = host.prepare_framework_and_models()?;
        }
        host.rebuild_request_state()?;
        host.update_model_display()?;
        Ok(OptionsApplyOutcome::Applied)
    }

    /// Implements Ghidra function `FUN_01a40470` at `0x01A40470`.
    ///
    /// Form creation resets owned runtime state, discovers the Python home,
    /// builds the `tpack_t` runner directory, prepares the fixed filter terms,
    /// and loads persisted model settings. Missing settings select the two
    /// recovered model defaults. Setup becomes complete only after all host
    /// reads succeed, and the help context is then set to `0x4B4`.
    ///
    /// # Errors
    ///
    /// Returns the host Python-discovery or settings error. Setup remains
    /// incomplete when an error escapes.
    pub fn form_create<H>(&mut self, host: &mut H) -> Result<(), H::Error>
    where
        H: LocalLlmCreateHost,
    {
        *self = Self::default();
        self.python_home = host.python_home()?;
        self.runner_directory = self
            .python_home
            .join("Lib")
            .join("site-packages")
            .join("tpack_t")
            .join("runner");
        self.filter_terms = FILTER_TERMS.iter().map(ToString::to_string).collect();
        self.configuration = host
            .load_configuration()?
            .unwrap_or_else(|| LocalLlmConfiguration {
                model: DEFAULT_MODEL.to_owned(),
                embeddings_model: DEFAULT_EMBEDDINGS_MODEL.to_owned(),
                flags: 0,
                interface_index: 0,
                voice_index: 0,
            });
        self.setup_complete = true;
        self.help_context = HELP_CONTEXT;
        Ok(())
    }

    #[must_use]
    pub const fn configuration(&self) -> &LocalLlmConfiguration {
        &self.configuration
    }

    #[must_use]
    pub fn filter_terms(&self) -> &[String] {
        &self.filter_terms
    }

    #[must_use]
    pub const fn python_home(&self) -> &PathBuf {
        &self.python_home
    }

    #[must_use]
    pub const fn runner_directory(&self) -> &PathBuf {
        &self.runner_directory
    }

    #[must_use]
    pub const fn setup_complete(&self) -> bool {
        self.setup_complete
    }

    #[must_use]
    pub const fn help_context(&self) -> u32 {
        self.help_context
    }

    /// Implements Ghidra function `FUN_01a40a90` at `0x01A40A90`.
    ///
    /// The checkbox state is retained for iced rendering. While setup is not
    /// complete, settings are unchanged. After setup, only aloud-mode bit 0 is
    /// set or cleared and every other configuration flag is preserved.
    pub const fn aloud_clicked(&mut self, checked: bool) {
        self.aloud_checked = checked;
        if self.setup_complete {
            if checked {
                self.configuration.flags |= 1;
            } else {
                self.configuration.flags &= !1;
            }
        }
    }

    #[must_use]
    pub const fn aloud_checked(&self) -> bool {
        self.aloud_checked
    }

    /// Implements Ghidra function `FUN_01a40c10` at `0x01A40C10`.
    ///
    /// The show event prepares controls, optional sample questions, GPU state,
    /// and runtime endpoints before it checks the selected local framework. A
    /// missing framework shows the host warning and closes the form. An
    /// installed framework runs model, log, prompt, geometry, and editor
    /// initialization. Both normal branches write the final show diagnostic.
    /// Application-owned file, process, platform, and framework operations
    /// stay in the typed host workflow.
    ///
    /// # Errors
    ///
    /// Returns the first host workflow error and does not run later steps.
    pub fn form_show<H>(&mut self, host: &mut H) -> Result<ShowOutcome, H::Error>
    where
        H: LocalLlmShowWorkflow,
    {
        host.prepare_controls_and_diagnostics()?;
        host.load_sample_questions_if_present()?;
        host.detect_and_apply_gpu()?;
        host.prepare_runtime_endpoints()?;
        let outcome = if host.framework_is_installed()? {
            host.initialize_installed_framework()?;
            ShowOutcome::Ready
        } else {
            host.show_missing_environment_and_close()?;
            ShowOutcome::ClosedForMissingFramework
        };
        host.finish_show()?;
        Ok(outcome)
    }

    /// Implements Ghidra function `FUN_01a41ff0` at `0x01A41FF0`.
    ///
    /// Closing stops active work, conditionally saves worker state for local
    /// interface mode 2, clears `PYTHONHOME`, releases a shared runtime when it
    /// exists, cleans up windows and services, persists settings, and selects
    /// the owned-window release action.
    ///
    /// # Errors
    ///
    /// Returns the first host cleanup error. Later cleanup and the free action
    /// are not applied after that error.
    pub fn form_close<H>(&mut self, action: &mut CloseAction, host: &mut H) -> Result<(), H::Error>
    where
        H: LocalLlmCloseWorkflow,
    {
        host.stop_worker()?;
        if self.close_state.worker_active
            && self.configuration.interface_index == 2
            && self.close_state.save_requested
        {
            host.save_worker_state()?;
        }
        host.clear_python_home()?;
        self.close_state.shared_runtime_released = host.release_shared_runtime_if_present()?;
        host.clean_up_windows()?;
        host.shut_down_services()?;
        host.persist_configuration()?;
        *action = CloseAction::Free;
        Ok(())
    }

    pub const fn close_state_mut(&mut self) -> &mut CloseState {
        &mut self.close_state
    }

    /// Implements Ghidra function `FUN_01a420d0` at `0x01A420D0`.
    ///
    /// Consuming the window releases every owned collection, configuration,
    /// path, and runtime state through Rust ownership. The host clears its
    /// global form reference before the owned state is dropped, then performs
    /// the recovered final application cleanup.
    pub fn form_destroy(self, host: &mut impl LocalLlmDestroyWorkflow) {
        host.clear_global_form_reference();
        drop(self);
        host.finish_destroy();
    }

    /// Implements Ghidra function `FUN_01a421e0` at `0x01A421E0`.
    ///
    /// The recovered resize event is empty. Iced performs responsive layout,
    /// so the event has no application state or host side effect.
    pub const fn form_resize(&self) {}
}

fn delete_temp_files(directory: &Path) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        drop(fs::remove_file(entry.path()));
    }
}

fn collect_picture_batch_items(root: &Path) -> VecDeque<PictureBatchItem> {
    let mut items = VecDeque::new();
    append_picture_batch_files(root, "tsc", PictureBatchItem::CurrentCircuit, &mut items);
    append_picture_batch_files(
        &root.join("Ext"),
        "png",
        |picture| PictureBatchItem::ExternalPicture {
            netlist: picture.with_extension("cir"),
            picture,
        },
        &mut items,
    );
    items
}

fn append_picture_batch_files(
    directory: &Path,
    extension: &str,
    map: impl Fn(PathBuf) -> PictureBatchItem,
    items: &mut VecDeque<PictureBatchItem>,
) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    items.extend(entries.filter_map(Result::ok).filter_map(|entry| {
        let is_file = entry.file_type().is_ok_and(|file_type| !file_type.is_dir());
        let path = entry.path();
        let matches_extension = path
            .extension()
            .is_some_and(|value| value.eq_ignore_ascii_case(extension));
        (is_file && matches_extension).then(|| map(path))
    }));
}

async fn select_and_save_chat(chat_text: String) -> Result<ChatSaveOutcome, String> {
    let selected_path = AsyncFileDialog::new()
        .add_filter("Text file", &["txt"])
        .set_file_name(CHAT_SAVE_DEFAULT_FILE_NAME)
        .save_file()
        .await
        .map(|file| file.path().to_owned());
    write_selected_chat(selected_path.as_deref(), &chat_text).map_err(|error| error.to_string())
}

fn write_selected_chat(path: Option<&Path>, chat_text: &str) -> std::io::Result<ChatSaveOutcome> {
    let Some(path) = path else {
        return Ok(ChatSaveOutcome::Cancelled);
    };
    fs::write(path, chat_text)?;
    Ok(ChatSaveOutcome::Saved)
}

async fn select_and_save_log(source_path: PathBuf) -> Result<LogSaveOutcome, String> {
    let Some(log_text) = load_log_for_export(&source_path) else {
        return Ok(LogSaveOutcome::SourceUnavailable);
    };
    let selected_path = AsyncFileDialog::new()
        .add_filter("Log file", &["log"])
        .set_file_name(LOG_SAVE_DEFAULT_FILE_NAME)
        .save_file()
        .await
        .map(|file| file.path().to_owned());
    write_selected_log(selected_path.as_deref(), &log_text).map_err(|error| error.to_string())
}

fn load_log_for_export(source_path: &Path) -> Option<String> {
    fs::read_to_string(source_path).ok()
}

fn write_selected_log(path: Option<&Path>, log_text: &str) -> std::io::Result<LogSaveOutcome> {
    let Some(path) = path else {
        return Ok(LogSaveOutcome::Cancelled);
    };
    fs::write(path, log_text)?;
    Ok(LogSaveOutcome::Saved)
}

const fn framework_name(interface_index: i32) -> &'static str {
    match interface_index {
        0 => "Ollama",
        1 => "LM Studio",
        _ => "llamafile",
    }
}

#[cfg(test)]
#[path = "local_llm_tests.rs"]
mod local_llm_tests;
