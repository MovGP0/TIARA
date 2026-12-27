//! Durable panel controls. Live readings and lead corrections belong to the session.
use super::{Function, Limits, Meter, Model, Secondary, Settings, range, sorting};

pub const DEFAULT_THRESHOLD: u8 = 10;

/// Equivalent circuit and secondary display recalled by a manual function.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Preference {
    pub model: Model,
    pub secondary: Secondary,
}

/// One independent set per instrument. Frequency remains common to AC modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Defaults {
    pub impedance: Preference,
    pub inductance: Preference,
    pub capacitance: Preference,
    pub resistance: Preference,
}

impl Default for Defaults {
    fn default() -> Self {
        Self {
            impedance: Preference::default(),
            inductance: Preference {
                model: Model::Series,
                secondary: Secondary::Quality,
            },
            capacitance: Preference {
                model: Model::Series,
                secondary: Secondary::Dissipation,
            },
            resistance: Preference::default(),
        }
    }
}

impl Defaults {
    pub(super) const fn slot(&mut self, function: Function) -> Option<&mut Preference> {
        match function {
            Function::Impedance => Some(&mut self.impedance),
            Function::Inductance => Some(&mut self.inductance),
            Function::Capacitance => Some(&mut self.capacitance),
            Function::Resistance => Some(&mut self.resistance),
            Function::Auto | Function::Esr | Function::Dcr => None,
        }
    }

    pub(super) const fn remember(&mut self, settings: Settings) {
        if let Some(slot) = self.slot(settings.function) {
            *slot = Preference {
                model: settings.model,
                secondary: settings.secondary,
            };
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(from = "SavedProfile", rename_all = "camelCase")]
pub struct Profile {
    pub representation: Representation,
    pub angle: Angle,
    pub settings: Settings,
    pub defaults: Defaults,
    /// Last confirmed limit bank and number, independent of live sorting.
    pub preferred_limit: sorting::LimitSet,
    pub threshold: u8,
    pub limits: [Limits; 16],
}

// Read profiles saved by the former handheld model, dropping hardware limits.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SavedProfile {
    #[serde(default)]
    pub representation: Representation,
    #[serde(default)]
    pub angle: Angle,
    pub settings: Settings,
    defaults: Option<Defaults>,
    #[serde(default)]
    preferred_limit: sorting::LimitSet,
    pub threshold: u8,
    #[serde(rename = "fixedRange")]
    _legacy: Option<u8>,
    pub limits: [Limits; 16],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Representation {
    #[default]
    Component,
    Rectangular,
    Polar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Angle {
    #[default]
    Deg,
    Rad,
    Gon,
}

impl From<SavedProfile> for Profile {
    fn from(saved: SavedProfile) -> Self {
        // Earlier profiles stored only one pair. Its active manual function
        // is the only one whose preferences can be recovered reliably.
        let defaults = saved.defaults.unwrap_or_else(|| {
            let mut defaults = Defaults::default();
            defaults.remember(saved.settings);
            defaults
        });
        Self {
            settings: saved.settings,
            defaults,
            representation: saved.representation,
            angle: saved.angle,
            threshold: saved.threshold,
            limits: saved.limits,
            preferred_limit: saved.preferred_limit,
        }
    }
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            settings: Settings::default(),
            defaults: Defaults::default(),
            representation: Representation::default(),
            angle: Angle::default(),
            threshold: DEFAULT_THRESHOLD,
            limits: sorting::FACTORY,
            preferred_limit: sorting::LimitSet::default(),
        }
    }
}

impl Profile {
    /// # Errors
    /// Rejects invalid thresholds, set numbers and count limits.
    pub fn validate(&self) -> Result<(), &'static str> {
        range::validate_threshold(self.threshold)?;
        self.preferred_limit.index()?;
        for limits in self.limits {
            limits.validate()?;
        }
        Ok(())
    }
}

impl Meter {
    #[must_use]
    pub const fn profile(&self) -> Profile {
        Profile {
            settings: self.settings,
            defaults: self.defaults,
            representation: self.representation,
            angle: self.angle,
            threshold: self.threshold,
            limits: self.limits,
            preferred_limit: self.preferred_limit,
        }
    }

    /// Restore the panel on its current terminals with fresh acquisition state.
    /// Pass the default profile to reset every control.
    ///
    /// # Errors
    /// An invalid profile leaves both the controls and live state intact.
    pub fn restore_profile(&mut self, profile: Profile) -> Result<(), &'static str> {
        profile.validate()?;
        *self = Self {
            settings: profile.settings,
            defaults: profile.defaults,
            representation: profile.representation,
            angle: profile.angle,
            threshold: profile.threshold,
            limits: profile.limits,
            preferred_limit: profile.preferred_limit,
            ..Self::new(self.connection.clone())?
        };
        Ok(())
    }
}
