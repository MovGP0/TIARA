//! Iced view adapter for the shared recovered options state.

use std::ops::{Deref, DerefMut};

use iced::widget::{button, checkbox, column, container, row, text, text_input};
use iced::{Element, Length, Task};
use tiara_core::advanced_analysis_options::Window as DialogState;
pub use tiara_core::advanced_analysis_options::{
    AdvancedOptions, ArduinoOptimizationAvailability, ArduinoToolchainValidator,
    AtmelStudioPathAdapter, HELP_CONTEXT, Message, ValidationError,
};
pub const TITLE: &str = "Advanced Options";
pub const FORM_RESOURCE: &str = "AnaloptVHDLAdvanced";

#[derive(Debug)]
pub struct Window {
    state: DialogState,
}

impl Deref for Window {
    type Target = DialogState;
    fn deref(&self) -> &Self::Target {
        &self.state
    }
}

impl DerefMut for Window {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.state
    }
}

impl Window {
    #[must_use]
    pub(crate) const fn from_state(state: DialogState) -> Self {
        Self { state }
    }

    #[must_use]
    pub fn new(options: AdvancedOptions) -> Self {
        Self {
            state: DialogState::new(options),
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        self.state.update(message);
        Task::none()
    }

    #[must_use]
    pub fn view(&self) -> Element<'_, Message> {
        let content = column![
            text(TITLE).size(18),
            text_input("Library search list", &self.working().library_search_list)
                .on_input(Message::LibrarySearchChanged),
            checkbox("Enable rollback", self.working().rollback_enabled)
                .on_toggle(Message::RollbackToggled),
            text_input("Subdivision", self.rollback_subdivision_text())
                .on_input(Message::SubdivisionChanged),
            text(format!(
                "Arduino: {}",
                self.working().arduino_path.display()
            )),
            text(format!(
                "Atmel Studio: {}",
                self.working().atmel_studio_path.display()
            )),
            row![
                button("Manage Libraries...").on_press(Message::ManageLibraries),
                button("OK").on_press(Message::Accept),
                button("Cancel").on_press(Message::Cancel),
            ]
            .spacing(8),
            text(
                self.first_error()
                    .map_or_else(String::new, ToString::to_string)
            ),
        ]
        .spacing(10);
        container(content)
            .padding(16)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}
