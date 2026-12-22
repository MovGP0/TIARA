//! Iced state for the recovered two-line message form.
//!
//! The recovered form is a panel with two labels and no buttons. Its whole
//! recovered behavior is a pair of resources acquired while it is visible and a
//! close gate that other code opens.

use iced::widget::{column, container, text};
use iced::{Element, Length};

pub const FORM_RESOURCE: &str = "MessageDlg";

/// One resource handle the show handler acquires.
///
/// The recovered code establishes when each handle is acquired and released,
/// but not what it is used for, so this port keeps the handles opaque.
pub type ResourceHandle = u64;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MessageDialogState {
    /// The handle the show handler acquires without arguments.
    pub process_resource: Option<ResourceHandle>,
    /// The handle the show handler derives from the form window.
    pub window_resource: Option<ResourceHandle>,
    /// The recovered close gate.
    pub close_allowed: bool,
}

pub trait MessageDialogResourceHost {
    /// Acquires the process-level handle. The recovered call takes no argument
    /// and its result is stored without a success check.
    fn acquire_process_resource(&mut self) -> Option<ResourceHandle>;

    /// Acquires the handle derived from the form's window handle.
    fn acquire_window_resource(&mut self, window: ResourceHandle) -> Option<ResourceHandle>;

    /// Releases the window-derived handle. The recovered call is not guarded by
    /// a null check.
    fn release_window_resource(&mut self, resource: Option<ResourceHandle>);

    /// Releases the process-level handle.
    fn release_process_resource(&mut self, resource: ResourceHandle);
}

/// Implements Ghidra function `FUN_01b914b0` at `0x01B914B0`.
///
/// Acquires both handles when the form becomes visible and clears the close
/// gate. The recovered handler checks neither acquisition result, so a failed
/// acquisition is stored as-is and surfaces only at release time.
///
/// Because the gate starts closed on every show, the form refuses to close
/// until other code opens it. The handler sets no caption and reads no message
/// text.
pub fn show_message_dialog(
    window: ResourceHandle,
    host: &mut impl MessageDialogResourceHost,
) -> MessageDialogState {
    MessageDialogState {
        process_resource: host.acquire_process_resource(),
        window_resource: host.acquire_window_resource(window),
        close_allowed: false,
    }
}

/// Implements Ghidra function `FUN_01b914f0` at `0x01B914F0`.
///
/// Releases the window-derived handle unconditionally and the process-level
/// handle only when it is present. The recovered handler does not clear either
/// field, so a second hide repeats both releases; this port preserves that
/// rather than adding a guard the recovered code does not have.
pub fn hide_message_dialog(state: &MessageDialogState, host: &mut impl MessageDialogResourceHost) {
    host.release_window_resource(state.window_resource);
    if let Some(process_resource) = state.process_resource {
        host.release_process_resource(process_resource);
    }
}

/// Implements Ghidra function `FUN_01b91520` at `0x01B91520`.
///
/// Reports the stored close gate as the close-query answer. The recovered
/// handler reads no control, writes nothing, and does not change the gate, so
/// repeated close attempts keep getting the same answer.
#[must_use]
pub const fn can_close_message_dialog(state: &MessageDialogState) -> bool {
    state.close_allowed
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    FirstLineChanged(String),
    SecondLineChanged(String),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Window {
    first_line: String,
    second_line: String,
    state: MessageDialogState,
}

impl Window {
    #[must_use]
    pub const fn new(first_line: String, second_line: String) -> Self {
        Self {
            first_line,
            second_line,
            state: MessageDialogState {
                process_resource: None,
                window_resource: None,
                close_allowed: false,
            },
        }
    }

    #[must_use]
    pub const fn state(&self) -> &MessageDialogState {
        &self.state
    }

    /// Opens the recovered close gate. The recovered form has no control that
    /// does this, so the owner of the dialog holds the responsibility.
    pub const fn allow_close(&mut self) {
        self.state.close_allowed = true;
    }

    pub fn show(&mut self, window: ResourceHandle, host: &mut impl MessageDialogResourceHost) {
        self.state = show_message_dialog(window, host);
    }

    pub fn hide(&self, host: &mut impl MessageDialogResourceHost) {
        hide_message_dialog(&self.state, host);
    }

    pub fn update(&mut self, message: Message) {
        match message {
            Message::FirstLineChanged(value) => self.first_line = value,
            Message::SecondLineChanged(value) => self.second_line = value,
        }
    }

    #[must_use]
    pub fn view(&self) -> Element<'_, Message> {
        container(
            column![text(&self.first_line), text(&self.second_line)]
                .spacing(6)
                .width(Length::Fill),
        )
        .padding(12)
        .width(Length::Fill)
        .into()
    }
}

#[cfg(test)]
mod message_dialog_tests;
