#![expect(
    clippy::empty_enums,
    reason = "Serde generates empty field enums for fieldless command objects"
)]

//! View > Options, from main's Drawing Preferences window and modal handlers.

use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

static NEXT_SESSION: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[repr(u8)]
pub enum DrawingType {
    LinearLinear = 0,
    LogarithmicLinear = 1,
    Bode = 2,
    AmplitudeAndPhase = 3,
    Fourier = 5,
}

impl DrawingType {
    const ALL: [Self; 5] = [
        Self::LinearLinear,
        Self::LogarithmicLinear,
        Self::Bode,
        Self::AmplitudeAndPhase,
        Self::Fourier,
    ];

    const fn label(self) -> &'static str {
        match self {
            Self::LinearLinear => "Lin-Lin",
            Self::LogarithmicLinear => "Log-Lin",
            Self::Bode => "Bode",
            Self::AmplitudeAndPhase => "Amplitude & Phase",
            Self::Fourier => "Fourier",
        }
    }

    fn preset(self) -> DrawingControls {
        let mut controls = DrawingControls::from_preferences(&Preferences::default());
        controls.drawing_type = self;
        if matches!(self, Self::Bode | Self::AmplitudeAndPhase | Self::Fourier) {
            "10000".clone_into(&mut controls.left_limit);
            "1000000".clone_into(&mut controls.right_limit);
            "Hz".clone_into(&mut controls.parameter_unit);
            "dB|deg".clone_into(&mut controls.result_unit);
            "s".clone_into(&mut controls.parameter_name);
        }
        controls
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct DrawingTypeChoice {
    pub value: DrawingType,
    pub label: &'static str,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DrawingControls {
    pub drawing_type: DrawingType,
    pub parameter_unit: String,
    pub result_unit: String,
    pub parameter_name: String,
    pub result_name: String,
    pub left_limit: String,
    pub right_limit: String,
    pub subdivisions: String,
}

impl DrawingControls {
    fn from_preferences(preferences: &Preferences) -> Self {
        Self {
            drawing_type: preferences.drawing_type,
            parameter_unit: preferences.parameter_unit.clone(),
            result_unit: preferences.result_unit.clone(),
            parameter_name: preferences.parameter_name.clone(),
            result_name: preferences.result_name.clone(),
            left_limit: preferences.left_limit.to_string(),
            right_limit: preferences.right_limit.to_string(),
            subdivisions: preferences.subdivisions.to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Preferences {
    drawing_type: DrawingType,
    parameter_unit: String,
    result_unit: String,
    parameter_name: String,
    result_name: String,
    left_limit: f64,
    right_limit: f64,
    subdivisions: i32,
    retained_settings: Vec<u8>,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            drawing_type: DrawingType::LinearLinear,
            parameter_unit: "s".into(),
            result_unit: "V".into(),
            parameter_name: "t".into(),
            result_name: "Out".into(),
            left_limit: 0.0,
            right_limit: 0.000_02,
            subdivisions: 100,
            retained_settings: Vec::new(),
        }
    }
}

#[derive(Debug, Default)]
struct Owner {
    active_type: u8,
    preferences: Preferences,
}

#[derive(Debug)]
struct Session {
    id: String,
    staging: Preferences,
    controls: DrawingControls,
}

impl Session {
    fn info(&self) -> DrawingPreferencesInfo {
        DrawingPreferencesInfo {
            session: self.id.clone(),
            controls: self.controls.clone(),
            choices: DrawingType::ALL.map(|value| DrawingTypeChoice {
                value,
                label: value.label(),
            }),
            limits_enabled: self.controls.drawing_type != DrawingType::Fourier,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DrawingPreferencesInfo {
    pub session: String,
    pub controls: DrawingControls,
    pub choices: [DrawingTypeChoice; 5],
    pub limits_enabled: bool,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum DrawingPreferencesAction {
    Mode { value: DrawingType },
    Defaults {},
    Accept { controls: DrawingControls },
    Cancel {},
}

#[derive(Debug, Serialize)]
pub struct DrawingPreferencesReply {
    pub info: Option<DrawingPreferencesInfo>,
    pub error: Option<String>,
}

/// One application-owned drawing owner. It does not own a circuit or plot.
#[derive(Debug, Default)]
pub struct DrawingPreferencesState {
    owner: Owner,
    active: Option<Session>,
}

impl DrawingPreferencesState {
    pub fn open(&mut self) -> DrawingPreferencesInfo {
        let staging = self.owner.preferences.clone();
        let active = Session {
            id: format!("drawing-{}", NEXT_SESSION.fetch_add(1, Ordering::Relaxed)),
            controls: DrawingControls::from_preferences(&staging),
            staging,
        };
        let info = active.info();
        self.active = Some(active);
        info
    }

    /// Applies one modal action. A failed OK includes the first numeric error
    /// and vetoes that close request; the next attempt can validate again.
    /// # Errors
    /// Rejects requests for a closed or replaced dialog.
    pub fn change(
        &mut self,
        id: &str,
        action: DrawingPreferencesAction,
    ) -> Result<DrawingPreferencesReply, String> {
        let active = self
            .active
            .as_mut()
            .filter(|active| active.id == id)
            .ok_or("This Drawing Preferences dialog is no longer open.")?;
        let mut error = None;
        match action {
            DrawingPreferencesAction::Mode { value } => active.controls = value.preset(),
            DrawingPreferencesAction::Defaults {} => {
                let retained_settings = std::mem::take(&mut active.staging.retained_settings);
                active.staging = Preferences {
                    retained_settings,
                    ..Preferences::default()
                };
                active.controls = DrawingControls::from_preferences(&active.staging);
                self.owner.active_type = 0;
            }
            DrawingPreferencesAction::Accept { controls } => {
                active.controls = controls;
                validate(active, &mut error);
                if error.is_none() {
                    self.owner.preferences.clone_from(&active.staging);
                    self.active = None;
                }
            }
            DrawingPreferencesAction::Cancel {} => self.active = None,
        }
        Ok(DrawingPreferencesReply {
            info: self.active.as_ref().map(Session::info),
            error,
        })
    }
}

fn validate(active: &mut Session, error: &mut Option<String>) {
    let controls = &active.controls;
    let staging = &mut active.staging;
    staging.drawing_type = controls.drawing_type;
    parse_control(
        &controls.left_limit,
        "Left limit is not a valid number.",
        &mut staging.left_limit,
        error,
    );
    parse_control(
        &controls.right_limit,
        "Right limit is not a valid number.",
        &mut staging.right_limit,
        error,
    );
    staging.parameter_unit = controls.parameter_unit.chars().take(40).collect();
    staging.result_unit = controls.result_unit.chars().take(40).collect();
    staging.parameter_name = controls.parameter_name.chars().take(40).collect();
    staging.result_name = controls.result_name.chars().take(40).collect();
    parse_control(
        &controls.subdivisions,
        "Interval subdivision is not a valid integer.",
        &mut staging.subdivisions,
        error,
    );
}

fn parse_control<T: std::str::FromStr>(
    text: &str,
    message: &str,
    value: &mut T,
    error: &mut Option<String>,
) {
    match text.parse() {
        Ok(parsed) => *value = parsed,
        Err(_) => {
            error.get_or_insert_with(|| message.into());
        }
    }
}

#[cfg(feature = "desktop")]
mod interpreter;

#[cfg(test)]
#[path = "drawing_preferences_tests.rs"]
mod tests;
