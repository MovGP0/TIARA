//! Durable panel controls. Live readings and lead corrections belong to the session.
use super::{Limits, Meter, Settings, range, sorting};

pub const DEFAULT_THRESHOLD: u8 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(from = "SavedProfile", rename_all = "camelCase")]
pub struct Profile {
    pub representation: Representation,
    pub angle: Angle,
    pub settings: Settings,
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
        Self {
            settings: saved.settings,
            representation: saved.representation,
            angle: saved.angle,
            threshold: saved.threshold,
            limits: saved.limits,
        }
    }
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            settings: Settings::default(),
            representation: Representation::default(),
            angle: Angle::default(),
            threshold: DEFAULT_THRESHOLD,
            limits: sorting::FACTORY,
        }
    }
}

impl Profile {
    /// # Errors
    /// Rejects invalid thresholds and count limits.
    pub fn validate(&self) -> Result<(), &'static str> {
        range::validate_threshold(self.threshold)?;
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
            representation: self.representation,
            angle: self.angle,
            threshold: self.threshold,
            limits: self.limits,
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
            representation: profile.representation,
            angle: profile.angle,
            threshold: profile.threshold,
            limits: profile.limits,
            ..Self::new(self.connection.clone())?
        };
        Ok(())
    }
}
