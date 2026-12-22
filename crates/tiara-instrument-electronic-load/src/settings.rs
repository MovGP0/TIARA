use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    Cc,
    Cv,
    Cr,
    Cp,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Settings {
    pub mode: Mode,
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
        if self.dynamic
            && (self.mode != Mode::Cc
                || self.high_amperes < self.amperes
                || self.low_seconds + self.high_seconds < 1.0 / 15_000.0
                || (self.high_amperes - self.amperes) / self.slew_amperes_per_second
                    > self.low_seconds.min(self.high_seconds))
        {
            return Err("Choose CC and allow enough time for both current transitions".into());
        }
        Ok(())
    }

    pub(crate) fn current(self, elapsed_ps: u64) -> f64 {
        if !self.dynamic {
            return self.amperes;
        }
        // Quantize both boundaries once on the same picosecond clock.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let [low, high] = [self.low_seconds, self.high_seconds].map(|s| (s * 1e12).round() as u64);
        let phase = elapsed_ps % (low + high);
        #[allow(clippy::cast_precision_loss)]
        let transition = |ps: u64| (ps as f64 / 1e12) * self.slew_amperes_per_second;
        if elapsed_ps < low {
            self.amperes
        } else if phase < low {
            (self.high_amperes - transition(phase)).max(self.amperes)
        } else {
            (self.amperes + transition(phase - low)).min(self.high_amperes)
        }
    }
}
