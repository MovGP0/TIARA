use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use serde::Deserialize;
use tiara_core::ac_response::{self, Quantity};
use tiara_core::diagram_persistence::tdr::{
    self, AnalogSamples, ChartPen, CoordinateMode, CurveView, FourierMetadata, FourierSamples,
    FourierSource, FrequencySample, NewAnalogChannel, NewChartCoordinates, NewChartCurve,
    NewChartPage, NewNoiseChannel, NewSampleProvider,
};
use tiara_simulation::noise::NoiseDiagram;

use crate::editor::fourier::{SeriesResult, polar_sample};
use crate::editor::noise_analysis::ComputedNoise;
use crate::editor::pages::ComputedArchiveFile;
use crate::{AnalysisRun, AnalysisStatus, AxisPresentation, CurvePresentation, Editor, Workspace};

use super::presentation::{ComputedAxis, chart_pen, legacy_bytes};
use super::verify_archive_destination;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputedArchivePlot {
    pub x: AxisPresentation,
    pub y: AxisPresentation,
    pub unzoomed_x: [f64; 2],
    pub unzoomed_y: [f64; 2],
    pub curves: Vec<CurvePresentation>,
    #[serde(default)]
    pub view: super::ArchiveView,
    #[serde(default)]
    pub drawings: Vec<super::ArchiveDrawing>,
    #[serde(default)]
    pub rows: Vec<ComputedArchiveRow>,
    #[serde(default)]
    pub text: Vec<super::ArchiveLabel>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputedArchiveRow {
    pub indexes: Vec<usize>,
    pub x: AxisPresentation,
    pub y: AxisPresentation,
    pub unzoomed_x: [f64; 2],
    pub unzoomed_y: [f64; 2],
}

/// Owns the selected computed page and its presentation while choosing a path.
pub struct PreparedComputedArchiveSave {
    run: Arc<AnalysisRun>,
    title: String,
    plots: Vec<ComputedArchivePlot>,
    previous: Option<Arc<ComputedArchiveFile>>,
}

pub struct EncodedComputedArchiveSave {
    prepared: PreparedComputedArchiveSave,
    bytes: Vec<u8>,
}

impl PreparedComputedArchiveSave {
    #[must_use]
    pub fn path(&self) -> Option<&Path> {
        self.previous.as_ref().map(|file| file.path.as_path())
    }

    /// Builds the native document without changing the open result page.
    /// # Errors
    /// Refuses unrepresentable sample data, names and presentation.
    pub fn encode(mut self) -> Result<EncodedComputedArchiveSave, String> {
        let mut labels = Vec::new();
        let mut drawings = Vec::new();
        for (index, plot) in self.plots.iter_mut().enumerate() {
            drawings.extend(plot.drawings.drain(..).map(|drawing| (index, drawing)));
            for label in plot.text.drain(..) {
                let row = label
                    .anchor
                    .filter(|&i| i < plot.curves.len())
                    .and_then(|i| {
                        if plot.rows.is_empty() {
                            Some(0)
                        } else {
                            plot.rows.iter().position(|r| r.indexes.contains(&i))
                        }
                    });
                label.check_owner(index, row)?;
                labels.push((index, label));
            }
        }
        let view = super::view::ComputedView::collect(&self.plots)?;
        let bytes = encode_run(&self.run, &self.title, std::mem::take(&mut self.plots))?;
        let bytes = view.apply(bytes)?;
        let bytes = super::labels::on_computed(bytes, &labels)?;
        let bytes = super::drawings::on_computed(bytes, &drawings)?;
        Ok(EncodedComputedArchiveSave {
            prepared: self,
            bytes,
        })
    }
}

impl Editor {
    /// Captures a computed analog result and its current plot presentation.
    /// # Errors
    /// Refuses missing pages and result formats outside the analog save workflow.
    pub fn prepare_computed_archive_save(
        &self,
        id: &str,
        sample_revision: Option<&str>,
        plots: Vec<ComputedArchivePlot>,
    ) -> Result<PreparedComputedArchiveSave, String> {
        let run = self
            .result_pages
            .snapshot(id)
            .ok_or("The result page no longer exists.")?;
        if run.archive.is_some() || run.engine == "Built-in logic solver" {
            return Err("Select a computed analog result to save.".into());
        }
        if run.sample_revision.as_deref() != sample_revision {
            return Err(
                "The computed result changed before saving. Save the current result again.".into(),
            );
        }
        let title = self
            .result_pages
            .name(id)
            .ok_or("The result page no longer exists.")?
            .to_owned();
        Ok(PreparedComputedArchiveSave {
            run: run.clone(),
            title,
            plots,
            previous: self.result_pages.computed_archive(id).cloned(),
        })
    }

    fn finish_computed_archive_save(
        &mut self,
        encoded: EncodedComputedArchiveSave,
        destination: &Path,
    ) -> Result<AnalysisStatus, String> {
        let EncodedComputedArchiveSave { prepared, bytes } = encoded;
        let id = &prepared.run.id;
        let same_file = match (self.result_pages.computed_archive(id), &prepared.previous) {
            (Some(current), Some(previous)) => Arc::ptr_eq(current, previous),
            (None, None) => true,
            _ => false,
        };
        if !self
            .result_pages
            .snapshot(id)
            .is_some_and(|run| Arc::ptr_eq(run, &prepared.run))
            || self.result_pages.name(id) != Some(prepared.title.as_str())
            || !same_file
        {
            return Err(
                "The computed result changed while saving. Save the current result again.".into(),
            );
        }
        if let Some(previous) = &prepared.previous {
            verify_archive_destination(&previous.path, &previous.bytes, destination)?;
        }
        tiara_formats::atomic_file::write(destination, &bytes)
            .map_err(|error| format!("The diagram archive could not be saved: {error}"))?;
        self.result_pages.set_computed_archive(
            id,
            ComputedArchiveFile {
                path: destination.into(),
                bytes,
            },
        )?;
        Ok(self.analysis_status())
    }
}

impl Workspace {
    /// Writes a validated computed result to the chosen native archive path.
    /// # Errors
    /// Refuses a stale result, a protected destination or a failed write.
    pub fn finish_computed_archive_save(
        &mut self,
        encoded: EncodedComputedArchiveSave,
        destination: &Path,
    ) -> Result<AnalysisStatus, String> {
        self.protect_output_path(destination)?;
        self.active_mut()
            .finish_computed_archive_save(encoded, destination)
    }
}

struct ComputedGroup {
    rows: Vec<(ComputedAxis, ComputedAxis)>,
    decibels: bool,
    curves: Vec<NewChartCurve<'static>>,
}

impl ComputedGroup {
    fn coordinates(&self, mode: CoordinateMode) -> Result<NewChartCoordinates<'_>, String> {
        let mut axes = Vec::new();
        let mut grids = Vec::new();
        for (x, y) in &self.rows {
            grids.push([axes.len(), axes.len() + 1]);
            axes.push(x.chart(0, false)?);
            axes.push(y.chart(1, self.decibels)?);
        }
        Ok(NewChartCoordinates {
            mode,
            axes,
            curves: self.curves.clone(),
            grids,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Column {
    value: usize,
    phase: Option<usize>,
}

type ChannelMap = BTreeMap<(Column, String), u16>;

fn encode_run(
    run: &AnalysisRun,
    title: &str,
    plots: Vec<ComputedArchivePlot>,
) -> Result<Vec<u8>, String> {
    if let Some(series) = &run.fourier_series {
        return encode_series(run, series, title, plots);
    }
    if let Some(noise) = &run.noise {
        return encode_noise(noise, title, plots);
    }
    let mut channels = ChannelMap::new();
    let groups = match run.domain {
        "point" | "sweep" | "time" if run.plots.is_none() => {
            table_groups(run, plots, &mut channels)?
        }
        "frequency" => ac_groups(run, plots, &mut channels)?,
        _ => return Err("This computed result has no native chart mapping yet.".into()),
    };
    let data: Vec<_> = channels
        .iter()
        .map(|((column, name), id)| (name, id, samples(run, *column)))
        .collect();
    let signals: Vec<_> = data
        .iter()
        .map(|(name, id, samples)| NewAnalogChannel {
            name,
            signal_id: **id,
            samples,
        })
        .collect();
    let provider = run
        .speaker_audio
        .as_ref()
        .map_or_else(
            || tdr::new_analog_provider(1, &signals),
            |audio| {
                let assignments = channels
                    .keys()
                    .map(|(column, _)| audio.channel_at(column.value))
                    .collect::<Vec<_>>();
                tdr::new_transient_audio_provider(1, audio.sample_rate(), &signals, &assignments)
            },
        )
        .map_err(|error| error.to_string())?;
    encode_page(title, &groups, &provider, CoordinateMode::Continuous)
}

fn encode_noise(
    noise: &ComputedNoise,
    title: &str,
    plots: Vec<ComputedArchivePlot>,
) -> Result<Vec<u8>, String> {
    let [mut plot]: [ComputedArchivePlot; 1] = plots
        .try_into()
        .map_err(|_| "A Noise Analysis page needs one chart presentation.")?;
    if noise.diagram == NoiseDiagram::SignalToNoise {
        native_snr_range(
            noise,
            &mut plot.y,
            &mut plot.unzoomed_y,
            0..plot.curves.len(),
        );
        for row in &mut plot.rows {
            native_snr_range(
                noise,
                &mut row.y,
                &mut row.unzoomed_y,
                row.indexes.iter().copied(),
            );
        }
    }
    let mut channels = ChannelMap::new();
    let group = group(
        plot,
        CurveView::Noise(noise.diagram),
        noise.diagram == NoiseDiagram::SignalToNoise,
        (0..noise.result.channels.len()).map(|value| Column { value, phase: None }),
        &mut channels,
    )?;
    let signals = channels
        .iter()
        .map(|((column, name), id)| NewNoiseChannel {
            name,
            signal_id: *id,
            // All mode-7 taps are voltages, including the calibrated 1 V/A
            // current monitors. The chart retains the requested display units.
            unit_code: 1,
            samples: &noise.result.channels[column.value].samples,
        })
        .collect::<Vec<_>>();
    let provider = tdr::new_noise_provider(1, noise.result.signal_amplitude, &signals)
        .map_err(|error| error.to_string())?;
    encode_page(title, &[group], &provider, CoordinateMode::Continuous)
}

// Physical S/N gaps do not contribute to TIARA's automatic scale. Native
// mode 7 fills them, so include its bounds without disturbing a user's zoom.
fn native_snr_range(
    noise: &ComputedNoise,
    axis: &mut AxisPresentation,
    limits: &mut [f64; 2],
    indexes: impl Iterator<Item = usize>,
) {
    if axis.manual_scale || axis.scale != crate::result_axis::AxisScale::Linear {
        return;
    }
    let unzoomed = [axis.lower, axis.upper].map(f64::to_bits) == limits.map(f64::to_bits);
    for channel in indexes.filter_map(|index| noise.result.channels.get(index)) {
        // Integrated RMS starts at zero and never decreases. The first and
        // last samples therefore cover both possible native display limits.
        for &sample in channel
            .samples
            .first()
            .into_iter()
            .chain(channel.samples.last())
        {
            if let Some(value) =
                tdr::noise_display_value(noise.diagram, sample, noise.result.signal_amplitude)
            {
                limits[0] = limits[0].min(value);
                limits[1] = limits[1].max(value);
            }
        }
    }
    if unzoomed {
        [axis.lower, axis.upper] = *limits;
    }
}

fn encode_series(
    run: &AnalysisRun,
    series: &SeriesResult,
    title: &str,
    plots: Vec<ComputedArchivePlot>,
) -> Result<Vec<u8>, String> {
    let plots: [ComputedArchivePlot; 2] = plots
        .try_into()
        .map_err(|_| "Fourier Series needs two chart presentations.")?;
    let bins = run
        .table
        .rows
        .iter()
        .map(|row| match row.as_slice() {
            &[order, _, real, imaginary] => Ok(polar_sample(order, real, imaginary)),
            _ => Err("Invalid Fourier Series coefficient row."),
        })
        .collect::<Result<Vec<_>, _>>()?;
    if bins.is_empty() {
        return Err("The Fourier Series has no coefficients.".into());
    }
    let samples = AnalogSamples::Fourier(FourierSamples {
        metadata: FourierMetadata::default(),
        unit_code: 1, // FUN_01143830 selects this unit code for Series.
        bins,
    });
    let mut channels = ChannelMap::new();
    let groups = plots
        .into_iter()
        .zip(series.views())
        .map(|(plot, view)| {
            group(
                plot,
                CurveView::Fourier(view),
                false,
                [Column {
                    value: 2,
                    phase: Some(3),
                }],
                &mut channels,
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    let signals = channels
        .iter()
        .map(|((_, name), id)| NewAnalogChannel {
            name,
            signal_id: *id,
            samples: &samples,
        })
        .collect::<Vec<_>>();
    let provider = tdr::new_fourier_provider(1, FourierSource::Series, &signals)
        .map_err(|error| error.to_string())?;
    encode_page(title, &groups, &provider, CoordinateMode::HarmonicStems)
}

fn encode_page(
    title: &str,
    groups: &[ComputedGroup],
    provider: &NewSampleProvider,
    mode: CoordinateMode,
) -> Result<Vec<u8>, String> {
    let title = legacy_bytes(title)?;
    let coordinates = groups
        .iter()
        .map(|group| group.coordinates(mode))
        .collect::<Result<_, _>>()?;
    let page = NewChartPage {
        title: &title,
        coordinates,
        adjust_x: false,
        adjust_y: false,
    };
    tdr::encode_charts(&[provider.as_object()], &[page]).map_err(|error| error.to_string())
}

fn table_groups(
    run: &AnalysisRun,
    plots: Vec<ComputedArchivePlot>,
    channels: &mut ChannelMap,
) -> Result<Vec<ComputedGroup>, String> {
    let [plot]: [ComputedArchivePlot; 1] = plots
        .try_into()
        .map_err(|_| "An analog table needs one chart presentation.")?;
    let width = run.table.columns.len();
    let first_output = usize::from(run.domain != "point");
    if width <= first_output
        || run.table.rows.is_empty()
        || run
            .table
            .rows
            .iter()
            .any(|row| row.len() != width || row.iter().any(|value| !value.is_finite()))
    {
        return Err("The computed analog sample table is invalid.".into());
    }
    let columns = (first_output..width).map(|value| Column { value, phase: None });
    Ok(vec![group(
        plot,
        CurveView::Values,
        false,
        columns,
        channels,
    )?])
}

fn ac_groups(
    run: &AnalysisRun,
    plots: Vec<ComputedArchivePlot>,
    channels: &mut ChannelMap,
) -> Result<Vec<ComputedGroup>, String> {
    let ac = run
        .plots
        .as_ref()
        .filter(|ac| !ac.is_empty() && ac.len() == plots.len())
        .ok_or("The AC chart presentation no longer matches the result.")?;
    let pairs = ac_response::response_column_pairs(&run.table.columns, &run.table.rows)?;
    let by_name: BTreeMap<_, _> = pairs
        .into_iter()
        .map(|(value, phase)| {
            (
                run.table.columns[value].as_str(),
                Column {
                    value,
                    phase: Some(phase),
                },
            )
        })
        .collect();
    ac.iter()
        .zip(plots)
        .map(|(source, plot)| {
            let quantity = source
                .ac_quantity()
                .ok_or("This frequency view has no native AC chart mapping.")?;
            let columns = source
                .curves
                .iter()
                .map(|curve| {
                    by_name
                        .get(curve.name.as_str())
                        .copied()
                        .ok_or("The AC curve has no source magnitude and phase columns.")
                })
                .collect::<Result<Vec<_>, _>>()?;
            let view = match quantity {
                Quantity::Amplitude | Quantity::Decibels => CurveView::Amplitude,
                Quantity::Phase => CurveView::Phase,
                Quantity::Nyquist => CurveView::Nyquist,
                Quantity::Delay => CurveView::GroupDelay,
            };
            group(
                plot,
                view,
                quantity == Quantity::Decibels,
                columns,
                channels,
            )
        })
        .collect()
}

fn group(
    plot: ComputedArchivePlot,
    view: CurveView,
    decibels: bool,
    columns: impl IntoIterator<Item = Column, IntoIter: ExactSizeIterator>,
    channels: &mut ChannelMap,
) -> Result<ComputedGroup, String> {
    let columns = columns.into_iter();
    if columns.len() != plot.curves.len() || plot.curves.is_empty() {
        return Err("The curve presentation no longer matches the computed result.".into());
    }
    let mut curves: Vec<_> = columns
        .zip(plot.curves)
        .map(|(column, curve)| {
            let curve = curve.validated()?;
            let pen: ChartPen = chart_pen(&curve)?;
            let next = channels.len();
            let key = (column, curve.title);
            let signal_id = if let Some(id) = channels.get(&key) {
                *id
            } else {
                let id = u16::try_from(next)
                    .map_err(|_| "There are too many native result channels.")?;
                channels.insert(key, id);
                id
            };
            Ok(NewChartCurve {
                provider_id: 1,
                signal_id,
                axes: [0, 1],
                view,
                pen,
                member_selector: None,
            })
        })
        .collect::<Result<_, String>>()?;
    let rows = if plot.rows.is_empty() {
        vec![(
            ComputedAxis::new(plot.x, plot.unzoomed_x)?,
            ComputedAxis::new(plot.y, plot.unzoomed_y)?,
        )]
    } else {
        bind_rows(plot.rows, &mut curves)?
    };
    Ok(ComputedGroup {
        rows,
        decibels,
        curves,
    })
}

// Keep native curve and provider order intact. Only the axis references change.
fn bind_rows(
    rows: Vec<ComputedArchiveRow>,
    curves: &mut [NewChartCurve<'_>],
) -> Result<Vec<(ComputedAxis, ComputedAxis)>, String> {
    let mut assigned = vec![false; curves.len()];
    let mut axes = Vec::new();
    for row in rows {
        if row.indexes.is_empty() {
            return Err("A diagram row needs at least one curve.".into());
        }
        let x = 2 * axes.len();
        for index in row.indexes {
            let used = assigned
                .get_mut(index)
                .ok_or("The diagram row refers to a missing curve.")?;
            if std::mem::replace(used, true) {
                return Err("A curve cannot belong to multiple diagram rows.".into());
            }
            curves[index].axes = [x, x + 1];
        }
        axes.push((
            ComputedAxis::new(row.x, row.unzoomed_x)?,
            ComputedAxis::new(row.y, row.unzoomed_y)?,
        ));
    }
    if assigned.contains(&false) {
        return Err("Every curve must belong to a diagram row.".into());
    }
    Ok(axes)
}

fn samples(run: &AnalysisRun, column: Column) -> AnalogSamples {
    let rows = &run.table.rows;
    if let Some(phase) = column.phase {
        return AnalogSamples::FrequencySweep(
            rows.iter()
                .map(|row| FrequencySample {
                    frequency_hz: row[0],
                    magnitude: row[column.value],
                    phase_radians: row[phase].to_radians(),
                })
                .collect(),
        );
    }
    let points = rows
        .iter()
        .map(|row| {
            let x = if run.domain == "point" { 0.0 } else { row[0] };
            [x, row[column.value]]
        })
        .collect();
    if run.domain == "time" {
        AnalogSamples::Transient(points)
    } else {
        AnalogSamples::DcSweep(points)
    }
}
