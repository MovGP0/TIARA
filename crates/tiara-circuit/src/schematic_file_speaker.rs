//! Resistance and I/O state in saved `TSpeaker` components.

use super::properties::{self, NominalValue, SavedScalar};
use crate::global_parameters::Bindings;

pub const TAG: u16 = 0x0201 + crate::stock_components::SPEAKER;
const LAYOUT: &str = "its native speaker property layout is incomplete or unsupported";

/// The audio output assigned to a speaker by its saved I/O state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SpeakerChannel {
    Mono,
    Left,
    Right,
}

#[derive(Debug, Clone)]
pub struct Model {
    resistance: SavedScalar,
    pub(crate) channel: Option<SpeakerChannel>,
}

impl Model {
    pub(crate) fn resistance(&self, value: &str, bindings: &Bindings) -> Result<f64, String> {
        let resistance = self.resistance.value_with(value, bindings)?;
        if resistance > 0.0 && resistance.is_finite() {
            Ok(resistance)
        } else {
            Err("its speaker resistance must be finite and positive".into())
        }
    }
}

pub(super) fn nominal_offset(version: u16, body: &[u8]) -> Option<usize> {
    (0x42..=0x47)
        .contains(&version)
        .then(|| properties::scalar_offset(version, body))
        .flatten()
}

pub(super) fn read_model(version: u16, body: &[u8]) -> Result<Model, &'static str> {
    let at = nominal_offset(version, body).ok_or(LAYOUT)?;
    if !matches!(body.get(at - 1), Some(0 | 1)) {
        return Err(LAYOUT);
    }
    let (resistance, _, tail) =
        NominalValue::read_scalar(version, &body[at..], false).ok_or(LAYOUT)?;
    // The v16 property grid orders the I/O states as None, Mono, Left, Right.
    // Revisions 0x42 and 0x46 both store this choice after the resistance.
    let channel = match tail {
        [0 | 1, 0] => None,
        [0 | 1, 1] => Some(SpeakerChannel::Mono),
        [0 | 1, 2] => Some(SpeakerChannel::Left),
        [0 | 1, 3] => Some(SpeakerChannel::Right),
        _ => return Err(LAYOUT),
    };
    Ok(Model {
        resistance: SavedScalar::from_property(&resistance),
        channel,
    })
}
