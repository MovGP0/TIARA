//! Audio generated from the owning transient result page.

use std::collections::BTreeSet;
#[cfg(any(feature = "desktop", test))]
use std::path::Path;
use std::sync::Arc;

use serde::Serialize;
use tiara_circuit::spice_netlist::{SpeakerChannel, SpeakerOutput};
use tiara_core::diagram_persistence::tdr::DEFAULT_PROVIDER_SAMPLE_RATE;
use tiara_formats::wav_audio::{AccumulatorMode, ChannelCount, PcmAccumulator};

#[cfg(any(feature = "desktop", test))]
use super::Workspace;
use super::result_archive::{ArchivedCurveIndex, ArchivedResult};
use super::{AnalysisRun, Editor};

const fn missing_audio(selection: Option<&[usize]>) -> &'static str {
    if selection.is_some() {
        "The selected curves have no speaker audio."
    } else {
        "The first curve group has no speaker audio."
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeakerAudio {
    sample_rate: u32,
    curves: Vec<SpeakerCurve>,
}

#[derive(Debug, Clone, Serialize)]
struct SpeakerCurve {
    column: usize,
    channel: SpeakerChannel,
}

impl SpeakerAudio {
    pub(super) fn transient(first_column: usize, speakers: &[SpeakerOutput]) -> Self {
        Self {
            // FUN_01cc3810 initializes the offline result provider's audio rate.
            sample_rate: DEFAULT_PROVIDER_SAMPLE_RATE,
            curves: speakers
                .iter()
                .enumerate()
                .map(|(index, speaker)| SpeakerCurve {
                    column: first_column + index,
                    channel: speaker.channel,
                })
                .collect(),
        }
    }

    pub(super) const fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub(super) fn channel_at(&self, column: usize) -> Option<SpeakerChannel> {
        self.curves
            .iter()
            .find(|curve| curve.column == column)
            .map(|curve| curve.channel)
    }

    fn channels(
        &self,
        width: usize,
        selection: Option<&[usize]>,
    ) -> Result<Channels<usize>, String> {
        let selected = if let Some(columns) = selection {
            if columns.iter().any(|&column| column == 0 || column >= width) {
                return Err("The result has no curve at a selected column.".into());
            }
            Some(columns.iter().copied().collect::<BTreeSet<_>>())
        } else {
            None
        };
        let curves = self.curves.iter().filter(|curve| {
            selected
                .as_ref()
                .is_none_or(|columns| columns.contains(&curve.column))
        });
        if curves
            .clone()
            .any(|curve| curve.column == 0 || curve.column >= width)
        {
            return Err("A speaker curve no longer matches the result table.".into());
        }
        choose_channels(curves.map(|curve| (curve.channel, curve.column)), selection)
    }
}

#[derive(Clone, Copy)]
enum Channels<T> {
    Mono(T),
    Stereo { left: Option<T>, right: Option<T> },
}

impl<T> Channels<T> {
    fn parts(self) -> (ChannelCount, Option<T>, Option<T>) {
        match self {
            Self::Mono(channel) => (ChannelCount::Mono, Some(channel), None),
            Self::Stereo { left, right } => (ChannelCount::Stereo, left, right),
        }
    }

    fn map<U>(self, convert: impl Fn(T) -> U) -> Channels<U> {
        match self {
            Self::Mono(channel) => Channels::Mono(convert(channel)),
            Self::Stereo { left, right } => Channels::Stereo {
                left: left.map(&convert),
                right: right.map(convert),
            },
        }
    }
}

fn choose_channels<T>(
    curves: impl IntoIterator<Item = (SpeakerChannel, T)>,
    selection: Option<&[usize]>,
) -> Result<Channels<T>, String> {
    let mut left = None;
    let mut right = None;
    // FUN_01a88440 and FUN_01a88cd0 scan in diagram order.
    for (channel, source) in curves {
        match channel {
            SpeakerChannel::Mono => return Ok(Channels::Mono(source)),
            SpeakerChannel::Left => left = Some(source),
            SpeakerChannel::Right => right = Some(source),
        }
    }
    if left.is_none() && right.is_none() {
        return Err(missing_audio(selection).into());
    }
    Ok(Channels::Stereo { left, right })
}

enum AudioDataSource {
    Computed(Channels<usize>),
    Archived(Channels<ArchivedCurveIndex>),
}

/// Owns the samples shown when the Results command opened a picker.
pub struct ResultAudioSource(Arc<AnalysisRun>);

impl ResultAudioSource {
    /// Resolves audio-bearing curves after a destination has been chosen.
    ///
    /// # Errors
    /// Refuses missing speaker audio, invalid columns and incomplete result data.
    pub fn prepare(
        self,
        plot_index: usize,
        selection: Option<&[usize]>,
    ) -> Result<PreparedResultAudio, String> {
        let run = self.0;
        if let Some(archive) = &run.archive {
            let candidates = archive.audio_candidates(plot_index, selection)?;
            let channels = choose_channels(
                candidates
                    .iter()
                    .map(|(index, audio)| (audio.channel, (*index, audio.sample_rate))),
                selection,
            )?;
            let (_, first, second) = channels.parts();
            if first
                .zip(second)
                .is_some_and(|(first, second)| first.1 != second.1)
            {
                return Err("The selected speaker channels have different sample rates.".into());
            }
            let (_, sample_rate) = first.or(second).ok_or_else(|| missing_audio(selection))?;
            return Ok(PreparedResultAudio {
                run,
                source: AudioDataSource::Archived(channels.map(|(index, _)| index)),
                sample_rate,
            });
        }
        let audio = run
            .speaker_audio
            .as_ref()
            .ok_or_else(|| missing_audio(selection))?;
        if run.domain != "time" || run.table.rows.is_empty() {
            return Err("Select a transient result with speaker samples.".into());
        }
        let channels = audio.channels(run.table.columns.len(), selection)?;
        let sample_rate = audio.sample_rate;
        Ok(PreparedResultAudio {
            run,
            source: AudioDataSource::Computed(channels),
            sample_rate,
        })
    }
}

/// A result snapshot prepared for encoding outside the editor lock.
pub struct PreparedResultAudio {
    run: Arc<AnalysisRun>,
    source: AudioDataSource,
    sample_rate: u32,
}

impl PreparedResultAudio {
    /// Encodes the captured result with the original offline sample grid.
    ///
    /// # Errors
    /// Refuses invalid sample rows and audio exceeding the WAV size field.
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        match self.source {
            AudioDataSource::Computed(source) => {
                let (channels, first, second) = source.parts();
                let rows = self.run.table.rows.iter().map(|row| {
                    let value = |column| row.get(column).copied().unwrap_or(f64::NAN);
                    Ok([
                        value(0),
                        first.map_or(0.0, value),
                        second.map_or(0.0, value),
                    ])
                });
                encode_rows(channels, self.sample_rate, rows)
            }
            AudioDataSource::Archived(source) => {
                let archive = self
                    .run
                    .archive
                    .as_ref()
                    .ok_or("The result has no archived samples.")?;
                let (channels, first, second) = source.parts();
                let rows = archive_rows(archive, first, second)?;
                encode_rows(channels, self.sample_rate, rows)
            }
        }
    }
}

fn archive_rows(
    archive: &ArchivedResult,
    first: Option<ArchivedCurveIndex>,
    second: Option<ArchivedCurveIndex>,
) -> Result<impl Iterator<Item = Result<[f64; 3], String>> + Clone + '_, String> {
    let first = first.map(|index| archive.audio_points(index));
    let second = second.map(|index| archive.audio_points(index));
    let axis = first
        .or(second)
        .ok_or("The result has no archived speaker samples.")?;
    if axis.is_empty() {
        return Err("The result has no archived speaker samples.".into());
    }
    if first
        .zip(second)
        .is_some_and(|(first, second)| first.len() != second.len())
    {
        return Err("The archived speaker channels have different time grids.".into());
    }
    Ok(axis.iter().enumerate().map(move |(row, point)| {
        let [time, _] =
            point.ok_or("The archive contains missing or non-finite speaker samples.")?;
        let value = |channel: Option<&[Option<[f64; 2]>]>| {
            let Some(channel) = channel else {
                return Ok(0.0);
            };
            let [coordinate, value] = channel[row]
                .ok_or("The archive contains missing or non-finite speaker samples.")?;
            if coordinate.to_bits() != time.to_bits() {
                return Err("The archived speaker channels have different time grids.");
            }
            Ok(value)
        };
        Ok([time, value(first)?, value(second)?])
    }))
}

fn encode_rows(
    channels: ChannelCount,
    sample_rate: u32,
    rows: impl Iterator<Item = Result<[f64; 3], String>> + Clone,
) -> Result<Vec<u8>, String> {
    if sample_rate == 0
        || sample_rate
            .checked_mul(u32::from(channels.get()) * 2)
            .is_none()
    {
        return Err("The speaker sample rate is out of range.".into());
    }
    let mut end = 0.0;
    for row in rows.clone() {
        let [time, first, second] = row?;
        if !time.is_finite() || time < end {
            return Err("Speaker audio needs finite, ordered times at or after zero.".into());
        }
        if !first.is_finite() || !second.is_finite() {
            return Err("The result contains missing or non-finite speaker samples.".into());
        }
        end = time;
    }
    let mut pcm = PcmAccumulator::new(channels.get(), sample_rate, 0.0, AccumulatorMode::Offline);
    pcm.reserve_offline_through(end)
        .map_err(|why| why.to_string())?;
    for row in rows {
        let [time, first, second] = row?;
        pcm.resample_point(time, first, second);
    }
    let size = pcm
        .samples()
        .len()
        .checked_mul(2)
        .and_then(|size| size.checked_add(44))
        .ok_or("The encoded speaker audio does not fit in memory.")?;
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(size)
        .map_err(|why| why.to_string())?;
    pcm.finish_to_writer(&mut bytes)
        .map_err(|why| why.to_string())?;
    Ok(bytes)
}

impl Editor {
    /// Retains the result page without evaluating its curve selection.
    ///
    /// # Errors
    /// Refuses missing or stale result pages.
    pub fn result_audio_source(
        &self,
        page_id: &str,
        sample_revision: Option<&str>,
    ) -> Result<ResultAudioSource, String> {
        let run = self
            .result_pages
            .snapshot(page_id)
            .ok_or("The result page no longer exists.")?;
        if run.sample_revision.as_deref() != sample_revision {
            return Err("The result changed. Select the current curves again.".into());
        }
        Ok(ResultAudioSource(run.clone()))
    }

    /// Captures the selected speaker curves of a transient result.
    ///
    /// Pass no selection to use the result's default curve group.
    ///
    /// # Errors
    /// Refuses missing pages, stale samples, and invalid or non-audio selections.
    pub fn prepare_result_audio(
        &self,
        page_id: &str,
        sample_revision: Option<&str>,
        plot_index: usize,
        selection: Option<&[usize]>,
    ) -> Result<PreparedResultAudio, String> {
        self.result_audio_source(page_id, sample_revision)?
            .prepare(plot_index, selection)
    }

    /// Checks the result after encoding outside the editor lock.
    ///
    /// # Errors
    /// Refuses deleted, replaced, or foreign result pages.
    pub fn validate_result_audio(&self, prepared: &PreparedResultAudio) -> Result<(), String> {
        if self
            .result_pages
            .snapshot(&prepared.run.id)
            .is_some_and(|run| Arc::ptr_eq(run, &prepared.run))
        {
            Ok(())
        } else {
            Err("The result changed or closed during audio preparation.".into())
        }
    }
}

#[cfg(any(feature = "desktop", test))]
impl Workspace {
    /// Writes encoded speaker audio after checking the result and destination.
    ///
    /// # Errors
    /// Refuses stale audio, replacements of open circuit files, and file-system errors.
    pub fn finish_result_audio_export(
        &self,
        prepared: &PreparedResultAudio,
        bytes: &[u8],
        destination: &Path,
    ) -> Result<(), String> {
        self.active().validate_result_audio(prepared)?;
        self.protect_output_path(destination)?;
        tiara_formats::atomic_file::write(destination, bytes)
            .map_err(|why| format!("The WAV file could not be saved: {why}"))
    }
}

#[cfg(test)]
mod tests;
