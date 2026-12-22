//! Recovered Interactive Options fields and ordered settings commit.
//! The host owns the dialog lifetime, shared settings and runtime adapter.

use std::fmt;

use crate::numeric_format::{format_display_value, parse_engineering_number};

pub const HELP_CONTEXT: u32 = 0x48e;
const MINIMUM_FLOAT_EDIT_VALUE: f64 = -1.0e50;
const MAXIMUM_FLOAT_EDIT_VALUE: f64 = 1.0e50;
pub const TRANSIENT_MODES: [&str; 3] = [
    "Calculate operating point",
    "Use initial conditions",
    "Zero initial values",
];

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct InteractiveModeSettings {
    pub simulation_time_unit: f64,
    pub animation_time_unit: f64,
    pub single_shot_end_time: f64,
    pub sound_enabled: bool,
    pub transient_initial_value_mode: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum TimeField {
    SimulationTimeUnit,
    AnimationTimeUnit,
    SingleShotEndTime,
}

impl fmt::Display for TimeField {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        const LABELS: [&str; 3] = [
            "Simulation time unit",
            "Animation time unit",
            "Single-shot end time",
        ];
        formatter.write_str(LABELS[*self as usize])
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommitError {
    InvalidTime { field: TimeField, message: String },
    RuntimeRefresh(String),
}

impl fmt::Display for CommitError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTime { field, message } => write!(formatter, "{field}: {message}"),
            Self::RuntimeRefresh(message) => formatter.write_str(message),
        }
    }
}

impl std::error::Error for CommitError {}

pub trait FloatEditorParser {
    /// # Errors
    ///
    /// Returns a field-specific conversion, range, or callback error.
    fn parse(&mut self, field: TimeField, source: &str) -> Result<f64, String>;
}

#[derive(Debug, Clone, Copy, Default)]
pub struct StandardFloatEditorParser;

impl FloatEditorParser for StandardFloatEditorParser {
    fn parse(&mut self, _field: TimeField, source: &str) -> Result<f64, String> {
        let value = parse_engineering_number(source).map_err(|error| error.to_string())?;
        if value.is_finite()
            && (MINIMUM_FLOAT_EDIT_VALUE..=MAXIMUM_FLOAT_EDIT_VALUE).contains(&value)
        {
            Ok(value)
        } else {
            Err("value is outside the FloatEdit range".to_owned())
        }
    }
}

pub trait RuntimeTimingRefresher {
    /// # Errors
    ///
    /// Returns the active runtime timing-update error after options are stored.
    fn refresh(
        &mut self,
        simulation_time_unit: f64,
        animation_time_unit: f64,
    ) -> Result<(), String>;
}

#[derive(Debug, Clone, Copy, Default)]
pub struct InactiveRuntime;

impl RuntimeTimingRefresher for InactiveRuntime {
    fn refresh(
        &mut self,
        _simulation_time_unit: f64,
        _animation_time_unit: f64,
    ) -> Result<(), String> {
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Fields {
    pub simulation_time_unit_text: String,
    pub animation_time_unit_text: String,
    pub single_shot_end_time_text: String,
    pub sound_enabled: bool,
    pub transient_mode_index: Option<usize>,
}

impl From<&InteractiveModeSettings> for Fields {
    /// Recovered `FormCreate`, `FUN_01b7ce00` / `0x01B7CE00`.
    fn from(settings: &InteractiveModeSettings) -> Self {
        Self {
            simulation_time_unit_text: format_display_value(settings.simulation_time_unit, 6),
            animation_time_unit_text: format_display_value(settings.animation_time_unit, 6),
            single_shot_end_time_text: format_display_value(settings.single_shot_end_time, 6),
            sound_enabled: settings.sound_enabled,
            transient_mode_index: Some(
                (usize::from(settings.transient_initial_value_mode) + TRANSIENT_MODES.len() - 1)
                    % TRANSIENT_MODES.len(),
            ),
        }
    }
}

impl Fields {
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
        settings.simulation_time_unit = parse_time(
            parser,
            TimeField::SimulationTimeUnit,
            &self.simulation_time_unit_text,
        )?;
        settings.animation_time_unit = parse_time(
            parser,
            TimeField::AnimationTimeUnit,
            &self.animation_time_unit_text,
        )?;
        settings.single_shot_end_time = parse_time(
            parser,
            TimeField::SingleShotEndTime,
            &self.single_shot_end_time_text,
        )?;
        settings.sound_enabled = self.sound_enabled;
        settings.transient_initial_value_mode = self.transient_mode_index.map_or(0, |index| {
            u8::try_from((index % TRANSIENT_MODES.len() + 1) % TRANSIENT_MODES.len())
                .unwrap_or_default()
        });

        refresher
            .refresh(settings.simulation_time_unit, settings.animation_time_unit)
            .map_err(CommitError::RuntimeRefresh)
    }
}

fn parse_time(
    parser: &mut impl FloatEditorParser,
    field: TimeField,
    source: &str,
) -> Result<f64, CommitError> {
    parser
        .parse(field, source)
        .map_err(|message| CommitError::InvalidTime { field, message })
}

#[cfg(test)]
mod tests;
