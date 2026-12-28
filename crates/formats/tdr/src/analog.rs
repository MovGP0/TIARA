use std::io;

use tiara_signals::SpeakerChannel;
use tiara_signals::noise::NoiseSample;

use super::fourier::{FourierMetadata, FourierSample, FourierSamples};
use super::noise::{NoiseSamples, read_amplitude};
use super::{
    ANALOG_SIGNAL, ArchiveText, DEFAULT_PROVIDER_SAMPLE_RATE, Object, ObjectKind, PROVIDER_DATA,
    PROVIDER_SIGNALS, Record, SignalHeader, Signals, field_at, invalid, obss, read_signal_header,
    u32_at,
};

pub type AnalogSignalName<'a> = ArchiveText<'a>;

#[derive(Debug, PartialEq)]
pub struct AnalogTrace<'a> {
    pub name: AnalogSignalName<'a>,
    pub signal_id: u16,
    pub samples: AnalogSamples,
    pub speaker_audio: Option<SavedSpeakerAudio>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedSpeakerAudio {
    pub channel: SpeakerChannel,
    pub sample_rate: u32,
}

#[derive(Debug, PartialEq)]
pub enum AnalogSamples {
    /// Sweep coordinate and value, in their original units.
    DcSweep(Vec<[f64; 2]>),
    /// Acquisition time in seconds and the two characteristic coordinates.
    Characteristic(Vec<[f64; 3]>),
    /// Time in seconds and the measured or simulated value.
    Transient(Vec<[f64; 2]>),
    FrequencySweep(Vec<FrequencySample>),
    Noise(NoiseSamples),
    Fourier(FourierSamples),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrequencySample {
    pub frequency_hz: f64,
    pub magnitude: f64,
    pub phase_radians: f64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SampleMode {
    DcSweep = 0,
    Characteristic = 1,
    Transient = 3,
    FrequencySweep = 4,
    Noise = 7,
    Fourier = 8,
}

impl SampleMode {
    pub(super) fn read(list: Record<'_>) -> io::Result<Self> {
        // FUN_01CC26F0 reads the mode after the three list fields.
        if list.tag != PROVIDER_SIGNALS || !(0x10..=0x12).contains(&list.revision) {
            return Err(invalid("Unsupported TDR analog signal list."));
        }
        match list.payload.get(12) {
            Some(0) => Ok(Self::DcSweep),
            Some(1) => Ok(Self::Characteristic),
            Some(3) => Ok(Self::Transient),
            Some(4) => Ok(Self::FrequencySweep),
            Some(7) => Ok(Self::Noise),
            Some(8) => Ok(Self::Fourier),
            Some(mode) => Err(invalid(format!(
                "Unsupported TDR analog sample mode {mode}."
            ))),
            None => Err(invalid(
                "TDR analog signal list is missing its sample mode.",
            )),
        }
    }

    pub(super) const fn values_per_channel(self) -> usize {
        match self {
            Self::DcSweep | Self::Transient => 1,
            Self::Characteristic | Self::FrequencySweep | Self::Fourier => 2,
            Self::Noise => 3,
        }
    }
}

impl AnalogSamples {
    pub(super) const fn mode(&self) -> SampleMode {
        match self {
            Self::DcSweep(_) => SampleMode::DcSweep,
            Self::Characteristic(_) => SampleMode::Characteristic,
            Self::Transient(_) => SampleMode::Transient,
            Self::FrequencySweep(_) => SampleMode::FrequencySweep,
            Self::Noise(_) => SampleMode::Noise,
            Self::Fourier(_) => SampleMode::Fourier,
        }
    }

    pub(super) const fn len(&self) -> usize {
        match self {
            Self::DcSweep(samples) | Self::Transient(samples) => samples.len(),
            Self::Characteristic(samples) => samples.len(),
            Self::FrequencySweep(samples) => samples.len(),
            Self::Noise(samples) => samples.samples.len(),
            Self::Fourier(samples) => samples.bins.len(),
        }
    }
}

impl Object<'_> {
    /// Read one analog channel from its saved block and column.
    /// The zero-based channel index follows the provider's signal definitions.
    ///
    /// # Errors
    /// Rejects missing or unsupported channels, invalid row geometry, and
    /// incomplete sample blocks.
    pub fn analog_trace(&self, channel: usize) -> io::Result<AnalogTrace<'_>> {
        let ObjectKind::Provider {
            signals: Signals::Analog,
            signal_count,
            ..
        } = self.kind
        else {
            return Err(invalid("TDR object is not an analog provider."));
        };
        if channel >= signal_count {
            return Err(invalid(format!(
                "TDR analog channel {channel} is out of range."
            )));
        }
        let [root, list, records @ ..] = self.records.as_slice() else {
            return Err(invalid("TDR analog provider is missing its signal list."));
        };
        let mode = SampleMode::read(*list)?;
        let definition = records.get(channel).ok_or_else(|| {
            invalid(format!(
                "TDR analog channel {channel} is missing its definition."
            ))
        })?;
        let definition = ChannelDefinition::read(*definition)?;
        let data = records
            .get(signal_count)
            .filter(|data| data.tag == PROVIDER_DATA && data.revision == 0x10)
            .ok_or_else(|| invalid("TDR analog provider is missing its primary sample data."))?;
        let samples = definition.read_samples(mode, *data, *root)?;
        let speaker_audio = match (mode, definition.speaker_channel) {
            (SampleMode::Transient, Some(channel)) => Some(SavedSpeakerAudio {
                channel,
                // FUN_01CC3E90 reads +0x4c starting at root revision 0x12.
                sample_rate: if root.revision >= 0x12 {
                    u32_at(*root, 4)?
                } else {
                    DEFAULT_PROVIDER_SAMPLE_RATE
                },
            }),
            _ => None,
        };
        Ok(AnalogTrace {
            name: definition.name,
            signal_id: definition.signal_id,
            samples,
            speaker_audio,
        })
    }
}

struct ChannelDefinition<'a> {
    name: AnalogSignalName<'a>,
    signal_id: u16,
    count: usize,
    offset: usize,
    columns: usize,
    column: usize,
    unit_code: u8,
    speaker_channel: Option<SpeakerChannel>,
}

impl<'a> ChannelDefinition<'a> {
    fn read(record: Record<'a>) -> io::Result<Self> {
        let revision = record.revision;
        if record.tag != ANALOG_SIGNAL || !(0x10..=0x16).contains(&revision) {
            return Err(invalid(format!(
                "Unsupported TDR analog signal 0x{:04X}:0x{revision:04X}.",
                record.tag
            )));
        }
        let mut at = 0;
        let SignalHeader {
            name,
            count,
            id: signal_id,
            ..
        } = read_signal_header(record, &mut at)?;
        // FUN_01CC11D0 saves the unit selector after the first signal option.
        let [unit_code] = field_at(record, at + 1)?;
        // FUN_01CC0F10 reads the speaker mode byte in signal revisions 0x14 and later.
        let speaker_channel = if revision >= 0x14 {
            match field_at::<1>(record, at + 2)?[0] {
                1 => Some(SpeakerChannel::Mono),
                2 => Some(SpeakerChannel::Left),
                3 => Some(SpeakerChannel::Right),
                _ => None,
            }
        } else {
            None
        };
        at += if revision >= 0x14 { 3 } else { 2 };

        // FUN_01CC0F10 reads an ancillary short string and two arrays before
        // the stream offset and column fields. Keep their bytes in the record.
        obss::read_string_bytes(record.payload, &mut at).map_err(invalid)?;
        at += match revision {
            0x10 => 0x66 + 0x60,
            0x11 => 0x77 + 0x70,
            _ => 0x88 + 0x80,
        };
        let (offset, columns, column, tail_size) = if revision >= 0x16 {
            let offset =
                usize::try_from(u64::from_le_bytes(field_at(record, at)?)).map_err(invalid)?;
            let columns = usize::try_from(u32_at(record, at + 8)?).map_err(invalid)?;
            let column = usize::try_from(u32_at(record, at + 12)?).map_err(invalid)?;
            (offset, columns, column, 21)
        } else {
            let offset = usize::try_from(u32_at(record, at)?).map_err(invalid)?;
            let columns = usize::from(u16::from_le_bytes(field_at(record, at + 4)?));
            let column = usize::from(u16::from_le_bytes(field_at(record, at + 6)?));
            (offset, columns, column, 11)
        };
        if record.payload.len() != at + tail_size {
            return Err(invalid(
                "TDR analog signal size does not match its revision.",
            ));
        }
        if column >= columns {
            return Err(invalid(format!(
                "TDR analog column {column} is outside width {columns}."
            )));
        }
        Ok(Self {
            name,
            signal_id,
            count,
            offset,
            columns,
            column,
            unit_code,
            speaker_channel,
        })
    }

    fn read_samples(
        &self,
        mode: SampleMode,
        data: Record<'_>,
        root: Record<'_>,
    ) -> io::Result<AnalogSamples> {
        // FUN_01CC72C0 seeks to each signal's block. Every row starts with the
        // common coordinate, followed by the mode-specific values per signal.
        let values = mode.values_per_channel();
        let row_width = self
            .columns
            .checked_mul(values)
            .and_then(|columns| columns.checked_add(1))
            .and_then(|columns| columns.checked_mul(8))
            .ok_or_else(|| invalid("TDR analog row width is too large."))?;
        let end = self
            .count
            .checked_mul(row_width)
            .and_then(|length| self.offset.checked_add(length))
            .ok_or_else(|| invalid("TDR analog sample block size is too large."))?;
        let data = data
            .payload
            .get(self.offset..end)
            .ok_or_else(|| invalid("Truncated TDR analog sample block."))?;
        let value_at = (1 + self.column * values) * 8;
        let real =
            |row: &[u8]| -> io::Result<_> { Ok([sample_at(row, 0)?, sample_at(row, value_at)?]) };
        let paired = |row: &[u8]| -> io::Result<_> {
            let [coordinate, value] = real(row)?;
            Ok([coordinate, value, sample_at(row, value_at + 8)?])
        };
        let rows = data.chunks_exact(row_width);
        Ok(match mode {
            SampleMode::DcSweep => {
                AnalogSamples::DcSweep(rows.map(real).collect::<io::Result<_>>()?)
            }
            SampleMode::Characteristic => {
                AnalogSamples::Characteristic(rows.map(paired).collect::<io::Result<_>>()?)
            }
            SampleMode::Transient => {
                AnalogSamples::Transient(rows.map(real).collect::<io::Result<_>>()?)
            }
            SampleMode::FrequencySweep => AnalogSamples::FrequencySweep(
                rows.map(|row| {
                    let [frequency_hz, magnitude, phase_radians] = paired(row)?;
                    Ok(FrequencySample {
                        frequency_hz,
                        magnitude,
                        phase_radians,
                    })
                })
                .collect::<io::Result<_>>()?,
            ),
            SampleMode::Noise => AnalogSamples::Noise(NoiseSamples {
                signal_amplitude: read_amplitude(root)?,
                unit_code: self.unit_code,
                samples: rows
                    .map(|row| {
                        let [frequency_hz, output_density, input_density] = paired(row)?;
                        Ok(NoiseSample {
                            frequency_hz,
                            output_density,
                            input_density: Some(input_density),
                            total_rms: sample_at(row, value_at + 16)?,
                        })
                    })
                    .collect::<io::Result<_>>()?,
            }),
            SampleMode::Fourier => AnalogSamples::Fourier(FourierSamples {
                metadata: FourierMetadata::read(root)?,
                unit_code: self.unit_code,
                bins: rows
                    .map(|row| {
                        let [coordinate, magnitude, phase_radians] = paired(row)?;
                        Ok(FourierSample {
                            coordinate,
                            magnitude,
                            phase_radians,
                        })
                    })
                    .collect::<io::Result<_>>()?,
            }),
        })
    }
}

fn sample_at(row: &[u8], offset: usize) -> io::Result<f64> {
    let bytes = row
        .get(offset..offset + 8)
        .and_then(|bytes| bytes.try_into().ok())
        .ok_or_else(|| invalid("TDR analog row is missing a sample value."))?;
    Ok(f64::from_le_bytes(bytes))
}
