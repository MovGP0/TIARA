//! Interpreter Options dialog state.

use iced::Element;
use iced::widget::{button, checkbox, column};

pub const TITLE: &str = "Options";
pub const FORM_RESOURCE: &str = "InterpreterOptions";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message {
    KeepCursorChanged(bool),
    Accept,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OptionsDialog {
    staged_keep_cursor_position: bool,
    keep_cursor_position_checked: bool,
}

impl OptionsDialog {
    /// Preserves the recovered no-op form-create event.
    ///
    /// Ports Ghidra function `0x017EC280`, symbol `FUN_017ec280`. The recovered
    /// handler returns without reading or changing dialog state.
    pub const fn on_create(&mut self) {}

    /// Initializes the dialog-local keep-cursor value and checkbox.
    ///
    /// Ports Ghidra function `0x017EC230`, symbol `FUN_017ec230`. The copied
    /// Boolean remains local to this dialog until another recovered handler
    /// reads the control state.
    pub const fn initialize_keep_cursor_position(&mut self, value: bool) {
        self.staged_keep_cursor_position = value;
        self.keep_cursor_position_checked = value;
    }

    pub const fn update(&mut self, message: Message) {
        match message {
            Message::KeepCursorChanged(value) => self.keep_cursor_position_checked = value,
            Message::Accept => self.accept_controls(),
        }
    }

    /// Copies the checkbox value into dialog-local staging before modal OK.
    ///
    /// Ports Ghidra function `0x017EC290`, symbol `FUN_017ec290`, recovered as
    /// `TInterpreterOptions.bOKClick`. This method does not update application
    /// settings; the reviewed launcher discards this staged value.
    pub const fn accept_controls(&mut self) {
        self.staged_keep_cursor_position = self.keep_cursor_position_checked;
    }

    #[must_use]
    pub const fn staged_keep_cursor_position(&self) -> bool {
        self.staged_keep_cursor_position
    }

    #[must_use]
    pub const fn keep_cursor_position_checked(&self) -> bool {
        self.keep_cursor_position_checked
    }

    #[must_use]
    pub fn view(&self) -> Element<'_, Message> {
        column![
            checkbox(
                "Keep cursor position after run",
                self.keep_cursor_position_checked
            )
            .on_toggle(Message::KeepCursorChanged),
            button("OK").on_press(Message::Accept)
        ]
        .padding(12)
        .into()
    }
}

#[cfg(test)]
#[path = "options_dialog_tests.rs"]
mod options_dialog_tests;
