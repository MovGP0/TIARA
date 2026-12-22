//! Iced view adapter for the shared recovered options state.

use std::ops::{Deref, DerefMut};

use iced::widget::{button, checkbox, column, container, pick_list, row, text, text_input};
use iced::{Element, Length, Task};
use tiara_core::analysis_options_dialog::Window as DialogState;
pub use tiara_core::analysis_options_dialog::{
    AcceptOutcome, AcceptedAnalysisOptions, AnalysisOptionsCommitAdapter,
    AnalysisOptionsHostAdapter, AnalysisOptionsStartup, CommitEvent, DelayMode, ERC_COLUMN_HEADERS,
    ERC_ROW_HEADERS, ErcCellAlignment, ErcCellPresentation, ErcCellTone, HELP_CONTEXT,
    IntegrationMethod, Message, NonlinearSolver, OPTIONS_PAGE_HELP_CONTEXT, OptionsPage,
    ValidationError,
};
pub const TITLE: &str = "Analysis Options";
pub const SCREENSHOT: &str = "screenshots/Analysis_Options_Window.png";
pub const ORIGINAL_FUNCTION: Option<&str> = Some("014f1700");
pub const FORM_RESOURCE: &str = "AnalysisOptionDlg";
pub const LIBRARY_EVALUATION: &str = "iced 0.13 supplies the window, widgets, style values, and message/update flow; Rust fixed-size arrays and owned Clone values supply the symmetric ERC grid and modal transaction; typed traits isolate configuration lifetime and help-context integration; str::parse with an ASCII-leading-space adapter supplies strict floating-point conversion; no additional crate is required";

#[derive(Debug, Default)]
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
    pub fn new(
        options: tiara_core::analysis_options::AnalysisOptions,
        advanced_options: tiara_core::advanced_analysis_options::AdvancedOptions,
    ) -> Self {
        Self {
            state: DialogState::new(options, advanced_options),
        }
    }

    pub fn from_host(host: &mut impl AnalysisOptionsHostAdapter) -> Self {
        Self {
            state: DialogState::from_host(host),
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        self.state.update(message);
        Task::none()
    }

    #[must_use]
    pub fn advanced_options_window(&self) -> crate::advanced_analysis_options::Window {
        crate::advanced_analysis_options::Window::from_state(self.state.advanced_options_window())
    }

    pub fn apply_advanced_options_dialog(
        &mut self,
        dialog: &crate::advanced_analysis_options::Window,
    ) -> bool {
        self.state.apply_advanced_options_dialog(dialog)
    }

    #[must_use]
    pub const fn can_select_erc_cell(current_acceptance: bool, column: usize, row: usize) -> bool {
        DialogState::can_select_erc_cell(current_acceptance, column, row)
    }

    #[must_use]
    pub fn view(&self) -> Element<'_, Message> {
        let integration_method = self.integration_method();
        let selected_order = self.selected_integration_order();
        let selected_delay_mode =
            DelayMode::from_recovered_index(self.working().digital.delay_mode);
        let selected_nonlinear_solver =
            NonlinearSolver::from_recovered_index(self.working().performance.nonlinear_solver);
        let glitch_input = text_input("Glitch control", self.glitch_control_text());
        let glitch_input = if self.glitch_editor_enabled() {
            glitch_input.on_input(Message::GlitchControlChanged)
        } else {
            glitch_input
        };
        let erc_rows = self
            .erc_grid()
            .iter()
            .fold(column![].spacing(2), |rows, cells| {
                rows.push(text(cells.iter().collect::<String>()))
            });

        let glitch_toggle = checkbox(
            "Enable glitch control",
            self.working().digital.glitch_control_enabled,
        );
        let glitch_toggle = if self.glitch_toggle_enabled() {
            glitch_toggle.on_toggle(Message::GlitchControlToggled)
        } else {
            glitch_toggle
        };

        container(
            column![
                text(TITLE).size(24),
                pick_list(
                    OptionsPage::ALL,
                    Some(self.active_page()),
                    Message::PageChanged,
                ),
                row![
                    pick_list(
                        DelayMode::ALL,
                        selected_delay_mode,
                        Message::DelayModeChanged,
                    ),
                    glitch_toggle,
                    glitch_input,
                ]
                .spacing(8),
                row![
                    pick_list(
                        NonlinearSolver::ALL,
                        selected_nonlinear_solver,
                        Message::NonlinearSolverChanged,
                    ),
                    text(if self.nonlinear_pwl_controls_enabled() {
                        "PWL controls enabled"
                    } else {
                        "PWL controls disabled"
                    }),
                ]
                .spacing(8),
                checkbox("Acceleration", self.working().performance.acceleration)
                    .on_toggle(Message::AccelerationToggled),
                row![
                    pick_list(
                        IntegrationMethod::ALL,
                        Some(integration_method),
                        Message::IntegrationMethodChanged,
                    ),
                    pick_list(
                        self.integration_orders(),
                        selected_order,
                        Message::IntegrationOrderChanged,
                    ),
                ]
                .spacing(8),
                text("ERC Matrix"),
                erc_rows,
                button("Reset Defaults").on_press(Message::ResetErcDefaults),
                button("Advanced...").on_press(Message::RequestAdvancedOptions),
                text(
                    self.validation_error()
                        .map_or_else(String::new, ToString::to_string)
                ),
                row![
                    button("OK").on_press(Message::Accept),
                    button("Cancel").on_press(Message::Cancel),
                ]
                .spacing(8),
            ]
            .spacing(10),
        )
        .padding(16)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }
}

#[cfg(test)]
mod analysis_options_tests;
