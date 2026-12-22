//! Saved mode-10 source settings and the native sound-input time series.

use std::borrow::Cow;
use std::path::Path;
use std::sync::Arc;

use tiara_formats::wav_audio::PcmWave;

use super::{GeneratorSignal, GeneratorSignalKind, native_wave_path, numeric_value};

const EMBEDDED_PATH: &str = "<embedded>";
const EMBEDDED: u8 = 0x10;
const ABSOLUTE: u8 = 0x40;
const REPEAT: u8 = 0x80;

pub(super) fn read_audio(
    path: &str,
    absolute: bool,
    saved: Option<&SavedWav>,
    directory: Option<&Path>,
) -> Result<Vec<u8>, String> {
    let bytes = if path == EMBEDDED_PATH {
        Cow::Borrowed(
            saved
                .and_then(|wav| wav.embedded.as_deref())
                .ok_or("its WAV signal has no embedded data")?,
        )
    } else {
        Cow::Owned(read_linked(path, absolute, directory)?)
    };
    PcmWave::read(&bytes).map_err(|why| format!("WAV signal: {why}"))?;
    Ok(bytes.into_owned())
}

fn read_linked(path: &str, absolute: bool, directory: Option<&Path>) -> Result<Vec<u8>, String> {
    if path.is_empty() || path == EMBEDDED_PATH {
        return Err("its WAV signal has no file or embedded data".into());
    }
    let resolved = native_wave_path(path);
    let full = if absolute {
        if !resolved.is_absolute() {
            return Err(format!(
                "its WAV path {path:?} is not absolute on this system"
            ));
        }
        resolved.into_owned()
    } else {
        directory
            .ok_or("its relative WAV file needs the circuit directory")?
            .join(resolved)
    };
    std::fs::read(&full)
        .map_err(|error| format!("cannot read WAV file {}: {error}", full.display()))
}

pub(super) fn write(
    version: u16,
    values: &[String],
    saved: Option<&SavedWav>,
    directory: Option<&Path>,
) -> Result<Vec<u8>, String> {
    let [path, scale, channel, absolute, repeat, embed] = values else {
        return Err("A WAV signal needs six fields.".into());
    };
    let scale = numeric_value(scale)
        .ok_or("Enter a finite WAV maximum level.")?
        .to_le_bytes();
    if version < 0x42 && scale != 1.0_f64.to_le_bytes() {
        return Err(
            "This native revision stores WAV sources at a fixed maximum level of 1.".into(),
        );
    }
    let channel = channel
        .parse::<u8>()
        .ok()
        .filter(|&channel| channel <= 2)
        .ok_or("Select Mono, Left, or Right for the WAV channel.")?;
    let flag = |value: &str, bit| match value {
        "0" => Ok(0),
        "1" => Ok(bit),
        _ => Err("Invalid WAV file option."),
    };
    let flags = saved.map_or(0, |wav| wav.flags & 0x20)
        | channel
        | flag(absolute, ABSOLUTE)?
        | flag(repeat, REPEAT)?
        | flag(embed, EMBEDDED)?;
    let mut wav = SavedWav {
        flags,
        path: path.clone(),
        scale,
        embedded: None,
    };
    if flags & EMBEDDED != 0 {
        wav.embedded = Some(if path == EMBEDDED_PATH {
            saved
                .and_then(|wav| wav.embedded.clone())
                .ok_or("Choose a WAV file to embed.")?
        } else {
            Arc::from(wav.bytes(directory)?.into_owned())
        });
        wav.path = EMBEDDED_PATH.into();
    }
    wav.encode(version)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedWav {
    pub(super) flags: u8,
    pub(super) path: String,
    pub(super) scale: [u8; 8],
    pub(super) embedded: Option<Arc<[u8]>>,
}

impl SavedWav {
    pub(super) fn editable(&self) -> GeneratorSignal {
        let flag = |bit| if self.flags & bit == 0 { "0" } else { "1" }.to_owned();
        GeneratorSignal {
            kind: GeneratorSignalKind::Wav,
            values: vec![
                self.embedded
                    .as_ref()
                    .map_or_else(|| self.path.clone(), |_| EMBEDDED_PATH.into()),
                f64::from_le_bytes(self.scale).to_string(),
                (self.flags & 0x0f).to_string(),
                flag(ABSOLUTE),
                flag(REPEAT),
                flag(EMBEDDED),
            ],
        }
    }

    fn encode(&self, version: u16) -> Result<Vec<u8>, String> {
        if self.path.contains('\0') {
            return Err("Invalid WAV path.".into());
        }
        let mut bytes = vec![GeneratorSignalKind::Wav as u8, self.flags];
        if version < 0x44 {
            let path: Vec<u8> = self
                .path
                .chars()
                .map(super::super::texts::ansi_byte)
                .collect::<Option<_>>()
                .ok_or("The WAV path contains characters unavailable in this native revision.")?;
            let length = u8::try_from(path.len() + 1)
                .map_err(|_| "The WAV path exceeds 254 bytes in this native revision.")?;
            bytes.push(length);
            bytes.extend(path);
            bytes.push(0);
        } else {
            let length = i32::try_from(self.path.encode_utf16().count())
                .map_err(|_| "The WAV path is too long.")?;
            bytes.extend(length.to_le_bytes());
            bytes.extend(self.path.encode_utf16().flat_map(u16::to_le_bytes));
        }
        if version >= 0x42 {
            bytes.extend(self.scale);
        }
        if let Some(wave) = &self.embedded {
            let length =
                i32::try_from(wave.len()).map_err(|_| "The embedded WAV file is too large.")?;
            bytes.extend(length.to_le_bytes());
            bytes.extend_from_slice(wave);
        }
        Ok(bytes)
    }

    fn bytes(&self, directory: Option<&Path>) -> Result<Cow<'_, [u8]>, String> {
        if let Some(bytes) = &self.embedded {
            return Ok(Cow::Borrowed(bytes));
        }
        read_linked(&self.path, self.flags & ABSOLUTE != 0, directory).map(Cow::Owned)
    }

    pub(super) fn validate(&self, directory: Option<&Path>) -> Result<(), String> {
        let bytes = self.bytes(directory)?;
        let wave = self.decode(&bytes)?;
        self.samples(&wave).map(|_| ())
    }

    fn decode<'a>(&self, bytes: &'a [u8]) -> Result<PcmWave<'a>, String> {
        if !f64::from_le_bytes(self.scale).is_finite() {
            return Err("its WAV maximum level is not finite".into());
        }
        PcmWave::read(bytes).map_err(|why| format!("WAV signal: {why}"))
    }

    fn samples<'a>(&self, wave: &'a PcmWave<'_>) -> Result<impl Iterator<Item = f64> + 'a, String> {
        let channel = self.flags & 0x0f;
        if channel > 2 {
            return Err(format!(
                "its WAV channel selection {channel} is unsupported"
            ));
        }
        wave.samples(u16::from(channel))
            .ok_or_else(|| format!("its WAV file has no channel {channel}"))
    }

    pub(crate) fn preview_clause(
        &self,
        directory: Option<&Path>,
        dc: f64,
    ) -> Result<(String, f64, u16), String> {
        let bytes = self.bytes(directory)?;
        let wave = self.decode(&bytes)?;
        let scale = f64::from_le_bytes(self.scale);
        let rate = f64::from(wave.sample_rate());
        let duration = f64::from(wave.frame_count()) / rate;
        let repeat = self.flags & REPEAT != 0;
        let mut samples = self.samples(&wave)?.zip(0_u32..).peekable();
        let first = samples.peek().map_or(0.0, |&(value, _)| value);
        let mut points = Vec::new();
        if wave.frame_count() <= 2048 {
            points.extend(samples);
        } else {
            // Preserve peaks and their order when collapsing a long recording.
            let bucket = wave.frame_count().div_ceil(1024);
            points.push(samples.next().ok_or("its WAV file has no frames")?);
            while let Some(first) = samples.next() {
                let mut low = first;
                let mut high = first;
                let mut last = first;
                for sample in samples.by_ref().take((bucket - 1) as usize) {
                    if sample.0 < low.0 {
                        low = sample;
                    }
                    if sample.0 > high.0 {
                        high = sample;
                    }
                    last = sample;
                }
                if low.1 > high.1 {
                    std::mem::swap(&mut low, &mut high);
                }
                points.push(low);
                if high.1 != low.1 {
                    points.push(high);
                }
                if samples.peek().is_none() && last.1 != high.1 {
                    points.push(last);
                }
            }
        }
        let plot = points
            .into_iter()
            .map(|(value, index)| (f64::from(index) / rate, scale * value));
        let clause = crate::spice_netlist::waveform_clause(
            "PWL",
            plot.chain([(duration, wave.padding_level() * scale)])
                .chain(repeat.then_some((duration, first * scale))),
            dc,
            repeat.then_some(0.0),
        )
        .map_err(|why| format!("WAV signal: {why}"))?;
        Ok((clause, duration, wave.channel_count()))
    }

    pub(crate) fn transient_clause(
        &self,
        directory: Option<&Path>,
        dc: f64,
        stop: f64,
    ) -> Result<String, String> {
        let scale = f64::from_le_bytes(self.scale);
        let bytes = self.bytes(directory)?;
        let wave = self.decode(&bytes)?;
        let mut samples = self.samples(&wave)?.peekable();
        let first = samples
            .peek()
            .copied()
            .ok_or("its WAV file has no frames")?;
        let rate = f64::from(wave.sample_rate());
        // FUN_016d62e0 divides PCM data bytes by sample rate and bytes per frame.
        let duration = f64::from(wave.frame_count()) / rate;
        let needs_end_knot = stop > f64::from(wave.frame_count() - 1) / rate;
        let repeat = stop >= duration && self.flags & REPEAT != 0;
        // FUN_016dc580 applies the maximum voltage after FUN_016d61f0's
        // interpolation. Retain the knot after the requested end to keep
        // that interpolation exact without printing the unread tail.
        let visible = samples
            .zip(0_u32..)
            .map(|(value, index)| (f64::from(index) / rate, scale * value));
        let mut crossed_stop = false;
        let points = visible.take_while(|&(time, _)| {
            if crossed_stop {
                return false;
            }
            crossed_stop = time >= stop;
            true
        });
        // The native sample reader interpolates toward the zero-filled sample
        // beyond the file. At a repeat seam, emit the first sample again at the
        // same time so solvers also see the right limit at the cycle boundary.
        let end = (duration, wave.padding_level() * scale);
        crate::spice_netlist::waveform_clause(
            "PWL",
            points
                .chain(needs_end_knot.then_some(end))
                .chain(repeat.then_some((duration, first * scale))),
            dc,
            repeat.then_some(0.0),
        )
        .map_err(|why| format!("WAV signal: {why}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiara_formats::wav_audio::{ChannelCount, pcm_wave_header};

    #[test]
    fn authoring_wav_paths_uses_the_circuit_revisions_encoding() {
        let fields = |path: &str| [path, "1", "2", "0", "1", "0"].map(str::to_owned);
        let ansi = fields("stéréo.wav");
        let legacy = write(0x41, &ansi, None, None).unwrap();
        assert_eq!(&legacy[..3], &[10, 0x82, 11]);
        assert_eq!(&legacy[3..], b"st\xe9r\xe9o.wav\0");
        let unicode = fields("響き.wav");
        let modern = write(0x44, &unicode, None, None).unwrap();
        assert_eq!(&modern[..6], &[10, 0x82, 6, 0, 0, 0]);
        let (signal, tail) = super::super::signal::read_signal(0x44, &modern).unwrap();
        assert!(tail.is_empty());
        assert_eq!(signal.editable().unwrap().values, unicode);
        assert!(write(0x43, &unicode, None, None).is_err());
    }

    #[test]
    fn long_wav_preview_keeps_brief_signed_peaks_and_the_duration() {
        let mut bytes = pcm_wave_header(4096, 1024, ChannelCount::Mono).to_vec();
        let mut samples = [0_i16; 4096];
        samples[10] = i16::MIN;
        samples[12] = 16384;
        bytes.extend(samples.into_iter().flat_map(i16::to_le_bytes));
        let wave = SavedWav {
            flags: EMBEDDED,
            path: EMBEDDED_PATH.into(),
            scale: 2.0_f64.to_le_bytes(),
            embedded: Some(bytes.into()),
        };
        let (clause, end, channels) = wave.preview_clause(None, 0.0).unwrap();
        assert_eq!(end.to_bits(), 4.0_f64.to_bits());
        assert_eq!(channels, 1);
        assert!(clause.contains("9.765625e-3 -2e0"));
        assert!(clause.contains("1.171875e-2 1e0"));
        assert!(clause.ends_with("4e0 0e0)"));
        assert!(clause.split_whitespace().count() < 4096);
    }

    #[test]
    fn repeating_wav_writes_both_seam_limits_to_spice() {
        let mut bytes = pcm_wave_header(2, 1024, ChannelCount::Mono).to_vec();
        bytes.extend([16384_i16, -8192].into_iter().flat_map(i16::to_le_bytes));
        let wave = SavedWav {
            flags: 0x90,
            path: "<embedded>".into(),
            scale: 2.0_f64.to_le_bytes(),
            embedded: Some(bytes.into()),
        };
        assert_eq!(
            wave.transient_clause(None, 0.5, 0.004),
            Ok(" PWL(0e0 1.5e0 9.765625e-4 0e0 1.953125e-3 5e-1 1.953125e-3 1.5e0) R=0e0".into())
        );
    }
}
