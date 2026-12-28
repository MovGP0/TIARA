//! Edits to the native presentation fields of an existing archive.

use std::collections::{BTreeMap, BTreeSet};
use std::io;

use tiara_signals::axis::{AxisRange, AxisScale};

use super::analog::SampleMode;
use super::encoding::{short_text, write_utf16};
use super::presentation::{AXIS_FONTS_AT, curve_pen_at, read_axis, read_axis_caption, read_font};
use super::{
    ANALOG_CURVE, AXIS, Archive, ChartFont, DIGITAL_CURVE, Object, PAGE, Record, STEM_CURVE,
};
use super::{
    ChartAxis, ChartCurve, ChartPage, CurveView, ObjectKind, Signals, encode, invalid, obss,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AxisMode {
    Linear,
    Logarithmic,
    Decibels,
}

impl AxisMode {
    pub(super) const fn code(self) -> u8 {
        match self {
            Self::Linear => 0,
            Self::Logarithmic => 2,
            Self::Decibels => 1,
        }
    }
}

impl ChartAxis<'_> {
    /// Native value conversion and spacing. Decibel ticks are evenly spaced
    /// in dB, so spacing alone cannot distinguish this mode from linear.
    #[must_use]
    pub const fn mode(&self) -> AxisMode {
        if self.decibels {
            AxisMode::Decibels
        } else {
            match self.scale {
                AxisScale::Linear => AxisMode::Linear,
                AxisScale::Logarithmic => AxisMode::Logarithmic,
            }
        }
    }
}

/// Curve view 2 is shared with Fourier readers. Inspect the provider's
/// signal-list mode without decoding or copying any sample blocks.
pub struct FrequencySweeps(BTreeSet<u32>);

impl FrequencySweeps {
    pub fn new(archive: &Archive<'_>) -> Self {
        Self(
            archive
                .objects
                .iter()
                .filter_map(|object| {
                    let ObjectKind::Provider {
                        id,
                        signals: Signals::Analog,
                        ..
                    } = object.kind
                    else {
                        return None;
                    };
                    (SampleMode::read(*object.records.get(1)?).ok()? == SampleMode::FrequencySweep)
                        .then_some(id)
                })
                .collect(),
        )
    }

    pub fn amplitude(&self, curve: &ChartCurve<'_>) -> bool {
        matches!(curve.view, CurveView::Amplitude | CurveView::Values)
            && self.0.contains(&curve.source.provider_id)
    }
}

fn validate_mode_changes(
    archive: &Archive<'_>,
    pages: &[ChartPage<'_>],
    edits: &BTreeMap<u32, PresentationEdit<'_>>,
) -> io::Result<()> {
    let groups = pages.iter().flat_map(|page| &page.coordinates);
    let changed = groups
        .clone()
        .flat_map(|group| &group.axes)
        .filter_map(|axis| {
            let PresentationEdit::Axis { edit, .. } = edits.get(&axis.id)? else {
                return None;
            };
            (axis.decibels != (edit.mode? == AxisMode::Decibels)).then_some(axis.id)
        })
        .collect::<BTreeSet<_>>();
    if changed.is_empty() {
        return Ok(());
    }
    let sweeps = FrequencySweeps::new(archive);
    let mut verified = BTreeSet::new();
    for curve in groups.flat_map(|group| &group.curves) {
        if changed.contains(&curve.x_axis) {
            return Err(invalid("Cannot change decibel mode on a TDR X axis."));
        }
        if changed.contains(&curve.y_axis) {
            if !sweeps.amplitude(curve) {
                return Err(invalid(
                    "Changing decibel mode requires AC amplitude curves.",
                ));
            }
            verified.insert(curve.y_axis);
        }
    }
    if changed != verified {
        return Err(invalid(
            "Cannot change decibel mode on an unbound TDR axis.",
        ));
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, Default)]
pub struct AxisEdit<'a> {
    pub caption: Option<&'a str>,
    /// Replacement legacy bytes, including any unit punctuation.
    pub unit_suffix: Option<&'a [u8]>,
    /// Switching decibel mode requires an AC amplitude Y axis. Specify
    /// replacement ranges in the target display units when needed.
    pub mode: Option<AxisMode>,
    pub current_range: Option<AxisRange>,
    pub saved_range: Option<AxisRange>,
    pub divisions: Option<i32>,
    pub number_format: Option<u8>,
    pub divide_by_factor: Option<f64>,
    pub precision: Option<i32>,
    pub caption_font: Option<ChartFont<'a>>,
    pub number_font: Option<ChartFont<'a>>,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct PenEdit {
    pub color: Option<u32>,
    pub style: Option<u32>,
    pub width: Option<u32>,
}

#[derive(Debug, Clone, Copy)]
pub enum PresentationEdit<'a> {
    PageView { id: u32, view: &'a super::PageView },
    PageTitle { id: u32, title: &'a [u8] },
    Axis { id: u32, edit: AxisEdit<'a> },
    CurvePen { id: u32, edit: PenEdit },
    Analog { id: u32, edit: super::AnalogOptions },
}

impl PresentationEdit<'_> {
    const fn id(self) -> u32 {
        match self {
            Self::PageView { id, .. }
            | Self::PageTitle { id, .. }
            | Self::Axis { id, .. }
            | Self::Analog { id, .. }
            | Self::CurvePen { id, .. } => id,
        }
    }

    fn rewrite(self, record: Record<'_>) -> io::Result<(u16, Vec<u8>)> {
        match self {
            Self::PageView { view, .. } if record.tag == PAGE => view.rewrite(record),
            Self::PageTitle { title, .. } if record.tag == PAGE => {
                let mut end = 4;
                let original =
                    obss::read_string_bytes(record.payload, &mut end).map_err(invalid)?;
                let mut payload = record.payload.to_vec();
                if original != title {
                    payload.splice(4..end, short_text(title)?);
                }
                Ok((record.revision, payload))
            }
            Self::Axis { id, edit } if record.tag == AXIS => rewrite_axis(record, id, edit),
            Self::Analog { edit, .. } if record.tag == ANALOG_CURVE => edit.rewrite(record),
            Self::CurvePen { edit, .. }
                if matches!(record.tag, ANALOG_CURVE | DIGITAL_CURVE | STEM_CURVE) =>
            {
                let mut payload = record.payload.to_vec();
                let at = curve_pen_at(record.tag);
                for (offset, value) in [(0, edit.color), (4, edit.style), (8, edit.width)] {
                    if let Some(value) = value {
                        payload[at + offset..at + offset + 4].copy_from_slice(&value.to_le_bytes());
                    }
                }
                Ok((record.revision, payload))
            }
            _ => Err(invalid(format!(
                "TDR edit has an incompatible target object {}.",
                self.id()
            ))),
        }
    }
}

/// Encode a validated archive with edits to registered page, axis or curve objects.
/// The object IDs, source data, and untouched record payloads survive unchanged.
///
/// # Errors
/// Rejects missing or duplicate edit targets, incompatible record kinds,
/// malformed input archives and values outside the native representation.
pub fn encode_edited(archive: &Archive<'_>, edits: &[PresentationEdit<'_>]) -> io::Result<Vec<u8>> {
    let pages = archive.chart_pages()?;
    let mut pending = BTreeMap::new();
    for &edit in edits {
        if let PresentationEdit::PageView { id, view } = edit
            && let Some(page) = pages.iter().find(|p| p.id == id)
        {
            view.validate(page)?;
        }
        if pending.insert(edit.id(), edit).is_some() {
            return Err(invalid(format!(
                "Duplicate TDR edit for object {}.",
                edit.id()
            )));
        }
    }
    validate_mode_changes(archive, &pages, &pending)?;
    let rewritten = archive
        .objects
        .iter()
        .map(|object| {
            object
                .kind
                .id()
                .and_then(|id| pending.remove(&id))
                .map(|edit| {
                    let record = object.records.first().ok_or_else(|| {
                        invalid(format!("TDR edit target {} has no record.", edit.id()))
                    })?;
                    edit.rewrite(*record)
                })
                .transpose()
        })
        .collect::<io::Result<Vec<_>>>()?;
    if let Some((&id, _)) = pending.first_key_value() {
        return Err(invalid(format!("Missing TDR edit target {id}.")));
    }
    let objects = archive
        .objects
        .iter()
        .zip(&rewritten)
        .map(|(object, rewrite)| {
            let mut records = object.records.clone();
            if let Some((revision, payload)) = rewrite {
                records[0].revision = *revision;
                records[0].payload = payload;
            }
            Object {
                kind: object.kind,
                records,
            }
        })
        .collect();
    encode(&Archive {
        container_revision: archive.container_revision,
        header: archive.header,
        objects,
    })
}

pub fn rewrite_axis(record: Record<'_>, id: u32, edit: AxisEdit<'_>) -> io::Result<(u16, Vec<u8>)> {
    let original = read_axis(id, record)?;
    let mut payload = record.payload[..AXIS_FONTS_AT].to_vec();
    let mut revision = record.revision;
    write_axis_fields(&mut payload, edit)?;

    let mut at = AXIS_FONTS_AT;
    for font in [edit.caption_font, edit.number_font] {
        let start = at;
        read_font(record, &mut at)?;
        if let Some(font) = font {
            write_font(&mut payload, font)?;
        } else {
            payload.extend_from_slice(&record.payload[start..at]);
        }
    }
    let logarithmic = AxisScale::from_code(payload[12]) == AxisScale::Logarithmic;
    for (new, old) in [
        (edit.current_range, original.current_range),
        (edit.saved_range, original.saved_range),
    ] {
        if let Some(range) = new.or_else(|| edit.mode.map(|_| old)) {
            validate_range(range, logarithmic)?;
        }
        if let Some(range) = new {
            payload.extend(range.minimum.to_le_bytes());
            payload.extend(range.maximum.to_le_bytes());
        } else {
            payload.extend_from_slice(&record.payload[at..at + 16]);
        }
        at += 16;
    }
    let caption_at = at;
    read_axis_caption(record, &mut at)?;
    if let Some(caption) = edit.caption {
        // Revision 0x11 replaces the legacy caption with UTF-16 and keeps the
        // rest of 0x10's layout. Later revisions retain their trailing fields.
        revision = revision.max(0x11);
        write_utf16(&mut payload, caption)?;
    } else {
        payload.extend_from_slice(&record.payload[caption_at..at]);
    }
    let suffix_at = at;
    obss::read_string_bytes(record.payload, &mut at).map_err(invalid)?;
    if let Some(suffix) = edit.unit_suffix {
        payload.extend(short_text(suffix)?);
    } else {
        payload.extend_from_slice(&record.payload[suffix_at..at]);
    }
    payload.extend_from_slice(&record.payload[at..]);
    Ok((revision, payload))
}

pub fn write_axis_fields(payload: &mut [u8], edit: AxisEdit<'_>) -> io::Result<()> {
    if let Some(mode) = edit.mode {
        payload[12] = mode.code();
    }
    if let Some(divisions) = edit.divisions {
        if divisions <= 0 {
            return Err(invalid("TDR axis division count must be positive."));
        }
        payload[13..17].copy_from_slice(&divisions.to_le_bytes());
    }
    if let Some(format) = edit.number_format {
        // FUN_00F05E70 dispatches decimal, engineering and scientific as 0–2.
        if format > 2 {
            return Err(invalid("Unsupported TDR axis number format."));
        }
        payload[17] = format;
    }
    if let Some(factor) = edit.divide_by_factor {
        // FUN_01CD0720 chooses a divisor from the visible range when this is zero.
        if !factor.is_finite() || factor < 0.0 {
            return Err(invalid(
                "TDR axis division factor must be finite and nonnegative.",
            ));
        }
        payload[18..26].copy_from_slice(&factor.to_le_bytes());
    }
    if let Some(precision) = edit.precision {
        if precision < 0 {
            return Err(invalid("TDR axis precision cannot be negative."));
        }
        payload[26..30].copy_from_slice(&precision.to_le_bytes());
    }

    Ok(())
}

pub fn validate_range(range: AxisRange, logarithmic: bool) -> io::Result<()> {
    if !range.span().is_finite()
        || range.minimum >= range.maximum
        || (logarithmic && (range.minimum <= 0.0 || range.log_span() <= 0.0))
    {
        return Err(invalid("TDR axis range is invalid for its scale."));
    }
    Ok(())
}

pub fn write_font(payload: &mut Vec<u8>, font: ChartFont<'_>) -> io::Result<()> {
    if font.size_points <= 0 {
        return Err(invalid("TDR font size must be positive."));
    }
    payload.extend(short_text(font.family)?);
    payload.extend(font.color.to_le_bytes());
    payload.extend(font.size_points.to_le_bytes());
    payload.extend(font.style_flags.to_le_bytes());
    Ok(())
}
