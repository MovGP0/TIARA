use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    Cc,
    Cv,
    Cr,
    Cp,
}

use crate::{Program, Test, program};

/// Auto preserves the full span of profiles saved before explicit ranges.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Range {
    #[default]
    Auto,
    Low,
    High,
}

impl Range {
    /// # Errors
    /// The programmed level must be representable in the selected range.
    pub fn validate(self, mode: Mode, value: f64) -> Result<(), String> {
        let span = match (mode, self) {
            (Mode::Cc, Self::Low) => 0.0..=4.0,
            (Mode::Cc, _) => 0.0..=40.0,
            (Mode::Cv, Self::Low) => 0.0..=15.0,
            (Mode::Cv, _) => 0.0..=150.0,
            (Mode::Cr, Self::Low) => 0.08..=15.0,
            (Mode::Cr, Self::High) => 2.0..=15_000.0,
            (Mode::Cr, Self::Auto) => 0.08..=15_000.0,
            (Mode::Cp, _) => 0.0..=200.0,
        };
        if !span.contains(&value) {
            return Err(format!(
                "Load {mode:?} value must be in {span:?} for the selected range"
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Settings {
    pub mode: Mode,
    #[serde(default)]
    pub range: Range,
    /// Optional positive static CC slew in amperes per second.
    #[serde(default)]
    pub static_slew: Option<f64>,
    #[serde(default)]
    pub remote_sense: bool,
    #[serde(default)]
    pub von_volts: f64,
    #[serde(default)]
    pub von_latch: bool,
    #[serde(default)]
    pub program: Program,
    #[serde(default)]
    pub test: Option<Test>,
    pub amperes: f64,
    pub volts: f64,
    pub ohms: f64,
    pub watts: f64,
    pub ovp_volts: Option<f64>,
    pub ocp_amperes: Option<f64>,
    pub opp_watts: Option<f64>,
    pub dynamic: bool,
    pub high_amperes: f64,
    pub low_seconds: f64,
    pub high_seconds: f64,
    pub slew_amperes_per_second: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            mode: Mode::Cc,
            range: Range::Auto,
            static_slew: None,
            remote_sense: false,
            von_volts: 0.0,
            von_latch: false,
            program: Program::default(),
            test: None,
            amperes: 1.0,
            volts: 5.0,
            ohms: 10.0,
            watts: 5.0,
            ovp_volts: None,
            ocp_amperes: None,
            opp_watts: None,
            dynamic: false,
            high_amperes: 2.0,
            low_seconds: 0.001,
            high_seconds: 0.001,
            slew_amperes_per_second: 2.5e6,
        }
    }
}

impl Settings {
    /// # Errors
    /// The setpoints must fit the input ratings and both current steps
    /// must accommodate the configured slew.
    pub fn validate(&self) -> Result<(), String> {
        if !(0.0..=40.0).contains(&self.amperes)
            || !(0.0..=40.0).contains(&self.high_amperes)
            || !(0.0..=150.0).contains(&self.volts)
            || !(0.08..=15_000.0).contains(&self.ohms)
            || !(0.0..=200.0).contains(&self.watts)
        {
            return Err("Electronic load setpoint outside rated limits".into());
        }
        let invalid =
            |value: Option<f64>, limit: f64| value.is_some_and(|x| !(x > 0.0 && x <= limit));
        if invalid(self.ovp_volts, 150.0)
            || invalid(self.ocp_amperes, 40.0)
            || invalid(self.opp_watts, 200.0)
        {
            return Err("Invalid load protection threshold".into());
        }
        if !(1e-6..=500.0).contains(&self.low_seconds)
            || !(1e-6..=500.0).contains(&self.high_seconds)
            || !(1e3..=2.5e6).contains(&self.slew_amperes_per_second)
        {
            return Err("Invalid load timing or slew".into());
        }

        if !(0.0..=150.0).contains(&self.von_volts) {
            return Err("Starting voltage must be between 0 and 150 V".into());
        }
        if self
            .static_slew
            .is_some_and(|s| !(1e3..=2.5e6).contains(&s))
        {
            return Err("Static CC slew must be between 1000 and 2500000 A/s".into());
        }
        if let Some(test) = self.test {
            if self.programmed() {
                return Err("Stop the load program before choosing a test".into());
            }
            return test.validate(self.range);
        }
        if self.program.list.is_none() {
            self.range.validate(self.mode, self.value())?;
            if self.dynamic {
                self.range.validate(Mode::Cc, self.high_amperes)?;
            }
        }
        program::validate(self)
    }

    pub(crate) const fn value(&self) -> f64 {
        match self.mode {
            Mode::Cc => self.amperes,
            Mode::Cv => self.volts,
            Mode::Cr => self.ohms,
            Mode::Cp => self.watts,
        }
    }

    pub(crate) const fn programmed(&self) -> bool {
        self.dynamic || self.program.list.is_some()
    }

    pub(crate) const fn gated(&self) -> bool {
        self.von_volts > 0.0
            && match self.test {
                Some(Test::Charger { .. } | Test::Factory(_)) => false,
                Some(_) => true,
                None => !self.programmed() && matches!(self.mode, Mode::Cc | Mode::Cr),
            }
    }
}
