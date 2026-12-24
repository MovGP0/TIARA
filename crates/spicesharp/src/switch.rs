//! Hard, finite-resistance switches. Controls are signed and the two
//! hysteresis boundaries belong to the hold band.
use crate::{Circuit, Element, Error, MIN_RESISTANCE};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwitchControl<'a> {
    /// Positive and negative control nodes.
    Voltage(&'a str, &'a str),
    /// Positive current enters the positive terminal of this voltage source.
    Current(&'a str),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SwitchModel {
    /// Threshold in volts or amperes.
    pub threshold: f64,
    /// Nonnegative half-width of the hold band, in the same units.
    pub hysteresis: f64,
    pub on_resistance: f64,
    pub off_resistance: f64,
}

impl Default for SwitchModel {
    fn default() -> Self {
        Self {
            threshold: 0.,
            hysteresis: 0.,
            on_resistance: 1.,
            off_resistance: 1e12,
        }
    }
}
impl SwitchModel {
    #[must_use]
    pub const fn valid(self) -> bool {
        self.hysteresis >= 0.
            && (self.threshold + self.hysteresis).is_finite()
            && (self.threshold - self.hysteresis).is_finite()
            && self.on_resistance.is_finite()
            && self.on_resistance >= MIN_RESISTANCE
            && self.off_resistance.is_finite()
            && self.off_resistance >= MIN_RESISTANCE
    }
    pub(super) const fn next(self, control: f64, previous: bool) -> bool {
        if control > self.threshold + self.hysteresis {
            true
        } else if control < self.threshold - self.hysteresis {
            false
        } else {
            previous
        }
    }
    pub(super) const fn resistance(self, on: bool) -> f64 {
        if on {
            self.on_resistance
        } else {
            self.off_resistance
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Switch<'a> {
    pub control: SwitchControl<'a>,
    pub model: SwitchModel,
    /// Initial memory used when the first bias lies inside the band.
    pub initially_on: bool,
}

/// Accepted switch memory, owned so it survives a companion circuit rebuild.
#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct SwitchStates(pub(super) BTreeMap<String, bool>);

impl SwitchStates {
    /// # Errors
    /// The named switch must be present in the solution.
    pub fn is_on(&self, name: &str) -> Result<bool, Error> {
        self.0
            .get(name)
            .copied()
            .ok_or_else(|| Error::Unknown(name.into()))
    }

    pub(super) fn check(&self, other: &Self) -> Result<(), Error> {
        if self.0.keys().eq(other.0.keys()) {
            Ok(())
        } else {
            Err(Error::InvalidValue("switch history".into()))
        }
    }
}

impl Circuit<'_> {
    /// Restore the accepted switch states before solving a rebuilt circuit.
    ///
    /// # Errors
    /// The switch names must agree exactly with this circuit.
    pub fn restore_switches(&mut self, accepted: &SwitchStates) -> Result<(), Error> {
        self.initial_switches.check(accepted)?;
        self.initial_switches.clone_from(accepted);
        Ok(())
    }
}

pub fn bind(devices: &[crate::Device<'_>]) -> Result<SwitchStates, Error> {
    let mut result = SwitchStates::default();
    for device in devices {
        if let Element::Switch(part) = device.element {
            if let SwitchControl::Current(name) = part.control
                && !devices
                    .iter()
                    .any(|d| d.name == name && matches!(d.element, Element::Voltage(_)))
            {
                return Err(Error::InvalidControl(name.into()));
            }
            result.0.insert(device.name.to_owned(), part.initially_on);
        }
    }
    Ok(result)
}
