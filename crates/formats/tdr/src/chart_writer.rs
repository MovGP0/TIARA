//! Construction of native chart objects for newly computed results.

use std::collections::BTreeMap;
use std::io;

use tiara_signals::axis::AxisRange;

use super::analog::SampleMode;
use super::encoding::{OwnedRecord, short_text, write_utf16};
use super::presentation::AXIS_FONTS_AT;
use super::presentation_edit::{validate_range, write_axis_fields, write_font};
use super::{
    ANALOG_CURVE, AXIS, Archive, AxisEdit, AxisMode, COORDINATES, ChartAxisFormatting, ChartPen,
    CoordinateMode, CurveView, DIGITAL_CURVE, GRID, Object, ObjectKind, PAGE, Record, STEM_CURVE,
    Signals, encode, invalid, obss, read_object_kind,
};

#[derive(Debug, Clone)]
pub struct NewChartPage<'a> {
    /// Title encoded in the application's legacy code page.
    pub title: &'a [u8],
    pub coordinates: Vec<NewChartCoordinates<'a>>,
    pub adjust_x: bool,
    pub adjust_y: bool,
}

#[derive(Debug, Clone)]
pub struct NewChartCoordinates<'a> {
    pub mode: CoordinateMode,
    pub axes: Vec<NewChartAxis<'a>>,
    pub curves: Vec<NewChartCurve<'a>>,
    /// One pair of axis indices in this group for each grid.
    pub grids: Vec<[usize; 2]>,
}

#[derive(Debug, Clone, Copy)]
pub struct NewChartAxis<'a> {
    pub caption: &'a str,
    pub unit_suffix: &'a [u8],
    pub mode: AxisMode,
    /// Native orientation code. Digital lanes use their own orientation.
    pub orientation: u8,
    pub current_range: AxisRange,
    pub saved_range: AxisRange,
    pub formatting: ChartAxisFormatting<'a>,
}

#[derive(Debug, Clone, Copy)]
pub struct NewChartCurve<'a> {
    pub provider_id: u32,
    pub signal_id: u16,
    /// X and Y axis indices in this coordinate group.
    pub axes: [usize; 2],
    pub view: CurveView,
    pub pen: ChartPen,
    pub member_selector: Option<&'a [u8]>,
}

/// Writes a new native TDR document using the supplied sample providers.
///
/// The order of pages, groups, axes and curves follows the input. Provider
/// records retain their IDs and payloads, and new chart IDs follow them.
///
/// # Errors
/// Rejects invalid providers, unresolved bindings and unrepresentable chart
/// fields. The archive is checked by the existing TDR codec before it is returned.
pub fn encode_charts(providers: &[Object<'_>], pages: &[NewChartPage<'_>]) -> io::Result<Vec<u8>> {
    let mut last_id = 0;
    let mut objects = Vec::new();
    for provider in providers {
        let ObjectKind::Provider { id, .. } = provider.kind else {
            return Err(invalid("New TDR charts require sample provider objects."));
        };
        // FUN_01CEF240 matches the curve reference against a signed short.
        i16::try_from(id).map_err(invalid)?;
        last_id = last_id.max(id);
        objects.push(Object {
            kind: provider.kind,
            records: provider.records.clone(),
        });
    }

    let mut records = Vec::new();
    for page in pages {
        let id = next_id(&mut last_id)?;
        records.push(page_record(id, page)?);
        for group in &page.coordinates {
            write_coordinates(&mut records, &mut last_id, id, group)?;
        }
    }
    for record in &records {
        let record = record.record();
        objects.push(Object {
            kind: read_object_kind(record)?,
            records: vec![record],
        });
    }
    let archive = Archive {
        container_revision: 0,
        header: Record {
            tag: obss::VERSION_TAG,
            revision: 0,
            payload: b"\x10Analysis result\0\x06V1.00\0\0\0\0\0\0\0\0\0",
        },
        objects,
    };
    // Validate signal lookups and curve bindings in addition to OBSS framing.
    validate_curves(&archive, providers)?;
    encode(&archive)
}

fn validate_curves(archive: &Archive<'_>, providers: &[Object<'_>]) -> io::Result<()> {
    let pages = archive.chart_pages()?;
    let mut modes = BTreeMap::new();
    for provider in providers {
        if let ObjectKind::Provider {
            id,
            signals: Signals::Analog,
            ..
        } = provider.kind
        {
            let list = provider
                .records
                .get(1)
                .ok_or_else(|| invalid("TDR provider is missing its signal list."))?;
            modes.insert(id, SampleMode::read(*list)?);
        }
    }
    // FUN_01ABC400 only constructs a curve implementation for the views
    // supported by that sample shape and provider mode.
    for curve in pages
        .iter()
        .flat_map(|page| &page.coordinates)
        .flat_map(|group| &group.curves)
    {
        let Some(mode) = modes.get(&curve.source.provider_id) else {
            continue;
        };
        let compatible = match mode {
            SampleMode::DcSweep | SampleMode::Transient => {
                matches!(curve.view, CurveView::Values | CurveView::Characteristic)
            }
            SampleMode::Characteristic => curve.view == CurveView::Characteristic,
            SampleMode::FrequencySweep => matches!(
                curve.view,
                CurveView::Amplitude
                    | CurveView::Phase
                    | CurveView::Nyquist
                    | CurveView::GroupDelay
            ),
            SampleMode::Noise => matches!(curve.view, CurveView::Noise(_)),
            SampleMode::Fourier => curve.view.supports_fourier(),
        };
        if !compatible {
            return Err(invalid(format!(
                "TDR curve {} has a view incompatible with its sample mode.",
                curve.id
            )));
        }
    }
    Ok(())
}

fn next_id(last: &mut u32) -> io::Result<u32> {
    *last = last
        .checked_add(1)
        .ok_or_else(|| invalid("Too many TDR objects."))?;
    Ok(*last)
}

fn page_record(id: u32, page: &NewChartPage<'_>) -> io::Result<OwnedRecord> {
    let mut payload = id.to_le_bytes().to_vec();
    payload.extend(short_text(page.title)?);
    // FUN_01AE6130 writes the four page layout values before its flags.
    // These are the standard margins and page ratio used by the fixtures.
    for value in [0.1_f64, 0.1, 0.1, 0.5] {
        payload.extend(value.to_le_bytes());
    }
    payload.extend([1, 0, u8::from(page.adjust_x), u8::from(page.adjust_y)]);
    Ok(OwnedRecord {
        tag: PAGE,
        revision: 0x30,
        payload,
    })
}

fn write_coordinates(
    records: &mut Vec<OwnedRecord>,
    last_id: &mut u32,
    page: u32,
    group: &NewChartCoordinates<'_>,
) -> io::Result<()> {
    let id = next_id(last_id)?;
    let mut payload = words([id, page]);
    // FUN_01CE6660 writes the coordinate mode and a separate lane-layout flag.
    let (mode, lane_layout) = match group.mode {
        CoordinateMode::Continuous => (0, 0),
        CoordinateMode::DigitalLanes => (1, 1),
        CoordinateMode::HarmonicStems => (2, 0),
        CoordinateMode::Other(code) => {
            return Err(invalid(format!(
                "Unsupported new TDR coordinate mode {code}."
            )));
        }
    };
    payload.extend([mode, lane_layout, 0, 0, 0, 0, 0]);
    payload.extend(11_u32.to_le_bytes());
    records.push(OwnedRecord {
        tag: COORDINATES,
        revision: 0x10,
        payload,
    });

    let mut axes = Vec::with_capacity(group.axes.len());
    for axis in &group.axes {
        let axis_id = next_id(last_id)?;
        axes.push(axis_id);
        records.push(axis_record([axis_id, page, id], axis)?);
    }
    for curve in &group.curves {
        let curve_id = next_id(last_id)?;
        records.push(curve_record(
            [curve_id, page, id],
            axis_ids(&axes, curve.axes)?,
            curve,
            group.mode,
        )?);
    }
    for &grid in &group.grids {
        let [x, y] = axis_ids(&axes, grid)?;
        let payload = words([next_id(last_id)?, id, x, y]);
        records.push(OwnedRecord {
            tag: GRID,
            revision: 0x10,
            payload,
        });
    }
    Ok(())
}

fn axis_ids(axes: &[u32], [x, y]: [usize; 2]) -> io::Result<[u32; 2]> {
    let lookup = |index| {
        axes.get(index).copied().ok_or_else(|| {
            invalid(format!(
                "Missing TDR axis at index {index} in its coordinate group."
            ))
        })
    };
    Ok([lookup(x)?, lookup(y)?])
}

fn axis_record(ids: [u32; 3], axis: &NewChartAxis<'_>) -> io::Result<OwnedRecord> {
    let mut payload = words(ids);
    payload.resize(AXIS_FONTS_AT, 0);
    let format = axis.formatting;
    write_axis_fields(
        &mut payload,
        AxisEdit {
            mode: Some(axis.mode),
            divisions: Some(format.divisions),
            number_format: Some(format.number_format),
            divide_by_factor: Some(format.divide_by_factor),
            precision: Some(format.precision),
            ..AxisEdit::default()
        },
    )?;
    for font in [format.caption_font, format.number_font] {
        write_font(&mut payload, font)?;
    }
    for range in [axis.current_range, axis.saved_range] {
        validate_range(range, axis.mode == AxisMode::Logarithmic)?;
        payload.extend(range.minimum.to_le_bytes());
        payload.extend(range.maximum.to_le_bytes());
    }
    write_utf16(&mut payload, axis.caption)?;
    payload.extend(short_text(axis.unit_suffix)?);
    payload.push(axis.orientation);
    Ok(OwnedRecord {
        tag: AXIS,
        revision: 0x11,
        payload,
    })
}

fn curve_record(
    ids: [u32; 3],
    axes: [u32; 2],
    curve: &NewChartCurve<'_>,
    mode: CoordinateMode,
) -> io::Result<OwnedRecord> {
    let mut payload = words(ids);
    let view = match curve.view {
        CurveView::Values => Some(1),
        CurveView::Amplitude => Some(2),
        CurveView::Phase => Some(7),
        CurveView::Characteristic => Some(8),
        CurveView::Nyquist => Some(9),
        CurveView::GroupDelay => Some(11),
        CurveView::Noise(view) => Some(super::noise::code(view)),
        CurveView::Fourier(view) => Some(view.code()),
        CurveView::OtherAnalog(4) => Some(4),
        CurveView::Digital => None,
        CurveView::OtherAnalog(code) => {
            return Err(invalid(format!("Unsupported new TDR curve view {code}.")));
        }
    };
    let (tag, revision) = match (view, mode) {
        (Some(_), CoordinateMode::HarmonicStems) => (STEM_CURVE, 0x10),
        (Some(_), _) => (ANALOG_CURVE, 0x10),
        (None, CoordinateMode::HarmonicStems) => {
            return Err(invalid("A TDR stem chart requires analog curves."));
        }
        (None, _) => (DIGITAL_CURVE, 0x20),
    };
    if view.is_some() && curve.member_selector.is_some() {
        return Err(invalid(
            "An analog TDR curve cannot select digital bus members.",
        ));
    }
    if tag == ANALOG_CURVE {
        payload.push(1);
    }
    for value in [curve.pen.color, curve.pen.style, curve.pen.width] {
        payload.extend(value.to_le_bytes());
    }
    if tag == ANALOG_CURVE {
        // FUN_01AB2610 initializes these four analog curve options.
        payload.push(0);
        payload.extend(words([7, 50, 7]));
    }
    payload.extend(curve.provider_id.to_le_bytes());
    let signal = i32::from(i16::from_le_bytes(curve.signal_id.to_le_bytes()));
    payload.extend(signal.to_le_bytes());
    if let Some(view) = view {
        payload.push(view);
    }
    payload.extend(words(axes));
    if tag == DIGITAL_CURVE {
        payload.push(0);
        payload.extend(short_text(curve.member_selector.unwrap_or_default())?);
    }
    Ok(OwnedRecord {
        tag,
        revision,
        payload,
    })
}

fn words<const N: usize>(values: [u32; N]) -> Vec<u8> {
    values.into_iter().flat_map(u32::to_le_bytes).collect()
}
