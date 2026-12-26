//! Continuity on an isolated passive port. The solver supplies the linear
//! driving-point resistance, so a 1 mA test produces V = I × R directly.

use super::{Meter, Mode, Reading, Settings};
use serde::Serialize;

const TEST_CURRENT_A: f64 = 0.001;

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Continuity {
    pub connected: bool,
    pub test_volts: f64,
}

impl Settings {
    /// # Errors
    /// The continuity threshold must be between 1 Ω and 2 kΩ inclusive.
    pub fn validate(self) -> Result<(), String> {
        self.trigger.unwrap_or_default().validate()?;
        if !self.valid_pair() {
            return Err(
                "Secondary measurement must use a compatible function on the same leads".into(),
            );
        }
        if let Some(value) = self.continuity_ohms
            && !(1..=2000).contains(&value)
        {
            return Err("Continuity threshold must be 1–2000 Ω".into());
        }
        Ok(())
    }
}

impl Meter {
    #[must_use]
    pub fn continuity(&self) -> Option<Continuity> {
        if self.settings.mode != Mode::Continuity {
            return None;
        }
        let Reading::Value { value, .. } = self.reading() else {
            return None;
        };
        Some(Continuity {
            connected: value <= f64::from(self.settings.continuity_ohms.unwrap_or(10)),
            test_volts: value * TEST_CURRENT_A,
        })
    }
}
