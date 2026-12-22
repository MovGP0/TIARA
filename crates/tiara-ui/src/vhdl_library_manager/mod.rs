//! Iced view adapter for the shared recovered HDL Library Manager.

use std::ops::{Deref, DerefMut};

use iced::widget::{button, column, container, row, text, text_input};
use iced::{Element, Length, Task};
use tiara_core::vhdl_library_manager::Window as ManagerState;
pub use tiara_core::vhdl_library_manager::{
    CompilePackageSettings, CompilerReport, CompilerRequest, DEFAULT_XILINX_HOME,
    GeneratedPrimitiveSources, ManagerError, MemoPopupAdapter, Message, MouseButton,
    OperationStatus, Point, PrimitiveGenerationRequest, PrimitiveGenerator, SourceSelection,
    VhdlDll2,
};

pub const TITLE: &str = "Manage Libraries";
pub const FORM_RESOURCE: &str = "CompilePackage";

#[derive(Debug, Default)]
pub struct Window {
    state: ManagerState,
}

impl Deref for Window {
    type Target = ManagerState;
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
    pub fn update(&mut self, message: Message) -> Task<Message> {
        self.state.update(message);
        Task::none()
    }
    #[must_use]
    pub fn view(&self) -> Element<'_, Message> {
        let content = column![
            text(TITLE).size(18),
            text(format!(
                "Target: {}",
                self.selected_library().map_or("", String::as_str)
            )),
            text_input("Library search list", self.search_list())
                .on_input(Message::SearchListChanged),
            text(format!("Progress: {}%", self.progress())),
            row![
                button(if self.expanded() {
                    "Less..."
                } else {
                    "More..."
                })
                .on_press(Message::ToggleExpanded),
                button("Abort Compiling").on_press(Message::Abort),
                button("Clear output").on_press(Message::ClearOutput),
            ]
            .spacing(8),
            text(self.output().join("\n")),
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
mod vhdl_library_manager_tests;
