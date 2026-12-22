use std::path::{Path, PathBuf};

use iced::widget::{button, column, container, row, text, text_input};
use iced::{Element, Length, Task};

use crate::shared::window_shell;

pub const TITLE: &str = "New name";
pub const FORM_RESOURCE: &str = "NewName";
pub const LIBRARY_EVALUATION: &str = "Rust encode_utf16 and inclusive u16 ranges preserve the recovered UTF-16 ASCII predicates; std::fs::metadata follows links and supplies the existing non-directory file check; iced 0.13 supplies the dialog controls and message/update state, so no additional validation or file-system crate is required";

const STATUS: &str = "Enter a new name";
const TOOLBAR: &[&str] = &[];

/// Tests one UTF-16 code unit for an ASCII letter or allowed underscore.
///
/// Reimplements Ghidra function `FUN_01b215c0` at `0x01B215C0`.
#[must_use]
pub const fn is_ascii_letter(code_unit: u16, allow_underscore: bool) -> bool {
    matches!(code_unit, 0x41..=0x5a | 0x61..=0x7a) || allow_underscore && code_unit == 0x5f
}

/// Tests one UTF-16 code unit for an ASCII decimal digit.
///
/// Reimplements Ghidra function `FUN_01b215f0` at `0x01B215F0`.
#[must_use]
pub const fn is_ascii_digit(code_unit: u16) -> bool {
    matches!(code_unit, 0x30..=0x39)
}

#[must_use]
pub fn is_valid_identifier(value: &str) -> bool {
    let mut code_units = value.encode_utf16();
    let Some(first) = code_units.next() else {
        return false;
    };
    is_ascii_letter(first, true)
        && code_units.all(|code_unit| is_ascii_letter(code_unit, true) || is_ascii_digit(code_unit))
}

pub trait FileProbe {
    fn is_existing_file(&self, path: &Path) -> bool;
}

#[derive(Debug, Clone, Copy, Default)]
pub struct StandardFileProbe;

impl FileProbe for StandardFileProbe {
    fn is_existing_file(&self, path: &Path) -> bool {
        std::fs::metadata(path).is_ok_and(|metadata| metadata.is_file())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidationMode {
    Identifier,
    ExistingFile { configured_tail: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseDecision {
    Allow,
    KeepOpen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Validate,
    CloseCancelled,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    NameChanged(String),
    Accept,
    Cancel,
    NoOp,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Window {
    edit_text: String,
    stored_result: String,
    mode: ValidationMode,
    error_message: String,
    shown_message: Option<String>,
    validation_failed: bool,
    accepted: bool,
    pending_action: Option<Action>,
}

impl Window {
    #[must_use]
    pub fn new(
        initial_name: impl Into<String>,
        error_message: impl Into<String>,
        mode: ValidationMode,
    ) -> Self {
        let initial_name = initial_name.into();
        Self {
            edit_text: initial_name.clone(),
            stored_result: initial_name,
            mode,
            error_message: error_message.into(),
            shown_message: None,
            validation_failed: false,
            accepted: false,
            pending_action: None,
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::NameChanged(value) => self.edit_text = value,
            Message::Accept => self.pending_action = Some(Action::Validate),
            Message::Cancel => self.pending_action = Some(Action::CloseCancelled),
            Message::NoOp => {}
        }
        Task::none()
    }

    #[must_use]
    pub const fn take_action(&mut self) -> Option<Action> {
        self.pending_action.take()
    }

    /// Validates and stores the current edit text, then applies the close guard.
    ///
    /// The recovered `NewName.bOKClick` path uses the two predicates above for
    /// identifier mode. File mode checks the exact entered-text, backslash, and
    /// configured-tail concatenation. Both valid and invalid attempts replace
    /// the stored result. The close guard resets its failure flag after every
    /// attempt, so a later corrected value can be accepted.
    pub fn attempt_accept(&mut self, file_probe: &impl FileProbe) -> CloseDecision {
        let valid = match &self.mode {
            ValidationMode::Identifier => is_valid_identifier(&self.edit_text),
            ValidationMode::ExistingFile { configured_tail } => {
                let path = PathBuf::from(format!("{}\\{configured_tail}", self.edit_text));
                file_probe.is_existing_file(&path)
            }
        };
        self.validation_failed = !valid;
        self.shown_message = (self.validation_failed && !self.error_message.is_empty())
            .then(|| self.error_message.clone());
        self.stored_result.clone_from(&self.edit_text);

        let decision = if self.validation_failed {
            CloseDecision::KeepOpen
        } else {
            self.accepted = true;
            CloseDecision::Allow
        };
        self.validation_failed = false;
        decision
    }

    #[must_use]
    pub fn edit_text(&self) -> &str {
        &self.edit_text
    }

    #[must_use]
    pub fn stored_result(&self) -> &str {
        &self.stored_result
    }

    #[must_use]
    pub fn shown_message(&self) -> Option<&str> {
        self.shown_message.as_deref()
    }

    #[must_use]
    pub const fn validation_failed(&self) -> bool {
        self.validation_failed
    }

    #[must_use]
    pub const fn is_accepted(&self) -> bool {
        self.accepted
    }

    #[must_use]
    pub fn view(&self) -> Element<'_, Message> {
        let menu = window_shell::empty_menu();
        let toolbar = window_shell::toolbar(TOOLBAR, Message::NoOp);
        let message = self.shown_message.as_deref().unwrap_or_default();
        let body = container(
            column![
                row![
                    text("New name").width(Length::Fixed(100.0)),
                    text_input("", &self.edit_text).on_input(Message::NameChanged),
                ]
                .spacing(8),
                text(message),
                row![
                    button("OK").on_press(Message::Accept),
                    button("Cancel").on_press(Message::Cancel),
                ]
                .spacing(8),
            ]
            .spacing(10),
        )
        .padding(14)
        .width(Length::Fill)
        .height(Length::Fill);
        window_shell::frame(TITLE, menu, toolbar, body.into(), STATUS)
    }
}

#[cfg(test)]
mod new_name_tests;
