use std::collections::VecDeque;

use iced::widget::{button, column, row, text, text_input};
use iced::{Element, Length};
use serde::Deserialize;
use serde_json::Value;

use super::{BackendError, BackendFuture};

pub const TITLE: &str = "Ollama Download";
pub const FORM_RESOURCE: &str = "OllamaDownload";
pub const LIBRARY_EVALUATION: &str = "iced supplies the download-window messages and widgets. serde_json supplies maintained result-file decoding. Rust Vec, VecDeque, Option, String, booleans, and typed effects replace the Delphi selector items, memo lines, owned queue, current-item pointer, activity flags, and host calls, so no additional collection or lifecycle crate is required.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseAction {
    None,
    Hide,
    Free,
    Minimize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SelectorState {
    pub visible: bool,
    pub enabled: bool,
}

impl Default for SelectorState {
    fn default() -> Self {
        Self {
            visible: true,
            enabled: true,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DownloadActivity {
    pub timer_enabled: bool,
    pub downloader_running: bool,
    pub queue_dispatch_in_progress: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TimerEffect {
    StartDownload(String),
    StopDownloader,
    UpdateModelList(Value),
    ShowError(Value),
    YieldToUi,
}

#[derive(Debug, Default, Deserialize)]
struct DownloadReport {
    percent: Option<i32>,
    total: Option<u64>,
    completed: Option<u64>,
    error: Option<Value>,
    model_list: Option<Value>,
    digest: Option<String>,
    finished: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelDescriptor {
    pub model: String,
}

pub trait OllamaDownloadBackend: Send {
    fn stop_downloader(&mut self) -> BackendFuture<'_, Result<(), BackendError>>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartOutcome {
    Queued(usize),
    QueueAlreadyActive,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    ComboModelChanged(String),
    Start,
    Cancel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PendingAction {
    Start,
    Cancel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OllamaDownloadWindow {
    pub mode: u32,
    pub embeddings_model: String,
    pub tina_model: String,
    pub supplied_model: String,
    pub combo_model: String,
    pub available_models: Vec<String>,
    pub selector: SelectorState,
    pub memo_lines: Vec<String>,
    pub progress_percent: i32,
    pub queue: VecDeque<ModelDescriptor>,
    pub current_model: Option<ModelDescriptor>,
    pub activity: DownloadActivity,
    pending_action: Option<PendingAction>,
}

impl OllamaDownloadWindow {
    #[must_use]
    pub fn new(
        mode: u32,
        embeddings_model: impl Into<String>,
        tina_model: impl Into<String>,
        supplied_model: impl Into<String>,
    ) -> Self {
        let mut window = Self {
            mode,
            embeddings_model: embeddings_model.into(),
            tina_model: tina_model.into(),
            supplied_model: supplied_model.into(),
            combo_model: String::new(),
            available_models: Vec::new(),
            selector: SelectorState::default(),
            memo_lines: Vec::new(),
            progress_percent: 0,
            queue: VecDeque::new(),
            current_model: None,
            activity: DownloadActivity::default(),
            pending_action: None,
        };
        window.form_create();
        window
    }

    /// Implements Ghidra function `FUN_01a2f5a0` at `0x01A2F5A0`.
    ///
    /// Form creation owns a fresh empty model queue and clears the current
    /// model, downloader-running flag, and queue-dispatch flag. Rust ownership
    /// replaces the recovered manual allocation and null pointer fields.
    pub fn form_create(&mut self) {
        self.queue.clear();
        self.current_model = None;
        self.activity.downloader_running = false;
        self.activity.queue_dispatch_in_progress = false;
    }

    /// Implements Ghidra function `FUN_01a2f5e0` at `0x01A2F5E0`.
    ///
    /// Closing the form always selects the owned-window release action. Rust
    /// then releases the window state through normal ownership.
    pub const fn form_close(&self, action: &mut CloseAction) {
        *action = CloseAction::Free;
    }

    /// Implements Ghidra function `FUN_01a2f5f0` at `0x01A2F5F0`.
    ///
    /// Destruction releases the owned queue and current model before it
    /// disables timer polling and stops an active downloader. Rust ownership
    /// replaces the recovered explicit object destruction.
    ///
    /// # Errors
    ///
    /// Returns the downloader stop error after the owned model state and timer
    /// have already been cleared.
    pub async fn form_destroy(
        &mut self,
        backend: &mut impl OllamaDownloadBackend,
    ) -> Result<(), BackendError> {
        self.queue.clear();
        self.current_model = None;
        self.cancel_bound_event(backend).await
    }

    /// Implements Ghidra function `FUN_01a2f620` at `0x01A2F620`.
    ///
    /// Exact mode 4 copies the current host model names and selects the first
    /// item. Other modes hide and disable the selector. Missing-model messages
    /// are appended in recovered bit order without clearing existing output.
    pub fn form_show(&mut self, installed_models: &[String]) {
        if self.mode == 4 {
            self.available_models.clear();
            self.available_models.extend_from_slice(installed_models);
            self.combo_model = self.available_models.first().cloned().unwrap_or_default();
        } else {
            self.selector.visible = false;
            self.selector.enabled = false;
        }

        if self.mode & 1 != 0 {
            self.memo_lines.push("No model found!".to_owned());
        }
        if self.mode & 2 != 0 {
            self.memo_lines
                .push("No embeddings model found!".to_owned());
        }
        if self.mode & 8 != 0 {
            self.memo_lines
                .push("Tina LLM model not found. Press Start to download the model...!".to_owned());
        }
        if self.mode & 0x10 != 0 {
            self.memo_lines.push(format!(
                "Model {} not found. Press Start to download the model...!",
                self.supplied_model
            ));
        }
    }

    /// Implements Ghidra function `FUN_01a2f9f0` at `0x01A2F9F0`.
    ///
    /// An idle tick disables polling or starts the first queued model. A
    /// running tick decodes the optional downloader result, updates progress
    /// and memo state, reports model-list and error effects, and stops the
    /// downloader after a positive finished value. Invalid or absent JSON is
    /// a no-op while the downloader remains active.
    pub fn timer_tick(&mut self, result_json: Option<&str>) -> Vec<TimerEffect> {
        if self.activity.queue_dispatch_in_progress {
            return vec![TimerEffect::YieldToUi];
        }

        if !self.activity.downloader_running {
            let Some(model) = self.queue.pop_front() else {
                self.activity.timer_enabled = false;
                return Vec::new();
            };

            self.activity.queue_dispatch_in_progress = true;
            self.memo_lines
                .push(format!("Downloading model: '{}' ... ", model.model));
            self.current_model = Some(model);
            self.activity.downloader_running = true;
            let target = self
                .current_model
                .as_ref()
                .map(|item| item.model.clone())
                .unwrap_or_default();
            self.activity.queue_dispatch_in_progress = false;
            return vec![TimerEffect::StartDownload(target)];
        }

        let Some(report) = result_json.and_then(|json| serde_json::from_str(json).ok()) else {
            return Vec::new();
        };
        self.apply_download_report(report)
    }

    fn apply_download_report(&mut self, report: DownloadReport) -> Vec<TimerEffect> {
        let mut effects = Vec::new();
        let finished = report.finished.unwrap_or_default();

        if let Some(percent) = report.percent {
            self.progress_percent = if finished == 0 && percent == 100 {
                99
            } else {
                percent
            };
        }
        if let Some(error) = report.error {
            self.activity.timer_enabled = false;
            self.memo_lines.push("Error occured".to_owned());
            self.queue.clear();
            effects.push(TimerEffect::ShowError(error));
        }
        if let Some(model_list) = report.model_list {
            effects.push(TimerEffect::UpdateModelList(model_list));
        }

        let digest = report
            .digest
            .as_deref()
            .map(last_three_characters)
            .unwrap_or_default();
        if finished == 2 {
            let model = self.current_model_name();
            self.memo_lines
                .push(format!("Model {model} already downloaded"));
        } else if let (Some(completed), Some(total)) = (report.completed, report.total) {
            self.update_progress_line(completed, total, finished, &digest);
        }

        if finished > 0 {
            self.activity.downloader_running = false;
            effects.push(TimerEffect::StopDownloader);
        }
        effects
    }

    fn update_progress_line(&mut self, completed: u64, total: u64, finished: i32, digest: &str) {
        let model = self.current_model_name().to_owned();
        let line = if completed < total {
            Some(format!(
                "Downloading model:  '{model}'  sha256:...{digest} [{completed} / {total}]"
            ))
        } else if finished == 1 {
            self.progress_percent = 100;
            Some(format!(
                "Downloading model:  '{model}'  sha256:...{digest}  completed"
            ))
        } else {
            None
        };
        if let Some(line) = line {
            if let Some(last) = self.memo_lines.last_mut() {
                *last = line;
            }
        }
    }

    fn current_model_name(&self) -> &str {
        self.current_model
            .as_ref()
            .map(|item| item.model.as_str())
            .unwrap_or_default()
    }

    pub fn update(&mut self, message: Message) {
        match message {
            Message::ComboModelChanged(model) => self.combo_model = model,
            Message::Start => self.pending_action = Some(PendingAction::Start),
            Message::Cancel => self.pending_action = Some(PendingAction::Cancel),
        }
    }

    /// Queues mode-selected models and enables timer-driven processing.
    ///
    /// Reimplements Ghidra function `FUN_01a30670` at `0x01A30670`.
    /// A nonempty queue is a complete no-op. An empty queue enables the timer
    /// even if the mode adds no model. Exact mode 4 queues combo text unchanged.
    pub fn start_click(&mut self) -> StartOutcome {
        if !self.queue.is_empty() {
            return StartOutcome::QueueAlreadyActive;
        }
        if self.mode & 2 != 0 {
            self.queue.push_back(ModelDescriptor {
                model: self.embeddings_model.clone(),
            });
        }
        if self.mode & 8 != 0 {
            self.queue.push_back(ModelDescriptor {
                model: self.tina_model.clone(),
            });
        }
        if self.mode & 0x10 != 0 {
            self.queue.push_back(ModelDescriptor {
                model: self.supplied_model.clone(),
            });
        }
        if self.mode == 4 {
            self.queue.push_back(ModelDescriptor {
                model: self.combo_model.clone(),
            });
        }
        self.activity.timer_enabled = true;
        StartOutcome::Queued(self.queue.len())
    }

    /// Disables timer polling and stops an active downloader.
    ///
    /// Reimplements Ghidra function `FUN_01a2f9c0` at `0x01A2F9C0`.
    /// This bound-event fallback does not close the form or clear its queue.
    /// The running flag is cleared only after the stop adapter returns.
    ///
    /// # Errors
    ///
    /// Returns a process-stop error and retains the running flag on failure.
    pub async fn cancel_bound_event(
        &mut self,
        backend: &mut impl OllamaDownloadBackend,
    ) -> Result<(), BackendError> {
        self.activity.timer_enabled = false;
        if self.activity.downloader_running {
            backend.stop_downloader().await?;
            self.activity.downloader_running = false;
        }
        Ok(())
    }

    pub const fn take_pending_action(&mut self) -> Option<PendingAction> {
        self.pending_action.take()
    }

    #[must_use]
    pub fn view(&self) -> Element<'_, Message> {
        column![
            text(TITLE),
            text_input("Model", &self.combo_model).on_input(Message::ComboModelChanged),
            text(format!("{} queued model(s)", self.queue.len())),
            row![
                button("Start...").on_press(Message::Start),
                button("Cancel").on_press(Message::Cancel),
            ]
            .spacing(8),
        ]
        .spacing(8)
        .width(Length::Fill)
        .into()
    }
}

fn last_three_characters(value: &str) -> String {
    let mut characters = value.chars().rev().take(3).collect::<Vec<_>>();
    characters.reverse();
    characters.into_iter().collect()
}

#[cfg(test)]
#[path = "ollama_download_tests.rs"]
mod ollama_download_tests;
