use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use iced::Task;
use tiara_core::curve_import::{
    CurveImport, CurveImportError, CurveImportErrorKind, CurveImportObserver, CurveImportOutcome,
    is_supported_curve_import_format,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ImportStatus {
    #[default]
    Idle,
    Running,
    Completed,
    Cancelled,
    Failed,
    Unsupported,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    ImportStarted(u8),
    ProgressChanged(u8),
    CancelPressed,
    ImportFinished(Result<CurveImportOutcome, CurveImportError>),
}

#[derive(Debug)]
pub struct State {
    imported_result: Option<CurveImport>,
    progress: u8,
    cancellation: Arc<AtomicBool>,
    status: ImportStatus,
    last_error: Option<CurveImportErrorKind>,
}

pub struct Observer<F> {
    cancellation: Arc<AtomicBool>,
    publish: F,
}

impl<F> CurveImportObserver for Observer<F>
where
    F: FnMut(Message),
{
    fn is_cancelled(&self) -> bool {
        self.cancellation.load(Ordering::Acquire)
    }

    fn report_progress(&mut self, percentage: u8) {
        (self.publish)(Message::ProgressChanged(percentage));
    }
}

impl Default for State {
    fn default() -> Self {
        Self {
            imported_result: None,
            progress: 0,
            cancellation: Arc::new(AtomicBool::new(false)),
            status: ImportStatus::Idle,
            last_error: None,
        }
    }
}

impl State {
    /// Applies import lifecycle messages without a live window.
    ///
    /// A supported parser start replaces the prior imported result. An
    /// unsupported code keeps it. Cancellation clears the replacement, while
    /// a conversion error keeps its partial result at the UI error boundary.
    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::ImportStarted(format_code) => {
                if is_supported_curve_import_format(format_code) {
                    self.imported_result = None;
                    self.progress = 0;
                    self.cancellation.store(false, Ordering::Release);
                    self.status = ImportStatus::Running;
                    self.last_error = None;
                } else {
                    self.status = ImportStatus::Unsupported;
                }
            }
            Message::ProgressChanged(progress) => self.progress = progress.min(100),
            Message::CancelPressed if self.status == ImportStatus::Running => {
                self.cancellation.store(true, Ordering::Release);
            }
            Message::CancelPressed => {}
            Message::ImportFinished(Ok(CurveImportOutcome::Imported(result))) => {
                self.imported_result = Some(result);
                self.progress = 100;
                self.status = ImportStatus::Completed;
            }
            Message::ImportFinished(Ok(CurveImportOutcome::Cancelled)) => {
                self.imported_result = None;
                self.status = ImportStatus::Cancelled;
            }
            Message::ImportFinished(Ok(CurveImportOutcome::UnsupportedFormat(_))) => {
                self.status = ImportStatus::Unsupported;
            }
            Message::ImportFinished(Err(error)) => {
                self.last_error = Some(error.kind);
                self.imported_result = Some(*error.partial);
                self.status = ImportStatus::Failed;
            }
        }

        Task::none()
    }

    #[must_use]
    pub const fn imported_result(&self) -> Option<&CurveImport> {
        self.imported_result.as_ref()
    }

    #[must_use]
    pub const fn progress(&self) -> u8 {
        self.progress
    }

    #[must_use]
    pub const fn status(&self) -> ImportStatus {
        self.status
    }

    #[must_use]
    pub const fn last_error(&self) -> Option<&CurveImportErrorKind> {
        self.last_error.as_ref()
    }

    #[must_use]
    pub fn cancellation_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.cancellation)
    }

    #[must_use]
    pub fn observer(&self, publish: impl FnMut(Message)) -> Observer<impl FnMut(Message)> {
        Observer {
            cancellation: self.cancellation_flag(),
            publish,
        }
    }
}

#[cfg(test)]
mod curve_import_tests;
