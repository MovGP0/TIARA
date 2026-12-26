//! Ideal ground-referenced pod outputs. The two banks share voltage controls.

use crate::{Protocol, PulseLevel};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Bank {
    Digital,
    Analog,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Pod {
    pub bank: Bank,
    pub digital_on: bool,
    pub analog_on: bool,
    pub digital_v: f64,
    pub analog_v: f64,
    pub rs232_v: f64,
}

impl Default for Pod {
    fn default() -> Self {
        Self {
            bank: Bank::Digital,
            digital_on: true,
            analog_on: true,
            digital_v: 3.3,
            analog_v: 3.3,
            rs232_v: 3.3,
        }
    }
}

impl Pod {
    /// Apply the instrument's linked voltage adjustment when one control moves.
    /// Whole profiles (both fields changed) are checked by settings validation.
    pub fn link_edit(&mut self, previous: Self) {
        if self.digital_v.to_bits() != previous.digital_v.to_bits()
            && self.analog_v.to_bits() == previous.analog_v.to_bits()
        {
            self.analog_v = self.digital_v;
        } else if self.analog_v > 4.2
            && self.analog_v.to_bits() != previous.analog_v.to_bits()
            && self.digital_v.to_bits() == previous.digital_v.to_bits()
        {
            self.digital_v = self.analog_v * 0.375;
        }
    }

    pub(super) fn validate(self) -> Result<(), String> {
        if !(1.4..=4.2).contains(&self.digital_v)
            || !(1.4..=4.9).contains(&self.analog_v)
            || !(2.0..=4.5).contains(&self.rs232_v)
        {
            return Err(
                "Use 1.4–4.2 V digital, 1.4–4.9 V analog or 2–4.5 V RS232 magnitude".into(),
            );
        }
        if self.analog_v > 4.2 && (-0.375_f64).mul_add(self.analog_v, self.digital_v).abs() > 1e-12
        {
            return Err("Above 4.2 V set digital voltage to 3/8 of analog voltage".into());
        }
        Ok(())
    }

    /// RS232 always uses the bipolar analog output, regardless of remembered bank.
    #[must_use]
    pub const fn enabled(self, protocol: Protocol) -> bool {
        if matches!(protocol, Protocol::Rs232 { .. }) || matches!(self.bank, Bank::Analog) {
            self.analog_on
        } else {
            self.digital_on
        }
    }

    /// Map an ideal logic level to volts. A released output has no voltage constraint.
    ///
    /// # Errors
    /// An unknown logic state has no unique voltage for a transient solve.
    pub fn voltage(self, protocol: Protocol, level: PulseLevel) -> Result<Option<f64>, String> {
        self.validate()?;
        if !self.enabled(protocol) || level == PulseLevel::HighImpedance {
            return Ok(None);
        }
        let high = match level {
            PulseLevel::High => true,
            PulseLevel::Low => false,
            _ => return Err("X has no defined voltage. Use digital events or replace X".into()),
        };
        Ok(Some(if matches!(protocol, Protocol::Rs232 { .. }) {
            if high { -self.rs232_v } else { self.rs232_v }
        } else if !high {
            0.
        } else if self.bank == Bank::Analog {
            self.analog_v
        } else {
            self.digital_v
        }))
    }
}
