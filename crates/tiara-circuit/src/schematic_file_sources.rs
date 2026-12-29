//! Independent DC sources and analog generator records.

use std::borrow::Cow;
use std::ops::Range;
use std::path::Path;
use std::sync::Arc;

use super::ComponentFault;
use super::properties::{NominalValue, SavedScalar, numeric_value, scalar_offset};
use crate::global_parameters::{Bindings, GlobalParameterRow};

#[path = "schematic_file_generator_noise.rs"]
mod noise;
#[path = "schematic_file_generator_program.rs"]
mod program;
#[path = "schematic_file_generator_pwl.rs"]
mod pwl;
#[path = "schematic_file_generator_signal.rs"]
mod signal;
#[path = "schematic_file_generator_wav.rs"]
mod wav;
pub use program::SavedProgram;
pub use pwl::{Pwl, PwlOptions, SavedPwl, decode_pwl_text, encode_pwl_text};
use signal::Signal;
pub use signal::{GeneratorSignal, GeneratorSignalKind};
pub use wav::SavedWav;

fn native_wave_path(path: &str) -> Cow<'_, Path> {
    if !cfg!(windows) && path.contains('\\') {
        Cow::Owned(path.replace('\\', "/").into())
    } else {
        Cow::Borrowed(Path::new(path))
    }
}

pub(super) const fn is_source(tag: u16) -> bool {
    matches!(tag, 0x020e..=0x0211)
}

pub(super) const fn is_generator(tag: u16) -> bool {
    matches!(tag, 0x0210 | 0x0211)
}

pub(super) fn nominal_offset(tag: u16, version: u16, header: &[u8]) -> Option<usize> {
    let first = match tag {
        // Earlier revisions have additional property-count and orientation
        // migrations. Do not locate a scalar by guessing their offsets.
        0x020e | 0x020f => 0x1a,
        0x0210 => 0x36,
        0x0211 => 0x21,
        _ => return None,
    };
    if !(first..=0x47).contains(&version) {
        return None;
    }
    scalar_offset(version, header)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Model {
    dc: SavedScalar,
    resistance: Option<[u8; 8]>,
    signal: Option<Arc<SignalEnvelope>>,
    analysis_input: bool,
    pub(crate) display_signal: bool,
    fault: ComponentFault,
}

#[derive(Debug, PartialEq, Eq)]
struct SignalEnvelope {
    version: u16,
    editable_bytes: Option<Vec<u8>>,
    signal: Signal,
}

impl SignalEnvelope {
    fn read(version: u16, data: &[u8]) -> Result<(Self, &[u8]), &'static str> {
        let (signal, tail) = signal::read_signal(version, data)?;
        let editable_bytes = signal
            .is_editable()
            .then(|| data[..data.len() - tail.len()].to_vec());
        Ok((
            Self {
                version,
                editable_bytes,
                signal,
            },
            tail,
        ))
    }
}

#[derive(Debug, Clone)]
pub enum GeneratorWaveform {
    Pulse {
        amplitude: f64,
        width: f64,
    },
    UnitStep {
        amplitude: f64,
        shift: f64,
    },
    Trapezoidal {
        amplitudes: [f64; 2],
        intervals: [f64; 6],
        shift: f64,
    },
    Sinusoidal {
        amplitude: f64,
        frequency: f64,
        phase: f64,
        cosine: bool,
    },
    Square {
        amplitude: f64,
        frequency: f64,
        edge: f64,
    },
    Triangle {
        amplitude: f64,
        frequency: f64,
    },
    Program(SavedProgram),
    PiecewiseLinear(SavedPwl),
    Wav(SavedWav),
    Noise(noise::NoiseWaveform),
}

impl Model {
    #[cfg(test)]
    pub fn value(&self, current_text: &str) -> Result<f64, &'static str> {
        self.dc.value(current_text)
    }

    pub(crate) fn value_with(
        &self,
        current_text: &str,
        bindings: &Bindings,
        stepped: Option<f64>,
    ) -> Result<f64, String> {
        stepped.map_or_else(|| self.dc.value_with(current_text, bindings), Ok)
    }

    pub fn resistance(&self) -> Option<f64> {
        self.resistance.map(f64::from_le_bytes)
    }

    pub const fn fault(&self) -> ComponentFault {
        self.fault
    }

    pub(crate) const fn analysis_input(&self) -> bool {
        self.analysis_input
    }

    pub(crate) fn is_harmonic(&self) -> bool {
        matches!(
            self.signal.as_deref().map(|envelope| &envelope.signal),
            Some(Signal::Harmonic { .. })
        )
    }

    pub(crate) fn editable_signal(&self) -> Option<GeneratorSignal> {
        self.signal.as_ref()?.signal.editable()
    }

    pub(crate) fn editable_signal_bytes(&self) -> Option<&[u8]> {
        self.signal.as_ref()?.editable_bytes.as_deref()
    }

    pub(crate) fn wav_audio(
        &self,
        path: &str,
        absolute: bool,
        directory: Option<&Path>,
    ) -> Result<Vec<u8>, String> {
        let signal = self
            .signal
            .as_deref()
            .filter(|envelope| envelope.signal.is_editable())
            .ok_or("Select an editable native generator to play a WAV file.")?;
        let saved = match &signal.signal {
            Signal::Wav(wav) => Some(wav),
            _ => None,
        };
        wav::read_audio(path, absolute, saved, directory)
    }

    pub(crate) fn validate_file_signal(&self, directory: Option<&Path>) -> Result<(), String> {
        match self.signal.as_deref().map(|envelope| &envelope.signal) {
            Some(Signal::PiecewiseLinear(pwl)) => pwl.program(directory)?.validate_schedule(),
            Some(Signal::Wav(wav)) => wav.validate(directory),
            _ => Ok(()),
        }
    }

    pub(crate) fn with_signal(
        &self,
        requested: &GeneratorSignal,
        rows: &[GlobalParameterRow],
        directory: Option<&Path>,
    ) -> Result<Self, String> {
        let envelope = self
            .signal
            .as_ref()
            .ok_or("The native generator signal is unavailable.")?;
        let previous = envelope
            .signal
            .editable()
            .ok_or("This native generator signal cannot be edited here.")?;
        if *requested == previous {
            return Ok(self.clone());
        }
        let original = envelope
            .editable_bytes
            .as_deref()
            .ok_or("The native generator signal cannot be written.")?;
        let bindings = Bindings::new(rows).map_err(|why| why.to_string())?;
        let bytes = if requested.kind == GeneratorSignalKind::Wav {
            let saved = match &envelope.signal {
                Signal::Wav(wav) => Some(wav),
                _ => None,
            };
            wav::write(envelope.version, &requested.values, saved, directory)?
        } else {
            signal::edit(envelope.version, original, &previous, requested, &bindings)?
        };
        let (edited, tail) = SignalEnvelope::read(envelope.version, &bytes)?;
        if !tail.is_empty() {
            return Err("The native generator signal could not be validated.".into());
        }
        let edited = Self {
            signal: Some(Arc::new(edited)),
            ..self.clone()
        };
        edited.waveform(&bindings)?;
        Ok(edited)
    }

    pub(crate) fn waveform(&self, bindings: &Bindings) -> Result<GeneratorWaveform, String> {
        match self.signal.as_deref().map(|envelope| &envelope.signal) {
            Some(Signal::Pulse(pulse)) => {
                let [amplitude, width] = pulse.values(bindings)?;
                // FUN_0143dad0 normalizes the sign of the width, even when it is zero.
                Ok(GeneratorWaveform::Pulse {
                    amplitude,
                    width: width.abs(),
                })
            }
            Some(Signal::UnitStep(step)) => {
                let [amplitude, shift] = step.values(bindings)?;
                Ok(GeneratorWaveform::UnitStep { amplitude, shift })
            }
            Some(Signal::Trapezoidal(shape)) => {
                let [a1, a2, t1, t2, t3, t4, t5, t6, shift] = shape.values(bindings)?;
                // FUN_0143dad0 applies absolute value to intervals and shift.
                Ok(GeneratorWaveform::Trapezoidal {
                    amplitudes: [a1, a2],
                    intervals: [t1, t2, t3, t4, t5, t6].map(f64::abs),
                    shift: shift.abs(),
                })
            }
            Some(Signal::Harmonic { parameters, cosine }) => {
                let [amplitude, frequency, phase] = parameters.values(bindings)?;
                Ok(GeneratorWaveform::Sinusoidal {
                    amplitude,
                    frequency: normalized_frequency(frequency),
                    phase,
                    cosine: *cosine,
                })
            }
            Some(Signal::Square(square)) => {
                let [amplitude, frequency, edge] = square.values(bindings)?;
                Ok(GeneratorWaveform::Square {
                    amplitude,
                    frequency: normalized_frequency(frequency),
                    edge: edge.abs(),
                })
            }
            Some(Signal::Triangle(triangle)) => {
                let [amplitude, frequency] = triangle.values(bindings)?;
                Ok(GeneratorWaveform::Triangle {
                    amplitude,
                    frequency: normalized_frequency(frequency),
                })
            }
            Some(Signal::PiecewiseLinear(pwl)) => {
                Ok(GeneratorWaveform::PiecewiseLinear(pwl.clone()))
            }
            Some(Signal::Wav(wav)) => Ok(GeneratorWaveform::Wav(wav.clone())),
            Some(Signal::Noise(noise)) => Ok(GeneratorWaveform::Noise(noise.waveform()?)),
            Some(Signal::Program(Ok(record))) => Ok(GeneratorWaveform::Program(record.waveform()?)),
            Some(Signal::Program(Err(why))) => Err((*why).into()),
            None => Err("its native generator waveform is unavailable".into()),
        }
    }
}

// FUN_0143dad0 normalizes negative frequencies and replaces zero with 1 Hz.
fn normalized_frequency(frequency: f64) -> f64 {
    if frequency == 0.0 {
        1.0
    } else {
        frequency.abs()
    }
}

const LAYOUT: &str = "its native DC source layout is incomplete or unsupported";
const GENERATOR_LAYOUT: &str = "its native generator layout is incomplete or unsupported";

pub(super) fn read_model(tag: u16, version: u16, header: &[u8]) -> Result<Model, &'static str> {
    let generator = is_generator(tag);
    let layout = if generator { GENERATOR_LAYOUT } else { LAYOUT };
    let at = nominal_offset(tag, version, header).ok_or(layout)?;
    if header[0] > 3 {
        return Err("its native source terminal direction is unsupported");
    }
    if version >= 0x35 && header[at - 1] > 1 {
        return Err("its DC value has an unsupported parameter state");
    }
    let (dc, _, tail) = NominalValue::read_scalar(version, &header[at..], false).ok_or(layout)?;
    let (signal, tail) = if generator {
        let payload = after_state(version, tail, "its generator signal state is unsupported")?;
        let (envelope, tail) = SignalEnvelope::read(version, payload)?;
        (Some(Arc::new(envelope)), tail)
    } else {
        (None, tail)
    };
    // The revision 0x42 Laplace voltage step has a 14-byte zero suffix.
    // Its extra byte has no verified meaning. Accept only the observed
    // suffix and leave all of its bytes in the original component record.
    let tail = if tag == 0x0211 && version == 0x42 && tail == [0; 14] {
        &tail[..13]
    } else {
        tail
    };
    let resistance_version = if generator { 0x34 } else { 0x22 };
    let (resistance, tail) = if version < resistance_version {
        // FUN_01cf7770 supplies defaults without consuming the resistance
        // field for property 1 on DC sources and property 2 on generators.
        (None, tail)
    } else if tag == 0x020e && version < 0x26 {
        // The current-source migration consumes an obsolete double but
        // initializes the resistance and selector from defaults. Preserve
        // those bytes on disk, even when they are not a valid resistance.
        (None, tail.get(8..).ok_or(layout)?)
    } else {
        read_resistance(version, tail, matches!(tag, 0x020e | 0x0210), layout)?
    };

    // The input flag is independent of the source's DC quantity. Sweeps and
    // input selection use their own setup, even when the flag is enabled.
    let tail = after_state(version, tail, "its I/O parameter state is unsupported")?;
    let (&io, mut tail) = tail.split_first().ok_or(layout)?;
    if io > 1 {
        return Err("its I/O mode is unsupported");
    }
    // Property 5 controls the excitation trace, independently of I/O
    // selection and the actual source card (FUN_017d0b70, FUN_017d0c90).
    let display_signal = if generator && version >= 0x45 {
        let value = after_state(version, tail, "its Display signal state is unsupported")?;
        let (&hidden, rest) = value.split_first().ok_or(layout)?;
        if hidden > 1 {
            return Err("its Display signal value is unsupported");
        }
        tail = rest;
        hidden == 0
    } else {
        true
    };
    let fault = after_state(
        version,
        tail,
        "its source fault parameter state is unsupported",
    )?;
    // The final property is #4 on DC sources and #6 on generators, even
    // when an earlier revision supplies a default for generator property #5.
    let &[mode] = fault else { return Err(layout) };
    Ok(Model {
        dc: SavedScalar::from_property(&dc),
        resistance,
        signal,
        // The component's Input property is zero in FUN_017c5f00.
        analysis_input: io == 0,
        display_signal,
        fault: ComponentFault::try_from(mode)?,
    })
}

pub(super) fn editable_signal_range(tag: u16, version: u16, body: &[u8]) -> Option<Range<usize>> {
    if !is_generator(tag) {
        return None;
    }
    let at = nominal_offset(tag, version, body)?;
    let (_, _, tail) = NominalValue::read_scalar(version, body.get(at..)?, false)?;
    let payload = after_state(version, tail, "its generator signal state is unsupported").ok()?;
    let (signal, tail) = signal::read_signal(version, payload).ok()?;
    signal
        .is_editable()
        .then(|| body.len() - payload.len()..body.len() - tail.len())
}

fn read_resistance<'a>(
    version: u16,
    tail: &'a [u8],
    current_source: bool,
    layout: &'static str,
) -> Result<(Option<[u8; 8]>, &'a [u8]), &'static str> {
    let data = after_state(
        version,
        tail,
        "its internal resistance state is unsupported",
    )?;
    let (resistance, option, tail) =
        NominalValue::read_scalar(version, data, current_source).ok_or(layout)?;
    let resistance = match option {
        Some(1) => None,
        Some(0) | None => finite_resistance(&resistance, current_source)?,
        _ => return Err("its internal resistance mode is unsupported"),
    };
    Ok((resistance, tail))
}

fn finite_resistance(
    resistance: &NominalValue<'_>,
    current_source: bool,
) -> Result<Option<[u8; 8]>, &'static str> {
    let number = resistance.number;
    if !number.is_finite()
        || numeric_value(&resistance.display_text()).is_none()
        || number < 0.0
        || (current_source && number == 0.0)
    {
        return Err("its internal resistance needs a supported numeric value");
    }
    Ok((number != 0.0).then_some(number.to_le_bytes()))
}

fn after_state<'a>(
    version: u16,
    data: &'a [u8],
    reason: &'static str,
) -> Result<&'a [u8], &'static str> {
    if version < 0x35 {
        return Ok(data);
    }
    let (&state, body) = data.split_first().ok_or(reason)?;
    if state > 1 { Err(reason) } else { Ok(body) }
}
