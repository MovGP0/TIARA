//! Cooperative cancellation dialog for a running calculation.
//!
//! `iced` supplies the dialog state, messages, progress widget, and button.
//! A small callback trait replaces the recovered code-pointer and context
//! fields. The standard library supplies the owned state, so no cancellation
//! or image crate is needed.

use iced::widget::{button, column, container, progress_bar, text};
use iced::{Element, Length, Task};

pub const TITLE: &str = "Calculating";
pub const STATUS_TEXT: &str = "Calculating...";
pub const FORM_RESOURCE: &str = "MessageBoxDlg2";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseQueryOutcome {
    Allowed,
    Vetoed,
}

pub trait CancellationCallback {
    /// Notifies the calculation owner after the dialog records cancellation.
    fn cancellation_requested(&mut self);
}

pub trait CalculationOwner {
    /// Requests that the owner does not start another calculation attempt.
    fn request_stop(&mut self);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CursorToken(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MessageHookToken(pub u64);

pub trait DialogShowHost {
    fn localize_dialog(&mut self);
    fn current_cursor(&mut self) -> CursorToken;
    fn install_dialog_message_hook(&mut self) -> MessageHookToken;
}

pub trait DialogHideHost {
    fn remove_dialog_message_hook(&mut self, hook: Option<MessageHookToken>);
    fn restore_cursor(&mut self, cursor: CursorToken);
}

/// Adapts a calculation owner to the dialog's optional callback contract.
pub struct OwnerCallback<'a, Owner> {
    owner: &'a mut Owner,
}

impl<'a, Owner> OwnerCallback<'a, Owner> {
    pub const fn new(owner: &'a mut Owner) -> Self {
        Self { owner }
    }
}

impl<Owner: CalculationOwner> CancellationCallback for OwnerCallback<'_, Owner> {
    fn cancellation_requested(&mut self) {
        self.owner.request_stop();
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CalculationLoopControl {
    stop_requested: bool,
}

impl CalculationLoopControl {
    /// Records the stop request consumed by the calculation loop boundary.
    ///
    /// Ports Ghidra function `FUN_01aab0e0` at `0x01AAB0E0`. The recovered
    /// callback only writes the owner stop byte. It does not change the current
    /// attempt's result or interrupt work already in progress.
    pub const fn request_stop(&mut self) {
        self.stop_requested = true;
    }

    #[must_use]
    pub const fn is_stop_requested(&self) -> bool {
        self.stop_requested
    }
}

impl CalculationOwner for CalculationLoopControl {
    fn request_stop(&mut self) {
        Self::request_stop(self);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message {
    CancelPressed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Window {
    cancellation_requested: bool,
    progress_percent: u8,
    progress_visible: bool,
    content_height: i32,
    status_text: String,
    saved_cursor: Option<CursorToken>,
    message_hook: Option<MessageHookToken>,
}

impl Default for Window {
    fn default() -> Self {
        Self {
            cancellation_requested: false,
            progress_percent: 0,
            progress_visible: true,
            content_height: 0,
            status_text: STATUS_TEXT.to_owned(),
            saved_cursor: None,
            message_hook: None,
        }
    }
}

impl Window {
    pub fn update(
        &mut self,
        message: Message,
        callback: Option<&mut dyn CancellationCallback>,
    ) -> Task<Message> {
        match message {
            Message::CancelPressed => self.request_cancellation(callback),
        }
        Task::none()
    }

    /// Records cancellation and invokes an optional owner callback.
    ///
    /// Ports Ghidra function `FUN_017df0a0` at `0x017DF0A0`, recovered as
    /// `TMessageBoxDlg2.CancelBtnClick`. The flag is set before callback
    /// dispatch. A missing callback is a no-op after the flag write. Repeated
    /// requests invoke an available callback again.
    pub fn request_cancellation(&mut self, callback: Option<&mut dyn CancellationCallback>) {
        self.cancellation_requested = true;
        if let Some(callback) = callback {
            callback.cancellation_requested();
        }
    }

    /// Copies the cancellation flag to the close-query decision.
    ///
    /// Ports Ghidra function `FUN_017df1b0` at `0x017DF1B0`, recovered as
    /// `TMessageBoxDlg2.FormCloseQuery`. The query does not change the flag and
    /// makes no callback.
    #[must_use]
    pub const fn query_close(&self) -> CloseQueryOutcome {
        if self.cancellation_requested {
            CloseQueryOutcome::Allowed
        } else {
            CloseQueryOutcome::Vetoed
        }
    }

    pub const fn set_progress(&mut self, percent: u8) {
        self.progress_percent = if percent > 100 { 100 } else { percent };
    }

    /// Saves the resource label as the initial configured status.
    ///
    /// Ports Ghidra function `0x017DF1C0`, symbol `FUN_017df1c0`. The handler
    /// reads the label text and stores an owned Unicode string for later show
    /// events.
    pub fn on_create(&mut self, initial_label_text: impl Into<String>) {
        self.status_text = initial_label_text.into();
    }

    /// Applies the recovered dialog-show state and host services.
    ///
    /// Ports Ghidra function `0x017DF0D0`, symbol `FUN_017df0d0`. The handler
    /// localizes the form, applies the configured progress visibility, removes
    /// the progress height when it is hidden, saves the current cursor, and
    /// installs a dialog message hook unless the application is terminating.
    /// It then copies the configured status into the visible label.
    pub fn show(
        &mut self,
        progress_visible: bool,
        content_height: i32,
        progress_height: i32,
        status_text: impl Into<String>,
        application_terminating: bool,
        host: &mut impl DialogShowHost,
    ) {
        host.localize_dialog();
        self.progress_visible = progress_visible;
        self.content_height = if progress_visible {
            content_height
        } else {
            content_height - progress_height
        };
        self.saved_cursor = Some(host.current_cursor());
        self.message_hook = if application_terminating {
            None
        } else {
            Some(host.install_dialog_message_hook())
        };
        self.status_text = status_text.into();
    }

    /// Releases the recovered dialog-hide host state.
    ///
    /// Ports Ghidra function `0x017DF180`, symbol `FUN_017df180`. The handler
    /// always releases the saved message-hook chain. It restores the saved
    /// cursor only when its token is nonzero.
    pub fn hide(&mut self, host: &mut impl DialogHideHost) {
        host.remove_dialog_message_hook(self.message_hook.take());
        if let Some(cursor) = self.saved_cursor.take() {
            if cursor.0 != 0 {
                host.restore_cursor(cursor);
            }
        }
    }

    #[must_use]
    pub const fn is_cancellation_requested(&self) -> bool {
        self.cancellation_requested
    }

    #[must_use]
    pub const fn progress_percent(&self) -> u8 {
        self.progress_percent
    }

    #[must_use]
    pub const fn progress_visible(&self) -> bool {
        self.progress_visible
    }

    #[must_use]
    pub const fn content_height(&self) -> i32 {
        self.content_height
    }

    #[must_use]
    pub fn status_text(&self) -> &str {
        &self.status_text
    }

    #[must_use]
    pub const fn saved_cursor(&self) -> Option<CursorToken> {
        self.saved_cursor
    }

    #[must_use]
    pub const fn message_hook(&self) -> Option<MessageHookToken> {
        self.message_hook
    }

    #[must_use]
    pub fn view(&self) -> Element<'_, Message> {
        let mut content = column![text(&self.status_text)];
        if self.progress_visible {
            content = content.push(progress_bar(0.0..=100.0, f32::from(self.progress_percent)));
        }
        let content = content
            .push(button("Cancel").on_press(Message::CancelPressed))
            .spacing(10);
        container(content).padding(12).width(Length::Fill).into()
    }
}

#[cfg(test)]
mod message_box_dialog_2_tests;
