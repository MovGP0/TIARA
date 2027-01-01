use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::Serialize;
use tiara_core::diagram_axis::AxisScale;
use tiara_core::diagram_persistence::tdr::{
    self, AnalogSamples, ArchiveText, ChartAxis, ChartCoordinates, ChartCurve, ChartFont, ChartPen,
    CurveSourceKind, CurveView, DigitalBus, FrequencySample, Object, ObjectKind, SavedSpeakerAudio,
};
use tiara_format_ports::{Export, ExportMapper, Import, ImportMapper};
use tiara_simulation::ac_response;
use tiara_simulation::analysis_request::{AcDiagram, AcTransferSettings};
use tiara_simulation::simulator::Table;

use crate::result_axis::{AxisFont, AxisNumberFormat};
use crate::result_presentation::{BusDisplay, Markers, PenStyle};

use super::analysis::{RunTable, next_result_id};
use super::context::DocumentContext;
use super::fourier::{series_points, series_title};
use super::{AnalysisRun, AnalysisStatus, Editor};

pub mod csd;
mod figures;
mod save;
mod text;
#[cfg(any(feature = "desktop", test))]
mod timing;
pub use save::{
    ArchiveAxis, ArchiveDrawing, ArchiveFigureAction, ArchiveLabel, ArchiveLayout,
    ArchiveTextAction, ArchiveView, ComputedArchivePlot, EncodedComputedArchiveSave,
    PreparedComputedArchiveSave, PreparedResultArchiveSave,
};

#[derive(Debug, Clone, Serialize)]
pub struct ArchivedResult {
    #[serde(rename = "figureRevision")]
    figure_revision: u32,
    plots: Vec<ArchivedPlot>,
    #[serde(skip)]
    pub path: Option<Arc<Path>>,
    #[serde(skip)]
    pub bytes: Arc<[u8]>,
    #[serde(skip)]
    draft: Arc<[u8]>,
    #[serde(skip)]
    pub native_page: u32,
}

pub(super) type ArchivedCurveIndex = (usize, usize);

impl ArchivedResult {
    /// Borrow the saved analog functions without decoding the archive again.
    /// Logic lanes use transitions, and Nyquist loci have no independent axis.
    #[cfg(feature = "desktop")]
    pub(super) fn analog_curves(&self) -> impl Iterator<Item = (&str, &str, &ac_response::Curve)> {
        self.plots.iter().flat_map(|plot| {
            plot.curves
                .iter()
                .filter(|curve| curve.view != CurveView::Nyquist)
                .map(move |curve| (plot.title.as_str(), plot.axes.x_label.as_str(), &curve.data))
        })
    }

    pub(super) fn audio_candidates(
        &self,
        plot_index: usize,
        selected: Option<&[usize]>,
    ) -> Result<Vec<(ArchivedCurveIndex, SavedSpeakerAudio)>, String> {
        let mut candidates = Vec::new();
        if let Some(selected) = selected {
            let plot = self
                .plots
                .get(plot_index)
                .ok_or("The result has no selected diagram.")?;
            if plot.digital.is_some() {
                return Ok(candidates);
            }
            if selected
                .iter()
                .any(|&column| column == 0 || column > plot.curves.len())
            {
                return Err("The result has no curve at a selected column.".into());
            }
            for (index, curve) in plot.curves.iter().enumerate() {
                if let Some(audio) = curve
                    .speaker_audio
                    .filter(|_| selected.contains(&(index + 1)))
                {
                    candidates.push(((plot_index, index), audio));
                }
            }
        } else {
            for (plot_index, plot) in self
                .plots
                .iter()
                .enumerate()
                .filter(|(_, plot)| plot.native_group == 0)
            {
                for (index, curve) in plot.curves.iter().enumerate() {
                    if let Some(audio) = curve.speaker_audio {
                        candidates.push(((plot_index, index), audio));
                    }
                }
            }
            candidates
                .sort_by_key(|&((plot, curve), _)| self.plots[plot].curves[curve].native_order);
        }
        Ok(candidates)
    }

    pub(super) fn audio_points(&self, (plot, curve): ArchivedCurveIndex) -> &[Option<[f64; 2]>] {
        &self.plots[plot].curves[curve].data.points
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ArchivedPlot {
    title: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    harmonic_stems: bool,
    #[serde(flatten)]
    axes: ArchivedAxes,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    saved_rows: Vec<ArchivedRow>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    saved_text: Vec<text::SavedText>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    saved_figures: Vec<figures::SavedFigure>,
    saved_view: ArchiveView,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    saved_hidden: Vec<usize>,
    curves: Vec<ArchivedCurve>,
    #[serde(skip_serializing_if = "Option::is_none")]
    digital: Option<Vec<DigitalLane>>,
    #[serde(skip)]
    native_group: usize,
    #[serde(rename = "nativeGroup")]
    coordinate_id: u32,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    grid_axes: Vec<[u32; 2]>,
}

#[derive(Debug, Clone, Serialize)]
struct ArchivedRow {
    indexes: Vec<usize>,
    #[serde(flatten)]
    axes: ArchivedAxes,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ArchivedAxes {
    x_label: String,
    y_label: String,
    x_suffix: String,
    y_suffix: String,
    logarithmic: bool,
    logarithmic_y: bool,
    decibels_y: bool,
    x_range: Option<[f64; 2]>,
    y_range: Option<[f64; 2]>,
    x_formatting: SavedAxisFormatting,
    #[serde(skip_serializing_if = "Option::is_none")]
    y_formatting: Option<SavedAxisFormatting>,
    x_axis: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    y_axis: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct DigitalLane {
    name: String,
    source_name: String,
    caption: String,
    unit_suffix: String,
    y_axis: u32,
    y_formatting: SavedAxisFormatting,
    shared_axis: bool,
    members: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    bus: Option<BusDisplay>,
    events: Vec<DigitalEvent>,
    pen: DisplayPen,
    caption_font: AxisFont,
    #[serde(skip)]
    native_curve: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SavedAxisFormatting {
    divisions: u32,
    precision: u8,
    number_format: AxisNumberFormat,
    divide_by_factor: f64,
    axis_font: AxisFont,
    number_font: AxisFont,
}

impl From<&ChartAxis<'_>> for SavedAxisFormatting {
    fn from(axis: &ChartAxis<'_>) -> Self {
        let value = axis.formatting;
        Self {
            divisions: u32::try_from(value.divisions.clamp(1, 20)).unwrap_or(1),
            precision: u8::try_from(value.precision.clamp(0, 15)).unwrap_or_default(),
            number_format: match value.number_format {
                0 => AxisNumberFormat::Decimal,
                2 => AxisNumberFormat::ArchiveScientific,
                _ => AxisNumberFormat::Engineering,
            },
            divide_by_factor: if value.divide_by_factor.is_finite() && value.divide_by_factor >= 0.0
            {
                value.divide_by_factor
            } else {
                1.0
            },
            axis_font: project_font(value.caption_font),
            number_font: project_font(value.number_font),
        }
    }
}

fn project_font(font: ChartFont<'_>) -> AxisFont {
    let family = legacy_text(font.family);
    AxisFont {
        family: if family.trim().is_empty() || family.len() > 256 {
            "Arial".into()
        } else {
            family
        },
        size_points: u16::try_from(font.size_points.clamp(1, 144)).unwrap_or(10),
        bold: font.style_flags & 1 != 0,
        italic: font.style_flags & 2 != 0,
        underline: font.style_flags & 4 != 0,
        strikeout: font.style_flags & 8 != 0,
        color: display_color(font.color),
    }
}

#[derive(Debug, Clone, Serialize)]
struct ArchivedCurve {
    #[serde(skip_serializing_if = "Option::is_none")]
    markers: Option<Markers>,
    #[serde(rename = "shiftEnabled")]
    shift_enabled: bool,
    #[serde(flatten)]
    data: ac_response::Curve,
    // Keep the provider values even when the displayed dB trace has gaps at zero.
    #[serde(rename = "amplitudePoints", skip_serializing_if = "Option::is_none")]
    amplitude_points: Option<Vec<Option<[f64; 2]>>>,
    #[cfg(feature = "desktop")]
    #[serde(skip)]
    view: CurveView,
    pen: DisplayPen,
    #[serde(skip)]
    native_curve: u32,
    #[serde(skip)]
    native_order: usize,
    #[serde(rename = "speakerAudio", skip_serializing_if = "Option::is_none")]
    speaker_audio: Option<SavedSpeakerAudio>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct DisplayPen {
    color: Option<String>,
    line_style: PenStyle,
    line_width: u32,
}

impl From<ChartPen> for DisplayPen {
    fn from(pen: ChartPen) -> Self {
        let line_style = match pen.style {
            1 => PenStyle::Dash,
            2 => PenStyle::Dot,
            3 => PenStyle::DashDot,
            4 => PenStyle::DashDotDot,
            5 => PenStyle::Clear,
            6 => PenStyle::InsideFrame,
            _ => PenStyle::Solid,
        };
        Self {
            color: display_color(pen.color),
            line_style,
            line_width: if i32::try_from(pen.width).is_ok() {
                pen.width
            } else {
                1
            },
        }
    }
}

pub(super) fn display_color(value: u32) -> Option<String> {
    let [r, g, b, _] = colorref(value)?.to_le_bytes();
    Some(format!("#{r:02x}{g:02x}{b:02x}"))
}

#[cfg(not(windows))]
pub(super) const fn colorref(value: u32) -> Option<u32> {
    if value <= 0x00ff_ffff {
        Some(value)
    } else {
        None
    }
}

#[cfg(windows)]
pub(super) fn colorref(value: u32) -> Option<u32> {
    use windows_sys::Win32::Graphics::Gdi::GetSysColor;

    match value {
        0..=0x00ff_ffff => Some(value),
        0x8000_0000..=0x8000_001e => {
            let index = i32::try_from(value - 0x8000_0000).ok()?;
            // SAFETY: The range above restricts the index to the Windows system palette.
            Some(unsafe { GetSysColor(index) })
        }
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
struct DigitalEvent {
    time: f64,
    value: String,
}

/// Captures the result-page owner before the picker and parses outside the UI lock.
#[derive(Debug)]
pub struct PreparedResultArchive {
    owner: DocumentContext,
}

impl PreparedResultArchive {
    /// Reads and prepares every page before the editor can accept any of them.
    ///
    /// # Errors
    /// Reports file errors, malformed archives and unsupported curve presentations.
    pub fn read(self, path: PathBuf) -> Result<(Self, Vec<AnalysisRun>), String> {
        if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("s2p"))
        {
            return Ok((self, vec![super::smith::read(&path)?]));
        }
        if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("csd"))
        {
            use std::io::Read;
            use tiara_formats::csd::MAX_BYTES;

            let file = std::fs::File::open(&path).map_err(|error| error.to_string())?;
            let mut bytes = Vec::new();
            file.take(MAX_BYTES as u64 + 1)
                .read_to_end(&mut bytes)
                .map_err(|error| error.to_string())?;
            return Ok((self, vec![csd::import(&bytes)?]));
        }
        let bytes = std::fs::read(&path).map_err(|error| error.to_string())?;
        let runs = prepare_pages(path, bytes)?;
        Ok((self, runs))
    }
}

impl Editor {
    #[cfg(feature = "desktop")]
    pub(crate) fn capture_csd(&self, id: &str) -> Result<Arc<AnalysisRun>, String> {
        self.result_pages
            .snapshot(id)
            .cloned()
            .ok_or_else(|| "Select a current result page.".into())
    }

    #[must_use]
    pub fn prepare_result_archive(&self) -> PreparedResultArchive {
        PreparedResultArchive {
            owner: DocumentContext::capture(self),
        }
    }

    /// Appends the prepared pages and activates the last one.
    ///
    /// # Errors
    /// Refuses a stale owner or a duplicate result page ID.
    pub fn finish_result_archive(
        &mut self,
        prepared: &PreparedResultArchive,
        pages: Vec<AnalysisRun>,
    ) -> Result<AnalysisStatus, String> {
        if !prepared.owner.is_current(self) {
            return Err("The circuit changed while the archive was opening.".into());
        }
        self.result_pages.publish_batch(pages)?;
        Ok(self.analysis_status())
    }
}

/// Converts a TDR file to all of its result pages. Each page retains the
/// complete archive, so exporting one also preserves its siblings and opaque records.
#[derive(Debug, Clone, Copy)]
pub struct Tdr;

impl ImportMapper<tdr::Archive<'_>, Vec<AnalysisRun>> for Tdr {
    type Error = std::io::Error;

    fn to_model(&self, archive: &tdr::Archive<'_>) -> std::io::Result<Vec<AnalysisRun>> {
        let bytes = Arc::from(tdr::encode(archive)?);
        project_archive(None, &bytes, archive).map_err(std::io::Error::other)
    }
}

impl Import<Vec<AnalysisRun>> for Tdr {
    type Error = std::io::Error;
    fn import(&self, bytes: &[u8]) -> std::io::Result<Vec<AnalysisRun>> {
        project_source(None, &Arc::from(bytes)).map_err(std::io::Error::other)
    }
}

// The returned records borrow the draft, including edits made since opening.
impl<'a> ExportMapper<&'a ArchivedResult, tdr::Archive<'a>> for Tdr {
    type Error = std::io::Error;
    fn to_record(&self, model: &&'a ArchivedResult) -> std::io::Result<tdr::Archive<'a>> {
        let archive = tdr::decode(&model.draft)?;
        if !archive
            .objects
            .iter()
            .any(|object| matches!(object.kind,ObjectKind::Page{id} if id==model.native_page))
        {
            return Err(std::io::Error::other(
                "The diagram page no longer belongs to the archive.",
            ));
        }
        Ok(archive)
    }
}

impl Export<ArchivedResult> for Tdr {
    type Error = std::io::Error;
    fn export(
        &self,
        model: &ArchivedResult,
        output: &mut dyn std::io::Write,
    ) -> std::io::Result<()> {
        output.write_all(&tdr::encode(&self.to_record(&model)?)?)
    }
}

fn prepare_pages(path: PathBuf, bytes: Vec<u8>) -> Result<Vec<AnalysisRun>, String> {
    project_pages(Some(path), bytes)
}

fn project_pages(path: Option<PathBuf>, bytes: Vec<u8>) -> Result<Vec<AnalysisRun>, String> {
    project_source(path.map(Arc::from).as_ref(), &bytes.into())
}

fn project_source(path: Option<&Arc<Path>>, bytes: &Arc<[u8]>) -> Result<Vec<AnalysisRun>, String> {
    let archive = tdr::decode(bytes).map_err(|why| why.to_string())?;
    project_archive(path, bytes, &archive)
}

fn project_archive(
    path: Option<&Arc<Path>>,
    bytes: &Arc<[u8]>,
    archive: &tdr::Archive<'_>,
) -> Result<Vec<AnalysisRun>, String> {
    let invalid = |error: std::io::Error| error.to_string();
    let providers: BTreeMap<_, _> = archive
        .objects
        .iter()
        .filter_map(|object| match object.kind {
            ObjectKind::Provider { id, .. } => Some((id, object)),
            _ => None,
        })
        .collect();
    let pages = archive.chart_pages().map_err(invalid)?;
    let mut drawings = BTreeMap::<_, Vec<_>>::new();
    for figure in archive.chart_figures().map_err(invalid)? {
        if let Some(page) = figure.page {
            drawings.entry(page).or_default().push(figure);
        }
    }
    let mut labels = BTreeMap::<_, Vec<_>>::new();
    for label in archive.chart_text().map_err(invalid)? {
        if let Some(page) = label.page {
            labels.entry(page).or_default().push(label);
        }
    }
    let mut grids = BTreeMap::<_, Vec<_>>::new();
    for object in &archive.objects {
        if let ObjectKind::Grid {
            coordinates, axes, ..
        } = object.kind
        {
            grids.entry(coordinates).or_default().push(axes);
        }
    }
    if pages.is_empty() {
        return Err("The diagram archive contains no result pages.".into());
    }
    pages
        .into_iter()
        .enumerate()
        .map(|(index, page)| {
            let mut title = legacy_text(page.title);
            if title.trim().is_empty() {
                title = format!("Result {}", index + 1);
            }
            let mut plots = Vec::new();
            for (index, group) in page.coordinates.into_iter().enumerate() {
                let diagrams = project_group(index, &group, &providers, &title)?;
                plots.extend(stack_rows(
                    diagrams,
                    grids.get(&group.id).map_or(&[], Vec::as_slice),
                ));
            }
            for plot in &mut plots {
                plot.restore_view(&page.view);
            }
            if let Some(items) = drawings.remove(&page.id) {
                figures::restore(&mut plots, items);
            }
            if let Some(items) = labels.remove(&page.id) {
                text::restore(&mut plots, items)?;
            }
            Ok(AnalysisRun {
                id: next_result_id(),
                curve_groups: Vec::new(),
                output_groups: Vec::new(),
                processing: crate::editor::post_processor::Page::default(),
                sample_revision: None,
                speaker_audio: None,
                fourier_series: None,
                phasor_diagram: None,
                noise: None,
                nodal: crate::editor::analysis::NodalSamples::default(),
                curve_width: 0,
                title,
                engine: "TINA diagram archive",
                summary: path
                    .and_then(|path| path.file_name())
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into(),
                domain: "archive",
                table: RunTable {
                    columns: Vec::new(),
                    rows: Vec::new(),
                },
                plots: None,
                archive: Some(ArchivedResult {
                    figure_revision: 0,
                    plots,
                    path: path.cloned(),
                    bytes: Arc::clone(bytes),
                    draft: Arc::clone(bytes),
                    native_page: page.id,
                }),
            })
        })
        .collect()
}

/// Independent grid pairs describe rows in display order. For overlays,
/// keep the native grid pairs once, on the first binding in the group.
fn stack_rows(mut plots: Vec<ArchivedPlot>, grids: &[[u32; 2]]) -> Vec<ArchivedPlot> {
    if plots.len() < 2 || plots.iter().any(|plot| plot.digital.is_some()) {
        return plots;
    }
    let positions: BTreeMap<_, _> = grids
        .iter()
        .enumerate()
        .map(|(i, &pair)| (pair, i))
        .collect();
    let axes: std::collections::BTreeSet<_> = grids.iter().flatten().collect();
    let key = |plot: &ArchivedPlot| [plot.axes.x_axis, plot.axes.y_axis.unwrap_or_default()];
    if grids.len() != plots.len()
        || axes.len() != 2 * grids.len()
        || plots.iter().any(|plot| !positions.contains_key(&key(plot)))
    {
        plots[0].grid_axes = grids.to_vec();
        return plots;
    }
    plots.sort_by_key(|plot| positions[&key(plot)]);
    let rows = plots
        .iter()
        .map(|plot| ArchivedRow {
            indexes: plot.curves.iter().map(|curve| curve.native_order).collect(),
            axes: plot.axes.clone(),
        })
        .collect();
    let mut diagram = plots.remove(0);
    diagram
        .curves
        .extend(plots.into_iter().flat_map(|plot| plot.curves));
    diagram.curves.sort_by_key(|curve| curve.native_order);
    diagram.saved_rows = rows;
    vec![diagram]
}

fn project_group(
    group_index: usize,
    group: &ChartCoordinates<'_>,
    providers: &BTreeMap<u32, &Object<'_>>,
    title: &str,
) -> Result<Vec<ArchivedPlot>, String> {
    let axes: BTreeMap<_, _> = group.axes.iter().map(|axis| (axis.id, axis)).collect();
    // A native axis edit affects every curve referencing that record.
    let mut uses = BTreeMap::new();
    for curve in &group.curves {
        for id in [curve.x_axis, curve.y_axis] {
            *uses.entry(id).or_insert(0_usize) += 1;
        }
    }
    let mut keys = Vec::new();
    let mut plots = Vec::new();
    for (order, curve) in group.curves.iter().enumerate() {
        let provider = providers
            .get(&curve.source.provider_id)
            .ok_or("The diagram curve refers to a missing provider.")?;
        let x = axes.get(&curve.x_axis).ok_or("Missing diagram X axis.")?;
        let y = axes.get(&curve.y_axis).ok_or("Missing diagram Y axis.")?;
        let digital = curve.source.kind != CurveSourceKind::Analog;
        // Digital lanes use separate Y axes for their captions but share a time axis.
        let key = (curve.x_axis, (!digital).then_some(curve.y_axis));
        let index = keys
            .iter()
            .position(|value| *value == key)
            .unwrap_or(keys.len());
        if index == keys.len() {
            keys.push(key);
            let x_label = axis_label(x);
            let y_label = if digital {
                "Logic state".into()
            } else {
                axis_label(y)
            };
            plots.push(ArchivedPlot {
                harmonic_stems: !digital && group.mode == tdr::CoordinateMode::HarmonicStems,
                title: if let CurveView::Fourier(view) = curve.view {
                    series_title(view).unwrap_or(&y_label).into()
                } else if digital || y_label.is_empty() {
                    title.into()
                } else {
                    y_label.clone()
                },
                saved_rows: Vec::new(),
                saved_text: Vec::new(),
                saved_figures: Vec::new(),
                saved_view: ArchiveView::default(),
                saved_hidden: Vec::new(),
                axes: ArchivedAxes {
                    x_label,
                    y_label,
                    x_suffix: legacy_text(x.unit_suffix),
                    y_suffix: if digital {
                        String::new()
                    } else {
                        legacy_text(y.unit_suffix)
                    },
                    logarithmic: x.scale == AxisScale::Logarithmic,
                    logarithmic_y: !digital && y.scale == AxisScale::Logarithmic,
                    decibels_y: !digital && y.decibels,
                    x_range: axis_range(x),
                    y_range: (!digital).then(|| axis_range(y)).flatten(),
                    x_formatting: SavedAxisFormatting::from(*x),
                    y_formatting: (!digital).then(|| SavedAxisFormatting::from(*y)),
                    x_axis: x.id,
                    y_axis: (!digital).then_some(y.id),
                },
                curves: Vec::new(),
                digital: digital.then(Vec::new),
                native_group: group_index,
                coordinate_id: group.id,
                grid_axes: Vec::new(),
            });
        }
        let plot = &mut plots[index];
        if let Some(lanes) = &mut plot.digital {
            lanes.push(digital_lane(curve, provider, y, uses[&y.id] > 1)?);
        } else {
            plot.curves
                .push(analog_curve(curve, order, provider, y.decibels)?);
        }
    }
    Ok(plots)
}

fn axis_label(axis: &ChartAxis<'_>) -> String {
    let mut label = text(&axis.caption);
    label.push_str(&legacy_text(axis.unit_suffix));
    label
}

fn axis_range(axis: &ChartAxis<'_>) -> Option<[f64; 2]> {
    [axis.current_range, axis.saved_range]
        .into_iter()
        .find_map(|range| {
            let [lo, hi] = [range.minimum, range.maximum];
            (lo.is_finite()
                && hi.is_finite()
                && (hi - lo).is_finite()
                && lo < hi
                && (axis.scale != AxisScale::Logarithmic || (lo > 0.0 && lo.log10() < hi.log10())))
            .then_some([lo, hi])
        })
}

fn digital_lane(
    curve: &ChartCurve<'_>,
    provider: &Object<'_>,
    axis: &ChartAxis<'_>,
    shared_axis: bool,
) -> Result<DigitalLane, String> {
    let source_name = text(&curve.source.name);
    let caption = text(&axis.caption);
    let unit_suffix = legacy_text(axis.unit_suffix);
    let name = if caption.is_empty() && unit_suffix.is_empty() {
        source_name.clone()
    } else {
        format!("{caption}{unit_suffix}")
    };
    let channel = curve.source.channel;
    let mut display = None;
    let (members, events) = if curve.source.kind == CurveSourceKind::DigitalBus {
        let bus = provider
            .digital_bus(channel)
            .map_err(|error| error.to_string())?;
        // Keep all transition bits in the snapshot so a hidden member can
        // be restored without reloading or resampling the provider.
        display = bus_display(curve, &bus).ok();
        let selector = if display.is_some() {
            Some(&[][..])
        } else {
            curve.member_selector
        };
        bus_events(selector, bus)
    } else {
        let events = provider
            .digital_transitions(channel)
            .map_err(|error| error.to_string())?
            .into_iter()
            .map(|event| DigitalEvent {
                time: event.time,
                value: event.state.symbol().to_string(),
            })
            .collect();
        (Vec::new(), events)
    };
    let y_formatting = SavedAxisFormatting::from(axis);
    Ok(DigitalLane {
        name,
        source_name,
        caption,
        unit_suffix,
        y_axis: axis.id,
        caption_font: y_formatting.axis_font.clone(),
        y_formatting,
        shared_axis,
        bus: display,
        members,
        events,
        pen: curve.pen.into(),
        native_curve: curve.id,
    })
}

fn bus_display(curve: &ChartCurve<'_>, bus: &DigitalBus) -> Result<BusDisplay, String> {
    let numbers = curve.bus_numbers.unwrap_or_default();
    if numbers > 3 {
        return Err("Unknown TDR bus number representation.".into());
    }
    let mut checked = curve
        .checked_members_with(bus, legacy_text)
        .map_err(|why| why.to_string())?;
    checked.reverse();
    Ok(BusDisplay { numbers, checked })
}

fn bus_events(selector: Option<&[u8]>, bus: DigitalBus) -> (Vec<String>, Vec<DigitalEvent>) {
    let selector = legacy_text(selector.unwrap_or(&bus.selector));
    let selector = selector.strip_suffix(',').unwrap_or(&selector);
    let selected: Vec<_> = bus
        .members
        .iter()
        .enumerate()
        .rev()
        .filter(|(_, member)| {
            selector.is_empty() || selector.split(',').any(|name| name == *member)
        })
        .collect();
    (
        selected
            .iter()
            .map(|(_, member)| (*member).clone())
            .collect(),
        bus.transitions
            .into_iter()
            .map(|event| DigitalEvent {
                time: event.time,
                value: selected
                    .iter()
                    .map(|(index, _)| event.states[*index].symbol())
                    .collect(),
            })
            .collect(),
    )
}

fn analog_curve(
    curve: &ChartCurve<'_>,
    order: usize,
    provider: &Object<'_>,
    decibels: bool,
) -> Result<ArchivedCurve, String> {
    let trace = provider
        .analog_trace(curve.source.channel)
        .map_err(|error| error.to_string())?;
    let mut amplitude_points = None;
    let points = match trace.samples {
        AnalogSamples::Transient(points) | AnalogSamples::DcSweep(points) => {
            points.into_iter().map(finite_point).collect()
        }
        AnalogSamples::Characteristic(points) => points
            .into_iter()
            .map(|[_, x, y]| finite_point([x, y]))
            .collect(),
        AnalogSamples::FrequencySweep(samples) => {
            if matches!(curve.view, CurveView::Amplitude | CurveView::Values) {
                amplitude_points = Some(
                    samples
                        .iter()
                        .map(|sample| finite_point([sample.frequency_hz, sample.magnitude]))
                        .collect(),
                );
            }
            frequency_points(samples, curve.view, decibels)?
        }
        AnalogSamples::Noise(samples) => {
            let CurveView::Noise(diagram) = curve.view else {
                return Err("The archived noise curve has an incompatible view.".into());
            };
            samples
                .samples
                .into_iter()
                .map(|sample| {
                    finite_point([
                        sample.frequency_hz,
                        tdr::noise_display_value(diagram, sample, samples.signal_amplitude)?,
                    ])
                })
                .collect()
        }
        AnalogSamples::Fourier(samples) => match curve.view {
            CurveView::Fourier(view) => {
                series_points(view, samples.metadata.doubling_threshold, &samples.bins)?
            }
            other => {
                return Err(format!(
                    "Fourier archive display {other:?} is not available yet."
                ));
            }
        },
    };
    Ok(ArchivedCurve {
        markers: curve
            .analog
            .filter(|v| v.validate().is_ok())
            .map(Into::into),
        shift_enabled: curve.shift_enabled,
        amplitude_points,
        #[cfg(feature = "desktop")]
        view: curve.view,
        data: ac_response::Curve {
            name: text(&trace.name),
            points,
        },
        pen: curve.pen.into(),
        native_curve: curve.id,
        native_order: order,
        speaker_audio: trace.speaker_audio,
    })
}

fn finite_point(point: [f64; 2]) -> Option<[f64; 2]> {
    point.iter().all(|value| value.is_finite()).then_some(point)
}

fn frequency_points(
    samples: Vec<FrequencySample>,
    view: CurveView,
    decibels: bool,
) -> Result<Vec<Option<[f64; 2]>>, String> {
    if samples.is_empty() {
        return Ok(Vec::new());
    }
    match view {
        CurveView::Amplitude | CurveView::Values => Ok(samples
            .into_iter()
            .map(|sample| {
                let y = if decibels {
                    20.0 * sample.magnitude.log10()
                } else {
                    sample.magnitude
                };
                finite_point([sample.frequency_hz, y])
            })
            .collect()),
        CurveView::Phase | CurveView::Nyquist | CurveView::GroupDelay => {
            let diagram = match view {
                CurveView::Phase => AcDiagram::Phase,
                CurveView::Nyquist => AcDiagram::Nyquist,
                _ => AcDiagram::GroupDelay,
            };
            let table = Table {
                columns: vec!["frequency".into(), "V(trace)".into(), "P(trace)".into()],
                rows: samples
                    .into_iter()
                    .map(|sample| {
                        vec![
                            sample.frequency_hz,
                            sample.magnitude,
                            sample.phase_radians.to_degrees(),
                        ]
                    })
                    .collect(),
            };
            let settings = AcTransferSettings {
                diagrams: vec![diagram],
                ..AcTransferSettings::default()
            };
            ac_response::plots(&table, &settings)?
                .pop()
                .and_then(|mut plot| plot.curves.pop())
                .map(|curve| curve.points)
                .ok_or_else(|| "The frequency response has no curve.".into())
        }
        _ => Err(format!("Unsupported archived frequency display {view:?}.")),
    }
}

fn text(value: &ArchiveText<'_>) -> String {
    match value {
        ArchiveText::Legacy(bytes) => legacy_text(bytes),
        ArchiveText::Unicode(value) => value.clone(),
    }
}

#[cfg(windows)]
fn legacy_text(bytes: &[u8]) -> String {
    use windows_sys::Win32::Globalization::{CP_ACP, MultiByteToWideChar};

    if bytes.is_empty() {
        return String::new();
    }
    let mut units = vec![0_u16; bytes.len()];
    let Ok(capacity) = i32::try_from(bytes.len()) else {
        return String::from_utf8_lossy(bytes).into_owned();
    };
    // Both slices contain capacity elements. The input is length-delimited.
    let count = unsafe {
        MultiByteToWideChar(
            CP_ACP,
            0,
            bytes.as_ptr(),
            capacity,
            units.as_mut_ptr(),
            capacity,
        )
    };
    if count > 0 {
        units.truncate(usize::try_from(count).unwrap_or_default());
        String::from_utf16_lossy(&units)
    } else {
        String::from_utf8_lossy(bytes).into_owned()
    }
}

#[cfg(not(windows))]
fn legacy_text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[cfg(test)]
#[path = "result_archive_save_tests.rs"]
mod result_archive_save_tests;
#[cfg(test)]
#[path = "result_archive_tests.rs"]
mod result_archive_tests;
#[cfg(all(test, feature = "desktop"))]
pub(super) use result_archive_tests::diagrams;
