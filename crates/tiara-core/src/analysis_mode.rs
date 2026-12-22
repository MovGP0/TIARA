//! Shared state of the recovered Analysis Mode Selection window.
//!
//! Text is retained as entered. Dialog validation, acceptance, help and runtime
//! execution belong to the caller, not to a field-change message.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    #[default]
    Single,
    TemperatureStepping,
    ParameterStepping,
    WorstCase,
    MonteCarlo,
}

impl Mode {
    pub const ALL: [Self; 5] = [
        Self::Single,
        Self::TemperatureStepping,
        Self::ParameterStepping,
        Self::WorstCase,
        Self::MonteCarlo,
    ];

    #[must_use]
    pub const fn caption(self) -> &'static str {
        match self {
            Self::Single => "Single",
            Self::TemperatureStepping => "Temperature stepping",
            Self::ParameterStepping => "Parameter stepping",
            Self::WorstCase => "Worst Case",
            Self::MonteCarlo => "Monte Carlo",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
#[repr(usize)]
pub enum SweepType {
    #[default]
    Linear,
    Logarithmic,
    List,
}

impl SweepType {
    pub const ALL: [Self; 3] = [Self::Linear, Self::Logarithmic, Self::List];

    #[must_use]
    pub const fn caption(self) -> &'static str {
        const CAPTIONS: [&str; 3] = ["Linear", "Logarithmic", "List"];
        CAPTIONS[self as usize]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Stepping {
    #[default]
    Combinational,
    Parallel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum WorstCaseMethod {
    #[default]
    Stochastic,
    Analytic,
}

impl WorstCaseMethod {
    pub const ALL: [Self; 2] = [Self::Stochastic, Self::Analytic];

    #[must_use]
    pub const fn caption(self) -> &'static str {
        match self {
            Self::Stochastic => "Stochastic",
            Self::Analytic => "Analytic",
        }
    }
}

#[allow(
    clippy::struct_excessive_bools,
    reason = "The reference pages retain independent display and nominal-value switches."
)]
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Settings {
    pub mode: Mode,
    pub temperature_start: String,
    pub temperature_end: String,
    pub temperature_cases: String,
    pub temperature_separate_views: bool,
    pub sweep_type: SweepType,
    pub stepping: Stepping,
    pub parameter_separate_views: bool,
    pub worst_case_cases: String,
    pub worst_case_draw_nominal: bool,
    pub worst_case_method: WorstCaseMethod,
    pub monte_carlo_population: String,
    pub monte_carlo_cases: String,
    pub monte_carlo_draw_nominal: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(
    tag = "type",
    content = "value",
    rename_all = "camelCase",
    deny_unknown_fields
)]
pub enum Message {
    ModeSelected(Mode),
    TemperatureStartChanged(String),
    TemperatureEndChanged(String),
    TemperatureCasesChanged(String),
    TemperatureSeparateViewsToggled(bool),
    SweepTypeSelected(SweepType),
    SteppingSelected(Stepping),
    ParameterSeparateViewsToggled(bool),
    WorstCaseCasesChanged(String),
    WorstCaseDrawNominalToggled(bool),
    WorstCaseMethodSelected(WorstCaseMethod),
    MonteCarloPopulationChanged(String),
    MonteCarloCasesChanged(String),
    MonteCarloDrawNominalToggled(bool),
    EditListPressed,
    Accepted,
    Cancelled,
    HelpRequested,
}

impl Settings {
    /// Preserves the reference field updates and command no-ops. A mode change
    /// selects a page; it does not clear the values of another page.
    pub fn update(&mut self, message: Message) {
        match message {
            Message::ModeSelected(mode) => self.mode = mode,
            Message::TemperatureStartChanged(value) => self.temperature_start = value,
            Message::TemperatureEndChanged(value) => self.temperature_end = value,
            Message::TemperatureCasesChanged(value) => self.temperature_cases = value,
            Message::TemperatureSeparateViewsToggled(on) => self.temperature_separate_views = on,
            Message::SweepTypeSelected(kind) => self.sweep_type = kind,
            Message::SteppingSelected(stepping) => self.stepping = stepping,
            Message::ParameterSeparateViewsToggled(on) => self.parameter_separate_views = on,
            Message::WorstCaseCasesChanged(value) => self.worst_case_cases = value,
            Message::WorstCaseDrawNominalToggled(on) => self.worst_case_draw_nominal = on,
            Message::WorstCaseMethodSelected(method) => self.worst_case_method = method,
            Message::MonteCarloPopulationChanged(value) => self.monte_carlo_population = value,
            Message::MonteCarloCasesChanged(value) => self.monte_carlo_cases = value,
            Message::MonteCarloDrawNominalToggled(on) => self.monte_carlo_draw_nominal = on,
            Message::EditListPressed
            | Message::Accepted
            | Message::Cancelled
            | Message::HelpRequested => {}
        }
    }
}

#[cfg(test)]
mod tests;
