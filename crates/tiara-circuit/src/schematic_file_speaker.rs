//! Resistance and I/O state in saved `TSpeaker` components.

use super::properties::{self, NominalValue, SavedScalar};
use super::{Document, Error, NativeRecord, Part, component_label};
use crate::global_parameters::Bindings;

pub const TAG: u16 = 0x0201 + crate::stock_components::SPEAKER;
const LAYOUT: &str = "its native speaker property layout is incomplete or unsupported";

pub use tiara_signals::SpeakerChannel;

#[derive(Debug, Clone)]
pub struct Model {
    resistance: SavedScalar,
    pub(crate) channel: Option<SpeakerChannel>,
}

impl Model {
    pub(crate) fn resistance(&self, value: &str, bindings: &Bindings) -> Result<f64, String> {
        positive(self.resistance.value_with(value, bindings)?)
    }
}

fn positive(resistance: f64) -> Result<f64, String> {
    if resistance > 0.0 && resistance.is_finite() {
        Ok(resistance)
    } else {
        Err("its speaker resistance must be finite and positive".into())
    }
}

pub fn validate(value: &str, document: &Document) -> Result<(), String> {
    if value.trim().is_empty() || !value.is_ascii() || value.contains(['\0', '\r', '\n']) {
        return Err("Enter a positive speaker resistance in ohms.".into());
    }
    let resistance = if let Some(number) = properties::numeric_value(value) {
        number
    } else {
        Bindings::new(&document.global_parameters().rows)
            .map_err(|why| why.to_string())?
            .evaluate(value)
            .map_err(|why| format!("Invalid speaker resistance: {why}"))?
    };
    positive(resistance).map(|_| ())
}

pub(super) fn write_channel(record: &mut NativeRecord, part: &Part) -> Result<(), Error> {
    let Some(channel) = part.native_speaker_channel() else {
        return Ok(());
    };
    let (_, start) = component_label(record.version, &record.data)
        .filter(|_| record.tag == TAG)
        .ok_or(Error::NativeWriteUnsupported)?;
    // Prove the exact trailer layout before touching its final byte. Preserve
    // both property-state flags, the resistance field and any common metadata.
    read_model(record.version, &record.data[start..]).map_err(|_| Error::NativeWriteUnsupported)?;
    *record
        .data
        .last_mut()
        .ok_or(Error::NativeWriteUnsupported)? = match channel {
        None => 0,
        Some(SpeakerChannel::Mono) => 1,
        Some(SpeakerChannel::Left) => 2,
        Some(SpeakerChannel::Right) => 3,
    };
    Ok(())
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

#[cfg(test)]
#[path = "schematic_file_speaker_tests.rs"]
mod tests;
