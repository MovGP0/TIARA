//! Native mode-7 Noise Analysis records.

use std::io;

use tiara_simulation::noise::{NoiseDiagram, NoiseSample};

use super::encoding::{OwnedRecord, provider_root};
use super::{Record, field_at, invalid};

#[derive(Debug, PartialEq)]
pub struct NoiseSamples {
    pub signal_amplitude: f64,
    /// Native signal unit selector. The chart axis carries the density or dB label.
    pub unit_code: u8,
    pub samples: Vec<NoiseSample>,
}

pub(super) fn read_amplitude(record: Record<'_>) -> io::Result<f64> {
    // FUN_01CC3810 initializes the value before FUN_01CC3E90 reads it.
    let amplitude = if record.revision >= 0x13 {
        f64::from_le_bytes(field_at(record, 8)?)
    } else {
        1.0
    };
    validate_amplitude(amplitude)?;
    Ok(amplitude)
}

pub(super) fn write_root(id: u32, amplitude: f64) -> io::Result<OwnedRecord> {
    validate_amplitude(amplitude)?;
    let mut record = provider_root(id)?;
    // FUN_01CC3FD0 writes object field 0x30 first among the floating-point settings.
    record.payload[8..16].copy_from_slice(&amplitude.to_le_bytes());
    Ok(record)
}

fn validate_amplitude(amplitude: f64) -> io::Result<()> {
    if amplitude.is_finite() {
        Ok(())
    } else {
        Err(invalid("The TDR noise signal amplitude must be finite."))
    }
}

// FUN_01ABC400 selects the four mode-7 readers by these codes.
pub(super) const fn diagram(code: u8) -> Option<NoiseDiagram> {
    match code {
        0x0c => Some(NoiseDiagram::Output),
        0x0d => Some(NoiseDiagram::Input),
        0x0e => Some(NoiseDiagram::Total),
        0x0f => Some(NoiseDiagram::SignalToNoise),
        _ => None,
    }
}

pub(super) const fn code(diagram: NoiseDiagram) -> u8 {
    match diagram {
        NoiseDiagram::Output => 0x0c,
        NoiseDiagram::Input => 0x0d,
        NoiseDiagram::Total => 0x0e,
        NoiseDiagram::SignalToNoise => 0x0f,
    }
}
