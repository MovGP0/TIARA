//! Iced adapter for the recovered Interactive Mode Options dialog.
//!
//! Shared core code owns the staged fields and ordered commit.
//! [`RuntimeTimingRefresher`] isolates the active-engine timing update.

use iced::widget::{button, checkbox, column, container, radio, row, scrollable, text, text_input};
use iced::{Alignment, Element, Length};
pub use tiara_core::interactive_options::{
    CommitError, FloatEditorParser, HELP_CONTEXT, InactiveRuntime, InteractiveModeSettings,
    RuntimeTimingRefresher, StandardFloatEditorParser, TimeField,
};
use tiara_core::interactive_options::{Fields, TRANSIENT_MODES};

use crate::shared::window_shell;

pub const TITLE: &str = "Interactive Mode - Options";
pub const SCREENSHOT: &str = "screenshots/Interactive_Mode_Window.png";
pub const FORM_RESOURCE: &str = "InteractiveModeOptionDlg";
pub const ORIGINAL_FUNCTION: Option<&str> = Some("01b7ce00");
pub const LIBRARY_EVALUATION: &str = "iced supplies staged dialog state and widgets; tiara-core numeric_format supplies engineering-number parsing and display; a RuntimeTimingRefresher adapter owns the active-engine timing effect.";

const STATUS: &str = "Transient initial values";
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RequestedAction {
    Commit,
    Cancel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    SimulationTimeUnitChanged(String),
    AnimationTimeUnitChanged(String),
    SingleShotEndTimeChanged(String),
    SoundEnabledChanged(bool),
    TransientModeSelected(usize),
    CommitRequested,
    CancelRequested,
    HelpRequested,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Window {
    fields: Fields,
    help_context: u32,
    requested_action: Option<RequestedAction>,
}

impl Default for Window {
    fn default() -> Self {
        Self::new(InteractiveModeSettings::default())
    }
}

impl Window {
    #[must_use]
    pub fn new(settings: InteractiveModeSettings) -> Self {
        Self {
            fields: Fields::from(&settings),
            help_context: HELP_CONTEXT,
            requested_action: None,
        }
    }

    /// Ports Ghidra function `FUN_01b7ce00` at `0x01B7CE00`.
    ///
    /// This copies global values into staged controls, applies the inverse
    /// transient-mode mapping, and assigns help context `0x48E`.
    pub fn initialize_from(&mut self, settings: &InteractiveModeSettings) {
        self.fields = Fields::from(settings);
        self.help_context = HELP_CONTEXT;
    }

    /// Ports Ghidra function `FUN_01b7cec0` at `0x01B7CEC0`.
    ///
    /// Each time value is stored as soon as its parser succeeds. Later parse
    /// or runtime-refresh errors do not roll back earlier writes.
    ///
    /// # Errors
    ///
    /// Returns the first parser error or the final runtime-refresh error.
    pub fn commit(
        &self,
        settings: &mut InteractiveModeSettings,
        parser: &mut impl FloatEditorParser,
        refresher: &mut impl RuntimeTimingRefresher,
    ) -> Result<(), CommitError> {
        self.fields.commit(settings, parser, refresher)
    }

    pub fn update(&mut self, message: Message) {
        match message {
            Message::SimulationTimeUnitChanged(value) => {
                self.fields.simulation_time_unit_text = value;
            }
            Message::AnimationTimeUnitChanged(value) => {
                self.fields.animation_time_unit_text = value;
            }
            Message::SingleShotEndTimeChanged(value) => {
                self.fields.single_shot_end_time_text = value;
            }
            Message::SoundEnabledChanged(enabled) => self.fields.sound_enabled = enabled,
            Message::TransientModeSelected(index) => self.fields.transient_mode_index = Some(index),
            Message::CommitRequested => self.requested_action = Some(RequestedAction::Commit),
            Message::CancelRequested => self.requested_action = Some(RequestedAction::Cancel),
            Message::HelpRequested => {}
        }
    }

    pub const fn take_requested_action(&mut self) -> Option<RequestedAction> {
        self.requested_action.take()
    }

    #[must_use]
    pub fn view(&self) -> Element<'_, Message> {
        let menu = window_shell::empty_menu();
        let toolbar: Element<'_, Message> = container(
            row![
                button("OK").on_press(Message::CommitRequested),
                button("Cancel").on_press(Message::CancelRequested),
                button("Help").on_press(Message::HelpRequested),
            ]
            .spacing(4),
        )
        .padding([3, 6])
        .width(Length::Fill)
        .into();

        let transient_modes = TRANSIENT_MODES.iter().enumerate().fold(
            column![text("Transient initial values")].spacing(4),
            |controls, (index, label)| {
                controls.push(radio(
                    *label,
                    index,
                    self.fields.transient_mode_index,
                    Message::TransientModeSelected,
                ))
            },
        );

        let body: Element<'_, Message> = container(scrollable(
            column![
                editor_row(
                    "Simulation time unit (s)",
                    &self.fields.simulation_time_unit_text,
                    Message::SimulationTimeUnitChanged,
                ),
                editor_row(
                    "Animation time unit (s)",
                    &self.fields.animation_time_unit_text,
                    Message::AnimationTimeUnitChanged,
                ),
                editor_row(
                    "End time (Single-shot) (s)",
                    &self.fields.single_shot_end_time_text,
                    Message::SingleShotEndTimeChanged,
                ),
                checkbox("Sound effects enabled", self.fields.sound_enabled)
                    .on_toggle(Message::SoundEnabledChanged),
                transient_modes,
            ]
            .spacing(8),
        ))
        .padding(18)
        .width(Length::Fill)
        .height(Length::Fill)
        .into();

        window_shell::frame(TITLE, menu, toolbar, body, STATUS)
    }
}

fn editor_row<'a>(
    label: &'a str,
    value: &'a str,
    on_input: fn(String) -> Message,
) -> iced::widget::Row<'a, Message> {
    row![
        text(label).width(Length::FillPortion(2)),
        text_input("", value)
            .on_input(on_input)
            .width(Length::FillPortion(3)),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
}

#[cfg(test)]
mod interactive_mode_tests;
