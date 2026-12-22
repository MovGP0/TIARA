use iced::widget::{button, column, container, text};
use iced::{Element, Length, Task};

pub const TITLE: &str = "LLM Interface Installation";
pub const LIBRARY_EVALUATION: &str = "iced 0.13 supplies the dialog message, state, and widgets. The Rust standard library has no cross-platform external-target launcher. The maintained webbrowser crate does not preserve the recovered owner-window contract and is not otherwise required, so a narrow host adapter keeps the platform operation testable.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message {
    LinkClicked,
}

pub trait RuntimeLinkLauncher {
    type Error;

    /// Requests the host shell to open the supplied runtime target.
    ///
    /// # Errors
    ///
    /// Returns the host launcher error when the registered target handler
    /// cannot be started.
    fn open(&mut self, target: &str) -> Result<(), Self::Error>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Window {
    message_text: String,
    link_text: String,
}

impl Window {
    #[must_use]
    pub fn new(message_text: impl Into<String>, link_text: impl Into<String>) -> Self {
        Self {
            message_text: message_text.into(),
            link_text: link_text.into(),
        }
    }

    pub fn update<L>(&mut self, message: Message, launcher: &mut L) -> Task<Message>
    where
        L: RuntimeLinkLauncher,
    {
        match message {
            Message::LinkClicked => self.link_clicked(launcher),
        }
        Task::none()
    }

    /// Implements Ghidra function `FUN_01a2e3f0` at `0x01A2E3F0`.
    ///
    /// The current runtime-provided link text is sent to the host shell on
    /// every click. The launch result is intentionally ignored. This action
    /// does not change the link, close the dialog, or run installation checks.
    pub fn link_clicked<L>(&self, launcher: &mut L)
    where
        L: RuntimeLinkLauncher,
    {
        let _ = launcher.open(&self.link_text);
    }

    pub fn set_link_text(&mut self, link_text: impl Into<String>) {
        self.link_text = link_text.into();
    }

    #[must_use]
    pub fn message_text(&self) -> &str {
        &self.message_text
    }

    #[must_use]
    pub fn link_text(&self) -> &str {
        &self.link_text
    }

    #[must_use]
    pub fn view(&self) -> Element<'_, Message> {
        container(
            column![
                text(TITLE).size(24),
                text(&self.message_text),
                button(text(&self.link_text)).on_press(Message::LinkClicked),
            ]
            .spacing(12),
        )
        .padding(16)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }
}

#[cfg(test)]
mod llm_interface_install_tests;
