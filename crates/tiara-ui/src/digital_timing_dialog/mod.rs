//! Iced adapter for the recovered Digital Timing Analysis dialog.
//!
//! `iced` supplies the state/update/view boundary. The shared
//! `tiara_core::numeric_format` parser supplies engineering-number input, and
//! the standard library supplies finite/range checks. No new crate is needed.
//!
//! The iced text input validates when settings are collected. A host numeric
//! editor can route its editor-specific message through
//! [`Message::EndTimeEditorError`]. The exact legacy parser-exception event
//! order is not recoverable from static evidence.

use iced::widget::{button, checkbox, column, container, row, text, text_input};
use iced::{Element, Length, Task};
use tiara_core::digital_timing_dialog::TimingForm;
pub use tiara_core::digital_timing_dialog::{
    CommitOutcome, DigitalTimingSettings, FORM_RESOURCE, HELP_CONTEXT, Message, ModalResult, TITLE,
    ValidationError,
};

#[derive(Debug, Clone, PartialEq)]
pub struct Window {
    form: TimingForm,
}

impl Window {
    #[must_use]
    pub fn new(settings: DigitalTimingSettings) -> Self {
        Self {
            form: TimingForm::new(settings),
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        self.form.update(message);
        Task::none()
    }

    pub fn initialize_form(&mut self) {
        self.form.initialize_form();
    }

    pub fn report_validation_error(&mut self, error: ValidationError) {
        self.form.report_validation_error(error);
    }

    /// The Iced adapter for `FUN_014f7c00` delegates to the shared timing form.
    pub fn report_end_time_editor_error(&mut self, message: String) {
        self.form
            .report_end_time_editor_error(ValidationError::Editor(message));
    }

    pub fn validate_and_commit(&mut self) -> CommitOutcome {
        self.form.validate_and_commit()
    }

    #[must_use]
    pub fn query_close(&mut self) -> bool {
        self.form.query_close()
    }

    #[must_use]
    pub const fn committed(&self) -> DigitalTimingSettings {
        self.form.committed()
    }

    #[must_use]
    pub const fn ideal_components(&self) -> bool {
        self.form.ideal_components()
    }

    #[must_use]
    pub const fn help_context(&self) -> u32 {
        self.form.help_context()
    }

    #[must_use]
    pub const fn first_error(&self) -> Option<&ValidationError> {
        self.form.first_error()
    }

    #[must_use]
    pub const fn modal_result(&self) -> Option<ModalResult> {
        self.form.modal_result()
    }

    #[must_use]
    pub fn view(&self) -> Element<'_, Message> {
        let content = column![
            text(TITLE).size(18),
            row![
                text("End time"),
                text_input("", &self.form.end_time_text).on_input(Message::EndTimeChanged),
                text("[s]")
            ]
            .spacing(8),
            checkbox("Ideal components", self.ideal_components())
                .on_toggle(Message::IdealComponentsToggled),
            text(
                self.first_error()
                    .map_or_else(String::new, ToString::to_string)
            ),
            row![
                button("OK").on_press(Message::Accept),
                button("Cancel").on_press(Message::Cancel)
            ]
            .spacing(8),
        ]
        .spacing(10);

        container(content)
            .padding(16)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}

#[cfg(test)]
mod digital_timing_dialog_tests;
