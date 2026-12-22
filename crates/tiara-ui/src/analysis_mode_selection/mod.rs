//! The Analysis Mode Selection dialog, as `Analysis > Mode...` opens it.
//!
//! The mode is chosen at the top and the page below follows it: each mode but
//! `Single` brings its own settings, and `Single` brings none. The resource
//! names four pages and shows whichever the chosen mode calls for, which is
//! what the page control does here.

use iced::widget::{button, checkbox, column, container, radio, row, text, text_input};
use iced::{Element, Length};
use tiara_core::analysis_mode::Settings;
pub use tiara_core::analysis_mode::{Message, Mode, Stepping, SweepType, WorstCaseMethod};

use crate::shared::window_shell;

pub const TITLE: &str = "Analysis Mode Selection";
pub const SCREENSHOT: &str = "screenshots/Analysis_Mode_Selection.png";
pub const FORM_RESOURCE: &str = "AnalModeDlg";
pub const ORIGINAL_FUNCTION: Option<&str> = Some("01155200");
const STATUS: &str = "Analysis mode";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Window {
    settings: Settings,
}

impl Window {
    #[must_use]
    pub const fn mode(&self) -> Mode {
        self.settings.mode
    }

    #[must_use]
    pub const fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn update(&mut self, message: Message) {
        self.settings.update(message);
    }

    /// Builds the controls associated with `SCREENSHOT` and `FORM_RESOURCE`.
    /// `ORIGINAL_FUNCTION` preserves the recovered function connection.
    #[must_use]
    pub fn view(&self) -> Element<'_, Message> {
        let body = column![
            row![
                group("Current Mode", self.mode_choices()),
                column![
                    button("OK").on_press(Message::Accepted),
                    button("Cancel").on_press(Message::Cancelled),
                    button("Help").on_press(Message::HelpRequested),
                ]
                .spacing(4),
            ]
            .spacing(8),
            self.settings_page(),
        ]
        .spacing(6)
        .padding(8)
        .height(Length::Fill);

        window_shell::frame(
            TITLE,
            window_shell::empty_menu(),
            window_shell::empty_menu(),
            body.into(),
            STATUS,
        )
    }

    fn mode_choices(&self) -> Element<'_, Message> {
        let mut choices = column![].spacing(2);
        for mode in Mode::ALL {
            choices = choices.push(radio(
                mode.caption(),
                mode,
                Some(self.settings.mode),
                Message::ModeSelected,
            ));
        }
        choices.into()
    }

    /// The page the chosen mode calls for. `Single` calls for none.
    fn settings_page(&self) -> Element<'_, Message> {
        match self.settings.mode {
            Mode::Single => column![].height(Length::Fill).into(),
            Mode::TemperatureStepping => self.temperature_page(),
            Mode::ParameterStepping => self.parameter_page(),
            Mode::WorstCase => self.worst_case_page(),
            Mode::MonteCarlo => self.monte_carlo_page(),
        }
    }

    fn temperature_page(&self) -> Element<'_, Message> {
        let mut sweep = column![].spacing(2);
        for kind in SweepType::ALL {
            sweep = sweep.push(radio(
                kind.caption(),
                kind,
                Some(self.settings.sweep_type),
                Message::SweepTypeSelected,
            ));
        }

        group(
            "Temperature stepping",
            row![
                column![
                    field(
                        "Start temperature",
                        &self.settings.temperature_start,
                        Message::TemperatureStartChanged
                    ),
                    field(
                        "End temperature",
                        &self.settings.temperature_end,
                        Message::TemperatureEndChanged
                    ),
                    field(
                        "Number of cases",
                        &self.settings.temperature_cases,
                        Message::TemperatureCasesChanged
                    ),
                    checkbox(
                        "Separate cases in diagram",
                        self.settings.temperature_separate_views
                    )
                    .on_toggle(Message::TemperatureSeparateViewsToggled),
                ]
                .spacing(4),
                column![
                    group("Sweep type", sweep.into()),
                    button("Set List...").on_press(Message::EditListPressed),
                ]
                .spacing(4),
            ]
            .spacing(12)
            .into(),
        )
    }

    fn parameter_page(&self) -> Element<'_, Message> {
        group(
            "Parameter stepping",
            row![
                column![
                    radio(
                        "Combinational stepping",
                        Stepping::Combinational,
                        Some(self.settings.stepping),
                        Message::SteppingSelected
                    ),
                    radio(
                        "Parallel stepping",
                        Stepping::Parallel,
                        Some(self.settings.stepping),
                        Message::SteppingSelected
                    ),
                ]
                .spacing(4),
                checkbox(
                    "Separate cases in diagram",
                    self.settings.parameter_separate_views
                )
                .on_toggle(Message::ParameterSeparateViewsToggled),
            ]
            .spacing(12)
            .into(),
        )
    }

    fn worst_case_page(&self) -> Element<'_, Message> {
        let mut method = column![].spacing(2);
        for kind in WorstCaseMethod::ALL {
            method = method.push(radio(
                kind.caption(),
                kind,
                Some(self.settings.worst_case_method),
                Message::WorstCaseMethodSelected,
            ));
        }

        group(
            "Worst Case",
            row![
                column![
                    field(
                        "Number of cases",
                        &self.settings.worst_case_cases,
                        Message::WorstCaseCasesChanged
                    ),
                    checkbox("Draw nominal value", self.settings.worst_case_draw_nominal)
                        .on_toggle(Message::WorstCaseDrawNominalToggled),
                ]
                .spacing(4),
                group("Method", method.into()),
            ]
            .spacing(12)
            .into(),
        )
    }

    fn monte_carlo_page(&self) -> Element<'_, Message> {
        group(
            "Monte Carlo",
            row![
                column![
                    field(
                        "Percent of population",
                        &self.settings.monte_carlo_population,
                        Message::MonteCarloPopulationChanged
                    ),
                    field(
                        "Number of cases",
                        &self.settings.monte_carlo_cases,
                        Message::MonteCarloCasesChanged
                    ),
                ]
                .spacing(4),
                checkbox(
                    "Draw nominal values",
                    self.settings.monte_carlo_draw_nominal
                )
                .on_toggle(Message::MonteCarloDrawNominalToggled),
            ]
            .spacing(12)
            .into(),
        )
    }
}

/// A labelled box, which is what the resource draws its groups as.
fn group<'a>(caption: &'a str, inside: Element<'a, Message>) -> Element<'a, Message> {
    container(column![text(caption), inside].spacing(4))
        .padding(8)
        .into()
}

/// A label beside the value it names.
fn field<'a>(
    caption: &'a str,
    value: &'a str,
    on_input: impl Fn(String) -> Message + 'a,
) -> Element<'a, Message> {
    row![
        text(caption).width(Length::Fixed(140.0)),
        text_input("", value)
            .on_input(on_input)
            .width(Length::Fixed(90.0)),
    ]
    .spacing(8)
    .into()
}

#[cfg(test)]
mod analysis_mode_selection_tests;
