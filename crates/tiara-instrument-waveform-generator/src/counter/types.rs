use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CounterMeasure {
    #[default]
    Frequency,
    Period,
    Duty,
    PositiveWidth,
    NegativeWidth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CounterCoupling {
    #[default]
    Ac,
    Dc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CounterDisplay {
    #[default]
    Digital,
    Curve,
}

/// Counter input conditioning and gate preferences. Run state and samples
/// are deliberately separate from saved generator settings.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct CounterSettings {
    /// None selects automatic gate sizing from the previous observation.
    pub gate_seconds: Option<f64>,
    pub measure: CounterMeasure,
    pub coupling: CounterCoupling,
    pub level_volts: f64,
    pub sensitivity_percent: f64,
    pub hf_suppression: bool,
    pub statistics: bool,
    pub display: CounterDisplay,
}

impl Default for CounterSettings {
    fn default() -> Self {
        Self {
            gate_seconds: Some(0.00131),
            measure: CounterMeasure::Frequency,
            coupling: CounterCoupling::Ac,
            level_volts: 0.,
            sensitivity_percent: 25.,
            hf_suppression: false,
            statistics: false,
            display: CounterDisplay::Digital,
        }
    }
}

impl CounterSettings {
    /// # Errors
    /// Requires a valid trigger level, sensitivity and gate on the circuit clock.
    pub fn validate(self) -> Result<(), String> {
        if self
            .gate_seconds
            .is_some_and(|s| !(0.001..=100.).contains(&s))
        {
            return Err("Select Auto or a counter gate from 1 ms to 100 s".into());
        }
        if !(-2.5..=2.5).contains(&self.level_volts)
            || !(0.0..=100.).contains(&self.sensitivity_percent)
        {
            return Err(
                "Use a counter level from −2.5 to 2.5 V and a sensitivity from 0 to 100%".into(),
            );
        }
        Ok(())
    }

    pub(super) fn initial_gate(self) -> u64 {
        // Validated range 1e9..=1e14 ps, below the binary64 integer limit.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        self.gate_seconds
            .map_or(super::PRESETS[0], |s| (s * 1e12).round() as u64)
    }

    pub(super) fn input_changed(self, previous: Self) -> bool {
        self.gate_seconds != previous.gate_seconds
            || self.coupling != previous.coupling
            || self.level_volts.to_bits() != previous.level_volts.to_bits()
            || self.sensitivity_percent.to_bits() != previous.sensitivity_percent.to_bits()
            || self.hf_suppression != previous.hf_suppression
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CounterControl {
    Run,
    Single,
    Stop,
    Off,
    Clear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CounterState {
    #[default]
    Off,
    Run,
    Single,
    Stop,
}

/// Mean cycle timing over the same set of complete periods.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CounterReading {
    pub frequency_hz: f64,
    pub period_seconds: f64,
    pub duty_percent: f64,
    pub positive_seconds: f64,
    pub negative_seconds: f64,
}

impl CounterReading {
    pub(super) const fn value(self, measure: CounterMeasure) -> f64 {
        match measure {
            CounterMeasure::Frequency => self.frequency_hz,
            CounterMeasure::Period => self.period_seconds,
            CounterMeasure::Duty => self.duty_percent,
            CounterMeasure::PositiveWidth => self.positive_seconds,
            CounterMeasure::NegativeWidth => self.negative_seconds,
        }
    }
}

/// Population statistics since the last reset and the latest 128 values.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CounterStatistics {
    pub count: u64,
    pub min: f64,
    pub max: f64,
    pub mean: f64,
    pub deviation: f64,
    pub history: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CounterPanel {
    pub state: CounterState,
    pub connected: bool,
    pub gate_seconds: f64,
    pub reading: Option<CounterReading>,
    /// End of the last completed gate, even if it contained no full periods.
    pub at_ps: Option<u64>,
    pub statistics: Option<CounterStatistics>,
}
