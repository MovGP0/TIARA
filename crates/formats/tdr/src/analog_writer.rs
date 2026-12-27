use std::collections::BTreeSet;
use std::io;

use tiara_signals::SpeakerChannel;
use tiara_signals::noise::{NoiseDiagram, NoiseSample};

use tiara_signals::axis::AxisRange;

use super::encoding::{
    OwnedRecord, provider_list, provider_root, provider_root_at_sample_rate, signal_base,
};
use super::{
    ANALOG_SIGNAL, AnalogSamples, FourierSource, NewSampleProvider, ObjectKind, PROVIDER_DATA,
    Signals, invalid,
};
use super::{analog::SampleMode, noise};

#[derive(Debug, Clone, Copy)]
pub struct NewAnalogChannel<'a> {
    pub name: &'a str,
    pub signal_id: u16,
    pub samples: &'a AnalogSamples,
}

#[derive(Debug, Clone, Copy)]
pub struct NewNoiseChannel<'a> {
    pub name: &'a str,
    pub signal_id: u16,
    pub unit_code: u8,
    pub samples: &'a [NoiseSample],
}

/// Encodes mode-7 Noise Analysis channels on their common frequency grid.
///
/// # Errors
/// Rejects invalid sample values, conflicting grids, duplicate IDs and oversized data.
pub fn new_noise_provider(
    id: u32,
    signal_amplitude: f64,
    channels: &[NewNoiseChannel<'_>],
) -> io::Result<NewSampleProvider> {
    let first = channels
        .first()
        .filter(|channel| !channel.samples.is_empty())
        .ok_or_else(|| invalid("A TDR noise provider needs samples."))?;
    let root = noise::write_root(id, signal_amplitude)?;
    let columns = u32::try_from(channels.len()).map_err(invalid)?;
    let mut ids = BTreeSet::new();
    for channel in channels {
        if !ids.insert(channel.signal_id) {
            return Err(invalid(format!(
                "Duplicate TDR signal ID {}.",
                channel.signal_id
            )));
        }
        if channel.samples.len() != first.samples.len() {
            return Err(invalid("TDR noise channels must share a frequency grid."));
        }
    }
    let size = channels
        .len()
        .checked_mul(SampleMode::Noise.values_per_channel())
        .and_then(|values| values.checked_add(1))
        .and_then(|values| values.checked_mul(8))
        .and_then(|stride| stride.checked_mul(first.samples.len()))
        .ok_or_else(|| invalid("TDR noise sample block is too large."))?;
    u32::try_from(size).map_err(invalid)?;
    let mut data = Vec::new();
    data.try_reserve_exact(size).map_err(invalid)?;
    let mut bounds: Vec<_> = (0..channels.len()).map(|_| Bounds::default()).collect();
    let mut previous = 0.0;
    // FUN_01CC4F60 writes the common coordinate and FUN_01CC5030 appends the three values per channel.
    for (row, sample) in first.samples.iter().enumerate() {
        let frequency = sample.frequency_hz;
        if !frequency.is_finite() || frequency <= previous {
            return Err(invalid(
                "TDR noise frequencies must be positive and increasing.",
            ));
        }
        previous = frequency;
        data.extend(frequency.to_le_bytes());
        for (channel, bounds) in channels.iter().zip(&mut bounds) {
            let sample = channel.samples[row];
            if sample.frequency_hz.to_bits() != frequency.to_bits() {
                return Err(invalid("TDR noise channels must share a frequency grid."));
            }
            let values = noise_values(sample, channel.name)?;
            data.extend(values.into_iter().flat_map(f64::to_le_bytes));
            bounds.observe(frequency, values.into_iter().enumerate());
            if row > 0 {
                bounds.observe(
                    frequency,
                    [
                        (
                            3,
                            noise::display_value(
                                NoiseDiagram::SignalToNoise,
                                sample,
                                signal_amplitude,
                            )
                            .ok_or_else(|| invalid("Missing signal to noise ratio."))?,
                        ),
                        (4, frequency),
                    ],
                );
            }
        }
    }
    let mut records = vec![
        root,
        provider_list(channels.len(), SampleMode::Noise as u8)?,
    ];
    for (index, (channel, bounds)) in channels.iter().zip(&bounds).enumerate() {
        let payload = signal_base(
            channel.name,
            bounds.coordinate,
            1,
            channel.samples.len(),
            channel.signal_id,
        )?;
        records.push(channel_record(
            payload,
            channel.unit_code,
            None,
            bounds,
            SampleBlock {
                offset: 0,
                columns,
                column: u32::try_from(index).map_err(invalid)?,
                index: 0,
            },
        ));
    }
    Ok(analog_provider(id, channels.len(), records, data))
}

/// Encodes an analog provider from one or more channels in the same sample mode.
///
/// Channels retain their own sample coordinates and lengths. Frequency sweeps
/// use linear magnitude and phase in radians. Use [`new_fourier_provider`] for
/// Fourier channels to select the original producer's extrema calculations.
///
/// # Errors
/// Rejects invalid IDs, mixed modes, nonfinite sample values and oversized data.
pub fn new_analog_provider(
    id: u32,
    channels: &[NewAnalogChannel<'_>],
) -> io::Result<NewSampleProvider> {
    build_provider(id, channels, None)
}

/// Encodes transient speaker channels as one native interleaved sample block.
///
/// The entries in `speaker_channels` correspond to the same positions in
/// `channels`. The original WAV exporter reads both stereo channels from the
/// same provider row.
///
/// # Errors
/// Rejects invalid IDs, incompatible sample grids, and unrepresentable audio.
pub fn new_transient_audio_provider(
    id: u32,
    sample_rate: u32,
    channels: &[NewAnalogChannel<'_>],
    speaker_channels: &[Option<SpeakerChannel>],
) -> io::Result<NewSampleProvider> {
    let rows = match channels.first().map(|channel| channel.samples) {
        Some(AnalogSamples::Transient(rows)) if !rows.is_empty() => rows,
        _ => return Err(invalid("A TDR audio provider needs transient samples.")),
    };
    if channels.len() != speaker_channels.len() || !speaker_channels.iter().any(Option::is_some) {
        return Err(invalid(
            "The TDR speaker assignments do not match its channels.",
        ));
    }
    if sample_rate == 0 || sample_rate.checked_mul(4).is_none() {
        return Err(invalid("The TDR speaker sample rate is out of range."));
    }
    let mut ids = BTreeSet::new();
    let samples = channels
        .iter()
        .map(|channel| {
            if !ids.insert(channel.signal_id) {
                return Err(invalid(format!(
                    "Duplicate TDR signal ID {}.",
                    channel.signal_id
                )));
            }
            match channel.samples {
                AnalogSamples::Transient(samples) if samples.len() == rows.len() => Ok(samples),
                _ => Err(invalid(
                    "TDR speaker channels must share a transient sample grid.",
                )),
            }
        })
        .collect::<io::Result<Vec<_>>>()?;
    let mut records = vec![
        provider_root_at_sample_rate(id, sample_rate)?,
        provider_list(channels.len(), SampleMode::Transient as u8)?,
    ];
    let capacity = channels
        .len()
        .checked_add(1)
        .and_then(|width| width.checked_mul(size_of::<f64>()))
        .and_then(|row_bytes| rows.len().checked_mul(row_bytes))
        .and_then(|size| u32::try_from(size).ok())
        .ok_or_else(|| invalid("TDR speaker sample block is too large."))?;
    let mut data = Vec::new();
    data.try_reserve_exact(capacity as usize).map_err(invalid)?;
    let mut bounds = Vec::new();
    bounds.resize_with(channels.len(), Bounds::default);
    for (row, &[time, _]) in rows.iter().enumerate() {
        data.extend(time.to_le_bytes());
        for (samples, bounds) in samples.iter().zip(&mut bounds) {
            let [coordinate, value] = samples[row];
            if !time.is_finite() || coordinate.to_bits() != time.to_bits() || !value.is_finite() {
                return Err(invalid(
                    "TDR speaker channels must share a finite transient sample grid.",
                ));
            }
            data.extend(value.to_le_bytes());
            bounds.observe(time, [(0, value)]);
        }
    }
    let columns = u32::try_from(channels.len()).map_err(invalid)?;
    for (index, ((channel, &speaker), bounds)) in channels
        .iter()
        .zip(speaker_channels)
        .zip(&bounds)
        .enumerate()
    {
        let payload = signal_base(
            channel.name,
            bounds.coordinate,
            0,
            rows.len(),
            channel.signal_id,
        )?;
        let column = u32::try_from(index).map_err(invalid)?;
        records.push(channel_record(
            payload,
            1,
            speaker,
            bounds,
            SampleBlock {
                offset: 0,
                columns,
                column,
                index: 0,
            },
        ));
    }
    Ok(analog_provider(id, channels.len(), records, data))
}

/// Encodes mode-8 channels from the same Fourier analysis.
///
/// The author supplies the source because mode 8 has no Series or Spectrum
/// field. It selects the native rectangular extrema written beside each
/// channel's polar samples.
///
/// # Errors
/// Rejects invalid IDs, other sample modes, conflicting metadata, nonfinite
/// values and oversized data.
pub fn new_fourier_provider(
    id: u32,
    source: FourierSource,
    channels: &[NewAnalogChannel<'_>],
) -> io::Result<NewSampleProvider> {
    build_provider(id, channels, Some(source))
}

fn build_provider(
    id: u32,
    channels: &[NewAnalogChannel<'_>],
    fourier_source: Option<FourierSource>,
) -> io::Result<NewSampleProvider> {
    let first = channels
        .first()
        .ok_or_else(|| invalid("A TDR analog provider needs at least one channel."))?;
    let mode = first.samples.mode();
    let root = match (first.samples, fourier_source) {
        (AnalogSamples::Fourier(samples), Some(_)) => samples.metadata.write(id)?,
        (AnalogSamples::Fourier(_), None) => {
            return Err(invalid(
                "A TDR Fourier provider requires a Series or Spectrum source.",
            ));
        }
        (AnalogSamples::Noise(_), _) => {
            return Err(invalid(
                "Use the native Noise Analysis provider for noise channels.",
            ));
        }
        (_, Some(_)) => return Err(invalid("A TDR Fourier provider requires Fourier channels.")),
        (_, None) => provider_root(id)?,
    };
    let row_bytes = (1 + mode.values_per_channel()) * 8;
    let mut ids = BTreeSet::new();
    let mut size = 0_usize;
    for channel in channels {
        if channel.samples.mode() != mode {
            return Err(invalid("A TDR analog provider cannot mix sample modes."));
        }
        if matches!((first.samples, channel.samples),
            (AnalogSamples::Fourier(first), AnalogSamples::Fourier(current))
                if first.metadata.doubling_threshold.to_bits() != current.metadata.doubling_threshold.to_bits()
                    || first.metadata.reference.to_bits() != current.metadata.reference.to_bits()
        ) {
            return Err(invalid(
                "Channels in one TDR Fourier provider must share reader metadata.",
            ));
        }
        if !ids.insert(channel.signal_id) {
            return Err(invalid(format!(
                "Duplicate TDR signal ID {}.",
                channel.signal_id
            )));
        }
        size = channel
            .samples
            .len()
            .checked_mul(row_bytes)
            .and_then(|length| size.checked_add(length))
            .ok_or_else(|| invalid("TDR analog sample block is too large."))?;
    }
    u32::try_from(size).map_err(invalid)?; // Length of the compound provider's data record.
    let mut records = vec![root, provider_list(channels.len(), mode as u8)?];
    let mut data = Vec::new();
    data.try_reserve_exact(size).map_err(invalid)?;
    for (index, channel) in channels.iter().enumerate() {
        let offset = u64::try_from(data.len()).map_err(invalid)?;
        let bounds = write_samples(channel, fourier_source, &mut data)?;
        let payload = signal_base(
            channel.name,
            bounds.coordinate,
            u8::from(mode.values_per_channel() == 2),
            channel.samples.len(),
            channel.signal_id,
        )?;
        let unit_code = match channel.samples {
            AnalogSamples::Fourier(samples) => samples.unit_code,
            _ => 1,
        };
        records.push(channel_record(
            payload,
            unit_code,
            None,
            &bounds,
            SampleBlock {
                offset,
                columns: 1,
                column: 0,
                index: u32::try_from(index).map_err(invalid)?,
            },
        ));
    }
    Ok(analog_provider(id, channels.len(), records, data))
}

fn analog_provider(
    id: u32,
    signal_count: usize,
    mut records: Vec<OwnedRecord>,
    data: Vec<u8>,
) -> NewSampleProvider {
    records.push(OwnedRecord {
        tag: PROVIDER_DATA,
        revision: 0x10,
        payload: data,
    });
    NewSampleProvider {
        kind: ObjectKind::Provider {
            id,
            signals: Signals::Analog,
            signal_count,
        },
        records,
    }
}

#[derive(Debug, Clone, Copy)]
struct Extrema {
    values: AxisRange,
    at: AxisRange,
}

#[derive(Default)]
struct Bounds {
    coordinate: Option<AxisRange>,
    values: [Option<Extrema>; 8],
}

impl Bounds {
    fn observe(&mut self, coordinate: f64, values: impl IntoIterator<Item = (usize, f64)>) {
        let extent = self
            .coordinate
            .get_or_insert_with(|| AxisRange::new(coordinate, coordinate));
        extent.minimum = extent.minimum.min(coordinate);
        extent.maximum = extent.maximum.max(coordinate);
        for (index, value) in values {
            let extrema = self.values[index].get_or_insert_with(|| Extrema {
                values: AxisRange::new(value, value),
                at: AxisRange::new(coordinate, coordinate),
            });
            if value < extrema.values.minimum {
                extrema.values.minimum = value;
                extrema.at.minimum = coordinate;
            }
            if value > extrema.values.maximum {
                extrema.values.maximum = value;
                extrema.at.maximum = coordinate;
            }
        }
    }
}

fn write_samples(
    channel: &NewAnalogChannel<'_>,
    fourier_source: Option<FourierSource>,
    output: &mut Vec<u8>,
) -> io::Result<Bounds> {
    let mut bounds = Bounds::default();
    let mut write = |row: &[f64]| -> io::Result<()> {
        if row.iter().any(|value| !value.is_finite()) {
            return Err(invalid(format!(
                "TDR channel {} has an invalid sample.",
                channel.name
            )));
        }
        output.extend(row.iter().flat_map(|value| value.to_le_bytes()));
        Ok(())
    };
    match channel.samples {
        AnalogSamples::DcSweep(samples) | AnalogSamples::Transient(samples) => {
            for &[x, value] in samples {
                write(&[x, value])?;
                bounds.observe(x, [(0, value)]);
            }
        }
        AnalogSamples::Characteristic(samples) => {
            for &[time, x, y] in samples {
                write(&[time, x, y])?;
                bounds.observe(time, [(2, x), (3, y)]);
            }
        }
        AnalogSamples::FrequencySweep(samples) => {
            for sample in samples {
                let x = sample.frequency_hz;
                let magnitude = sample.magnitude;
                let phase = sample.phase_radians;
                if magnitude < 0.0 {
                    return Err(invalid(format!(
                        "TDR channel {} has a negative AC magnitude.",
                        channel.name
                    )));
                }
                write(&[x, magnitude, phase])?;
                let (sine, cosine) = phase.sin_cos();
                bounds.observe(
                    x,
                    [
                        (0, magnitude),
                        (1, phase),
                        (2, magnitude * cosine),
                        (3, magnitude * sine),
                    ],
                );
            }
        }
        AnalogSamples::Noise(_) => {
            return Err(invalid(
                "Use the native Noise Analysis provider for noise channels.",
            ));
        }
        AnalogSamples::Fourier(samples) => {
            let source = fourier_source.ok_or_else(|| {
                invalid("A TDR Fourier provider requires a Series or Spectrum source.")
            })?;
            for sample in &samples.bins {
                let coordinate = sample.coordinate;
                let magnitude = sample.magnitude;
                let phase = sample.phase_radians;
                if coordinate < 0.0 || magnitude < 0.0 {
                    return Err(invalid(format!(
                        "TDR Fourier channel {} has a negative coordinate or magnitude.",
                        channel.name
                    )));
                }
                write(&[coordinate, magnitude, phase])?;
                let [real, imaginary] = source.rectangular_cache(*sample);
                if !real.is_finite() || !imaginary.is_finite() {
                    return Err(invalid(format!(
                        "TDR Fourier channel {} has unrepresentable rectangular bounds.",
                        channel.name
                    )));
                }
                bounds.observe(
                    coordinate,
                    [(0, magnitude), (1, phase), (2, real), (3, imaginary)],
                );
            }
        }
    }
    Ok(bounds)
}

#[derive(Clone, Copy)]
struct SampleBlock {
    offset: u64,
    columns: u32,
    column: u32,
    index: u32,
}

fn channel_record(
    mut payload: Vec<u8>,
    unit_code: u8,
    speaker_channel: Option<SpeakerChannel>,
    bounds: &Bounds,
    block: SampleBlock,
) -> OwnedRecord {
    let speaker_mode = match speaker_channel {
        None => 0,
        Some(SpeakerChannel::Mono) => 1,
        Some(SpeakerChannel::Left) => 2,
        Some(SpeakerChannel::Right) => 3,
    };
    payload.extend([0, unit_code, speaker_mode, 1, 0]);

    // FUN_01CC11D0 stores the extrema and their coordinates in separate tables.
    // An unused entry has a set marker byte and no extrema or coordinates.
    let zero = AxisRange::new(0.0, 0.0);
    for entry in bounds.values {
        write_range(&mut payload, entry.map_or(zero, |entry| entry.values));
        payload.push(u8::from(entry.is_none()));
    }
    for entry in bounds.values {
        write_range(&mut payload, entry.map_or(zero, |entry| entry.at));
    }

    // Revision 0x16 stores a 64-bit offset and three 32-bit block fields.
    payload.extend(block.offset.to_le_bytes());
    payload.extend(block.columns.to_le_bytes());
    payload.extend(block.column.to_le_bytes());
    payload.extend(block.index.to_le_bytes());
    payload.push(0);
    OwnedRecord {
        tag: ANALOG_SIGNAL,
        revision: 0x16,
        payload,
    }
}

fn write_range(payload: &mut Vec<u8>, range: AxisRange) {
    payload.extend(range.minimum.to_le_bytes());
    payload.extend(range.maximum.to_le_bytes());
}

fn noise_values(sample: NoiseSample, name: &str) -> io::Result<[f64; 3]> {
    let values = [
        sample.output_density,
        sample.input_density.ok_or_else(|| {
            invalid(format!(
                "TDR cannot store undefined input noise for {} at {} Hz (zero gain).",
                name, sample.frequency_hz
            ))
        })?,
        sample.total_rms,
    ];
    if values
        .iter()
        .any(|value| !value.is_finite() || *value < 0.0)
    {
        return Err(invalid(format!(
            "TDR noise channel {name} has an invalid sample."
        )));
    }
    Ok(values)
}
