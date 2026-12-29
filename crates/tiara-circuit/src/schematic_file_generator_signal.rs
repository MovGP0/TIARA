//! Serialized type-5 signal envelopes read by `FUN_01cf5c20`.

use std::collections::{HashMap, VecDeque};

use serde::{Deserialize, Serialize};

use super::noise::SavedNoise;
use super::pwl::SavedPwl;
use super::wav::SavedWav;
use super::{SavedScalar, numeric_value};
use crate::global_parameters::Bindings;

const INCOMPLETE: &str = "its native generator signal payload is incomplete";
const EXPRESSION_VERSION: u16 = 0x43;

/// Built-in signal modes stored in the native generator card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[repr(u8)]
pub enum GeneratorSignalKind {
    Pulse = 1,
    UnitStep = 2,
    Trapezoidal = 3,
    Sine = 4,
    Square = 5,
    Triangle = 6,
    Cosine = 7,
    Program = 8,
    PiecewiseLinear = 9,
    Wav = 10,
    Noise = 11,
}

impl GeneratorSignalKind {
    /// Ordered fields in the generator's property record.
    #[must_use]
    pub const fn fields(self) -> &'static [&'static str] {
        match self {
            Self::Pulse => &["pulse amplitude", "pulse width"],
            Self::UnitStep => &["unit step amplitude", "unit step time shift"],
            Self::Trapezoidal => &[
                "general waveform amplitude #1",
                "general waveform amplitude #2",
                "general waveform time interval #1",
                "general waveform time interval #2",
                "general waveform time interval #3",
                "general waveform time interval #4",
                "general waveform time interval #5",
                "general waveform time interval #6",
                "general waveform time shift",
            ],
            Self::Sine | Self::Cosine => &[
                "sinusoidal amplitude",
                "sinusoidal frequency",
                "sinusoidal phase",
            ],
            Self::Square => &[
                "square wave amplitude",
                "square wave frequency",
                "square wave rise/fall time",
            ],
            Self::Triangle => &["triangle wave amplitude", "triangle wave frequency"],
            Self::Program => &[
                "Signal(t) source",
                "preview duration",
                "preview subdivisions",
            ],
            Self::PiecewiseLinear => &["piecewise-linear text", "repeat entire table"],
            Self::Wav => &[
                "WAV path",
                "maximum level",
                "channel",
                "absolute path",
                "repeat",
                "embedded",
            ],
            Self::Noise => &[
                "noise mode",
                "smoothing filter",
                "noise RMS level",
                "noise bandwidth",
            ],
        }
    }
}

/// Signal choice and property text in native field order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeneratorSignal {
    pub kind: GeneratorSignalKind,
    pub values: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Signal {
    Pulse(Parameters<2>),
    UnitStep(Parameters<2>),
    Trapezoidal(Parameters<9>),
    Harmonic {
        parameters: Parameters<3>,
        cosine: bool,
    },
    Square(Parameters<3>),
    Triangle(Parameters<2>),
    Program(Result<super::program::Record, &'static str>),
    PiecewiseLinear(SavedPwl),
    Wav(SavedWav),
    Noise(SavedNoise),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Parameters<const COUNT: usize> {
    kind: GeneratorSignalKind,
    fields: Box<[SavedScalar; COUNT]>,
}

impl<const COUNT: usize> Parameters<COUNT> {
    pub(super) fn values(&self, bindings: &Bindings) -> Result<[f64; COUNT], String> {
        let mut values = [0.0; COUNT];
        for ((value, field), name) in values
            .iter_mut()
            .zip(self.fields.iter())
            .zip(self.kind.fields())
        {
            *value = field
                .resolve(bindings)
                .map_err(|why| format!("{name}: {why}"))?;
        }
        Ok(values)
    }
}

impl Signal {
    pub(super) const fn is_editable(&self) -> bool {
        !matches!(self, Self::Program(Err(_)))
    }

    pub(super) fn editable(&self) -> Option<GeneratorSignal> {
        let (kind, fields): (_, &[SavedScalar]) = match self {
            Self::Pulse(parameters) | Self::UnitStep(parameters) | Self::Triangle(parameters) => {
                (parameters.kind, parameters.fields.as_slice())
            }
            Self::Harmonic { parameters, .. } | Self::Square(parameters) => {
                (parameters.kind, parameters.fields.as_slice())
            }
            Self::Trapezoidal(parameters) => (parameters.kind, parameters.fields.as_slice()),
            Self::Program(record) => return Some(record.as_ref().ok()?.editable()),
            Self::PiecewiseLinear(pwl) => {
                return Some(GeneratorSignal {
                    kind: GeneratorSignalKind::PiecewiseLinear,
                    values: vec![pwl.text.clone(), pwl.legacy_repeat.to_string()],
                });
            }
            Self::Wav(wav) => return Some(wav.editable()),
            Self::Noise(noise) => return Some(noise.editable()),
        };
        Some(GeneratorSignal {
            kind,
            values: fields.iter().map(SavedScalar::editable_text).collect(),
        })
    }
}

pub(super) fn read_signal(version: u16, data: &[u8]) -> Result<(Signal, &[u8]), &'static str> {
    let (&mode, data) = data.split_first().ok_or(INCOMPLETE)?;
    if matches!(mode, 4 | 5 | 7) {
        // FUN_016d8e70 reads peak amplitude and frequency, then phase for
        // modes 4 and 7 or half the edge duration for mode 5.
        let kind = match mode {
            4 => GeneratorSignalKind::Sine,
            5 => GeneratorSignalKind::Square,
            _ => GeneratorSignalKind::Cosine,
        };
        let (values, tail) = read_parameters(version, data, kind)?;
        let signal = if mode == 5 {
            Signal::Square(values)
        } else {
            Signal::Harmonic {
                parameters: values,
                cosine: mode == 7,
            }
        };
        return Ok((signal, tail));
    }
    if mode == 6 {
        let (values, tail) = read_parameters(version, data, GeneratorSignalKind::Triangle)?;
        return Ok((Signal::Triangle(values), tail));
    }
    if mode == 3 {
        // FUN_016d8e70 draws the two amplitudes, then uses the six durations
        // and the initial shift to place the seven vertices of the cycle.
        let (values, tail) = read_parameters(version, data, GeneratorSignalKind::Trapezoidal)?;
        return Ok((Signal::Trapezoidal(values), tail));
    }
    if matches!(mode, 1 | 2) {
        // FUN_016d8e70 draws mode 1 from zero to the second parameter,
        // and mode 2 uses that parameter as the start of the unit step.
        let (values, tail) = if mode == 1 {
            let (values, tail) = read_parameters(version, data, GeneratorSignalKind::Pulse)?;
            (Signal::Pulse(values), tail)
        } else {
            let (values, tail) = read_parameters(version, data, GeneratorSignalKind::UnitStep)?;
            (Signal::UnitStep(values), tail)
        };
        return Ok((values, tail));
    }
    if mode == 8 {
        return super::program::read(version, data).ok_or(INCOMPLETE);
    }
    if mode == 9 {
        let (options, list) = data.split_at_checked(4).ok_or(INCOMPLETE)?;
        let legacy_repeat = i32::from_le_bytes(options.try_into().map_err(|_| INCOMPLETE)?);
        let (count, mut tail) = count(list).ok_or(INCOMPLETE)?;
        let mut text = String::new();
        for _ in 0..count {
            let (line, rest) = ansi(tail).ok_or(INCOMPLETE)?;
            let line = line.strip_suffix(&[0]).unwrap_or(line);
            text.extend(line.iter().copied().map(super::super::texts::ansi_char));
            text.push('\n');
            tail = rest.get(4..).ok_or(INCOMPLETE)?;
        }
        return Ok((
            Signal::PiecewiseLinear(SavedPwl {
                legacy_repeat,
                text,
            }),
            tail,
        ));
    }
    if mode == 10 {
        return read_wav(version, data).ok_or(INCOMPLETE);
    }
    if mode == 11 {
        let (noise, tail) = SavedNoise::read(data).ok_or(INCOMPLETE)?;
        return Ok((Signal::Noise(noise), tail));
    }
    Err("its native generator waveform code is unsupported")
}

fn read_wav(version: u16, data: &[u8]) -> Option<(Signal, &[u8])> {
    let (&flags, data) = data.split_first()?;
    let (path, tail) = if version < 0x44 {
        let (path, tail) = ansi(data)?;
        let path = path.strip_suffix(&[0]).unwrap_or(path);
        (
            path.iter()
                .copied()
                .map(super::super::texts::ansi_char)
                .collect(),
            tail,
        )
    } else {
        let (units, tail) = count(data)?;
        let (path, tail) = tail.split_at_checked(units.checked_mul(2)?)?;
        let units: Vec<_> = path
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        (String::from_utf16_lossy(&units), tail)
    };
    let (scale, tail) = if version < 0x42 {
        (1.0_f64.to_le_bytes(), tail)
    } else {
        let (scale, tail) = tail.split_at_checked(8)?;
        (scale.try_into().ok()?, tail)
    };
    let (embedded, tail) = if flags & 0x10 == 0 {
        (None, tail)
    } else {
        let (bytes, tail) = count(tail)?;
        let (wave, tail) = tail.split_at_checked(bytes)?;
        (Some(wave.into()), tail)
    };
    Some((
        Signal::Wav(SavedWav {
            flags,
            path,
            scale,
            embedded,
        }),
        tail,
    ))
}

fn read_parameters<const COUNT: usize>(
    version: u16,
    data: &[u8],
    kind: GeneratorSignalKind,
) -> Result<(Parameters<COUNT>, &[u8]), &'static str> {
    let (values, mut tail) = data.split_at_checked(COUNT * 8).ok_or(INCOMPLETE)?;
    let mut fields = Vec::with_capacity(COUNT);
    for &number in values.as_chunks::<8>().0 {
        let expression = if version >= EXPRESSION_VERSION {
            let (expression, rest) = parameter_expression(tail).ok_or(INCOMPLETE)?;
            tail = rest;
            expression
        } else {
            &[]
        };
        fields.push(SavedScalar::from_saved_parts(number, expression));
    }
    let fields = fields
        .into_boxed_slice()
        .try_into()
        .map_err(|_| INCOMPLETE)?;
    Ok((Parameters { kind, fields }, tail))
}

fn parameter_expression(data: &[u8]) -> Option<(&[u8], &[u8])> {
    let (length, rest) = data.split_at_checked(2)?;
    let length = usize::from(u16::from_le_bytes(length.try_into().ok()?));
    let (text, rest) = rest.split_at_checked(length)?;
    Some((
        if text.is_empty() {
            text
        } else {
            text.strip_suffix(&[0])?
        },
        rest,
    ))
}

pub(super) fn edit(
    version: u16,
    original: &[u8],
    previous: &GeneratorSignal,
    requested: &GeneratorSignal,
    bindings: &Bindings,
) -> Result<Vec<u8>, String> {
    let names = requested.kind.fields();
    if names.len() != requested.values.len() {
        return Err(format!(
            "This generator signal needs {} fields.",
            names.len()
        ));
    }
    if requested.kind == GeneratorSignalKind::Program {
        return super::program::write(version, original, &requested.values);
    }
    if requested.kind == GeneratorSignalKind::PiecewiseLinear {
        let repeat = requested.values[1]
            .parse::<i32>()
            .map_err(|_| "The PWL repeat setting is invalid.")?;
        return write_pwl(&requested.values[0], repeat, original);
    }
    if requested.kind == GeneratorSignalKind::Noise {
        return super::noise::write(&requested.values);
    }
    let mut numbers = vec![requested.kind as u8];
    let mut expressions = Vec::new();
    let same_kind = previous.kind == requested.kind;
    let mut saved_expressions = if same_kind && version >= EXPRESSION_VERSION {
        original
            .get(1 + previous.values.len() * 8..)
            .ok_or(INCOMPLETE)?
    } else {
        &[]
    };
    for (index, (name, value)) in names.iter().zip(&requested.values).enumerate() {
        let saved_expression = if same_kind && version >= EXPRESSION_VERSION {
            let (_, rest) = parameter_expression(saved_expressions).ok_or(INCOMPLETE)?;
            let block = &saved_expressions[..saved_expressions.len() - rest.len()];
            saved_expressions = rest;
            block
        } else {
            &[]
        };
        if same_kind && previous.values[index] == *value {
            let start = 1 + index * 8;
            numbers.extend_from_slice(&original[start..start + 8]);
            expressions.extend_from_slice(saved_expression);
            continue;
        }
        let (number, expression) =
            encode_field(version, value, bindings).map_err(|why| format!("{name}: {why}"))?;
        numbers.extend_from_slice(&number.to_le_bytes());
        expressions.extend(expression);
    }
    numbers.extend(expressions);
    Ok(numbers)
}

fn write_pwl(text: &str, repeat: i32, original: &[u8]) -> Result<Vec<u8>, String> {
    let mode = GeneratorSignalKind::PiecewiseLinear as u8;
    let mut bytes = vec![mode];
    bytes.extend(repeat.to_le_bytes());
    let rows = original
        .strip_prefix(&[mode])
        .and_then(|rest| rest.get(4..));
    write_line_table(&mut bytes, "PWL", text.lines(), rows)?;
    Ok(bytes)
}

// FUN_01d32040 reads a line count and then counted ANSI text with an
// accompanying object index for each line. Keep each matching row verbatim.
pub(super) fn write_line_table<'a>(
    bytes: &mut Vec<u8>,
    kind: &str,
    lines: impl Iterator<Item = &'a str> + Clone,
    original: Option<&[u8]>,
) -> Result<(), String> {
    let mut saved_rows = HashMap::<&[u8], VecDeque<&[u8]>>::new();
    if let Some(data) = original {
        let (count, mut rows) = count(data).ok_or(INCOMPLETE)?;
        for _ in 0..count {
            let (line, tail) = ansi(rows).ok_or(INCOMPLETE)?;
            let tail = tail.get(4..).ok_or(INCOMPLETE)?;
            let raw = &rows[..rows.len() - tail.len()];
            let key = line.strip_suffix(&[0]).unwrap_or(line);
            saved_rows.entry(key).or_default().push_back(raw);
            rows = tail;
        }
    }

    let rows =
        i32::try_from(lines.clone().count()).map_err(|_| format!("Too many {kind} rows."))?;
    bytes.extend(rows.to_le_bytes());
    for (index, line) in lines.enumerate() {
        let encoded = super::pwl::encode_line(line).map_err(|why| {
            let reason = if kind == "PWL" {
                why
            } else {
                "The text cannot be stored in Windows-1252."
            };
            format!("{kind} line {}: {reason}", index + 1)
        })?;
        if let Some(raw) = saved_rows
            .get_mut(encoded.as_slice())
            .and_then(VecDeque::pop_front)
        {
            bytes.extend_from_slice(raw);
        } else {
            let length = u8::try_from(encoded.len() + 1)
                .map_err(|_| format!("{kind} line {} exceeds 254 bytes.", index + 1))?;
            bytes.push(length);
            bytes.extend(encoded);
            bytes.push(0);
            // Both the native triangle and smoothing fixtures use index zero
            // for ordinary text rows.
            bytes.extend(0_i32.to_le_bytes());
        }
    }
    Ok(())
}

fn encode_field(version: u16, value: &str, bindings: &Bindings) -> Result<(f64, Vec<u8>), String> {
    if value.contains(['\0', '\r', '\n']) || value.trim().is_empty() {
        return Err("enter a value on one line".into());
    }
    let literal = numeric_value(value);
    if version < EXPRESSION_VERSION {
        return literal
            .map(|number| (number, Vec::new()))
            .ok_or_else(|| "this native revision requires a finite numeric value".into());
    }
    let number = literal.map_or_else(|| bindings.evaluate(value), Ok)?;
    let mut expression = Vec::new();
    let length =
        u16::try_from(value.chars().count() + 1).map_err(|_| "the expression is too long")?;
    expression.extend(length.to_le_bytes());
    for character in value.chars() {
        expression.push(
            u8::try_from(character)
                .map_err(|_| "the expression cannot be stored in this native encoding")?,
        );
    }
    expression.push(0);
    Ok((number, expression))
}

pub(super) fn ansi(data: &[u8]) -> Option<(&[u8], &[u8])> {
    let (&length, tail) = data.split_first()?;
    tail.split_at_checked(usize::from(length))
}

pub(super) fn count(data: &[u8]) -> Option<(usize, &[u8])> {
    let (prefix, tail) = data.split_at_checked(4)?;
    let size = i32::from_le_bytes(prefix.try_into().ok()?);
    Some((usize::try_from(size).ok()?, tail))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pwl_edits_preserve_unmodified_native_rows_after_insertion() {
        let mut original = vec![9];
        original.extend(1_i32.to_le_bytes());
        original.extend(2_i32.to_le_bytes());
        for (text, index) in [(b"0 1\0", 37_i32), (b"1 0\0", -2_i32)] {
            original.push(4);
            original.extend(text);
            original.extend(index.to_le_bytes());
        }
        let edited = write_pwl("0 1\n0.5 2\n1 0\n", 1, &original).unwrap();
        assert_eq!(&edited[1..5], &original[1..5]);
        assert_eq!(&edited[9..18], &original[9..18]);
        assert_eq!(&edited[29..], &original[18..]);
        let (signal, tail) = read_signal(0x44, &edited).unwrap();
        assert!(tail.is_empty());
        assert_eq!(
            signal.editable().unwrap().values,
            ["0 1\n0.5 2\n1 0\n", "1"]
        );
        assert!(
            write_pwl(&"*".repeat(255), 0, &[])
                .unwrap_err()
                .contains("254")
        );
    }

    #[test]
    fn wav_envelope_reads_unicode_embedded_data_and_legacy_default_gain() {
        let path = "résumé/波形.wav";
        let units: Vec<_> = path.encode_utf16().collect();
        let mut data = vec![10, 0x92];
        data.extend(u32::try_from(units.len()).unwrap().to_le_bytes());
        data.extend(units.into_iter().flat_map(u16::to_le_bytes));
        data.extend(2.5_f64.to_le_bytes());
        data.extend(4_u32.to_le_bytes());
        data.extend(*b"RIFF");
        data.extend([12, 34]);
        let (Signal::Wav(wav), tail) = read_signal(0x44, &data).unwrap() else {
            panic!("expected embedded WAV signal");
        };
        assert_eq!(wav.path, path);
        assert_eq!(wav.flags, 0x92);
        assert_eq!(wav.scale, 2.5_f64.to_le_bytes());
        assert_eq!(wav.embedded.as_deref(), Some(b"RIFF".as_slice()));
        assert_eq!(tail, [12, 34]);
        assert!(read_signal(0x44, &data[..data.len() - 3]).is_err());

        let (Signal::Wav(legacy), tail) = read_signal(0x41, b"\x0a\x00\x06\x80.wav\0!").unwrap()
        else {
            panic!("expected legacy WAV signal");
        };
        assert_eq!(legacy.path, "€.wav");
        assert_eq!(legacy.scale, 1.0_f64.to_le_bytes());
        assert_eq!(tail, b"!");
    }

    #[test]
    fn editing_one_signal_field_preserves_the_other_binary_fields() {
        let cached_amp = f64::from_bits(1.0_f64.to_bits() + 1);
        let mut original = vec![GeneratorSignalKind::Sine as u8];
        original.extend(
            [cached_amp, 200.0, -90.0]
                .into_iter()
                .flat_map(f64::to_le_bytes),
        );
        // The frequency uses an explicitly terminated empty expression.
        original.extend([2, 0, b'1', 0, 1, 0, 0, 4, 0, b'-', b'9', b'0', 0]);
        let (decoded, tail) = read_signal(EXPRESSION_VERSION, &original).unwrap();
        assert!(tail.is_empty());
        let before = decoded.editable().unwrap();
        assert_eq!(before.values, ["1", "200", "-90"]);
        let mut requested = before.clone();
        requested.values[2] = "45".into();
        let edited = edit(
            EXPRESSION_VERSION,
            &original,
            &before,
            &requested,
            &Bindings::default(),
        )
        .unwrap();
        assert_eq!(&edited[..17], &original[..17]);
        assert_eq!(&edited[25..32], &original[25..32]);
        assert_eq!(&edited[17..25], &45.0_f64.to_le_bytes());
        let (decoded, tail) = read_signal(EXPRESSION_VERSION, &edited).unwrap();
        assert!(tail.is_empty());
        assert_eq!(decoded.editable(), Some(requested));
    }

    #[test]
    fn legacy_cards_report_the_field_requiring_a_numeric_literal() {
        let mut original = vec![GeneratorSignalKind::Sine as u8];
        original.extend(
            [1.0_f64, 200.0, -90.0]
                .into_iter()
                .flat_map(f64::to_le_bytes),
        );
        let (decoded, _) = read_signal(0x42, &original).unwrap();
        let before = decoded.editable().unwrap();
        let mut requested = before.clone();
        requested.values[1] = "25 * 8".into();
        let error = edit(0x42, &original, &before, &requested, &Bindings::default()).unwrap_err();
        assert!(error.contains("sinusoidal frequency"));
        assert!(error.contains("numeric"));
    }
}
