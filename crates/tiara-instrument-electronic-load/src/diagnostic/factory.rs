//! Check the steady-state response to a fixed load.
//!
//! Figure 2-40 of the [DL3000 user guide](https://www.rigol.com/dam/global/downloads/brochures/en/user-manual/dc-load/DL3000_UserGuide_EN.pdf#page=97)
//! shows the voltage window for a constant-current setpoint.

use super::{Action, Mode, Phase, Range, Reading, TestState, classify};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "The four independent prompt and sound switches are part of the persisted instrument profile."
)]
pub struct Factory {
    pub mode: Mode,
    pub value: f64,
    pub minimum: f64,
    pub maximum: f64,
    pub pass_tip: bool,
    pub fail_tip: bool,
    pub pass_sound: bool,
    pub fail_sound: bool,
}

impl Factory {
    pub(super) fn validate(self, range: Range) -> Result<(), String> {
        let response = match self.mode {
            Mode::Cc => Mode::Cv,
            Mode::Cv => Mode::Cc,
            _ => return Err("The factory test requires CC or CV".into()),
        };
        range.validate(self.mode, self.value)?;
        Range::Auto.validate(response, self.minimum)?;
        Range::Auto.validate(response, self.maximum)?;
        if self.minimum > self.maximum {
            return Err("Factory minimum must not exceed the maximum".into());
        }
        Ok(())
    }

    pub(super) fn sample(self, state: &mut TestState, reading: Reading) -> Action {
        let measured = if self.mode == Mode::Cc {
            reading.volts
        } else {
            reading.amperes
        };
        state.phase = Phase::Running;
        state.measured = Some(measured);
        state.reason = Some(classify(measured, self.minimum, self.maximum));
        Action::Continue
    }
}
