use std::collections::BTreeMap;
use std::io;

use tiara_signals::noise::NoiseDiagram;

use tiara_signals::axis::{AxisRange, AxisScale};

use super::analog::SampleMode;
use super::fourier::FourierView;

use super::{
    ANALOG_CURVE, ANALOG_SIGNAL, AXIS, Archive, ArchiveText, BUS_SIGNAL, DIGITAL_CURVE,
    DIGITAL_SIGNAL, Object, ObjectKind, Record, STEM_CURVE, field_at, invalid, obss,
    read_signal_header, read_utf16, u32_at,
};

#[derive(Debug, PartialEq)]
pub struct ChartPage<'a> {
    pub id: u32,
    pub title: &'a [u8],
    pub view: super::PageView,
    pub coordinates: Vec<ChartCoordinates<'a>>,
}

#[derive(Debug, PartialEq)]
pub struct ChartCoordinates<'a> {
    pub id: u32,
    pub mode: CoordinateMode,
    pub axes: Vec<ChartAxis<'a>>,
    pub curves: Vec<ChartCurve<'a>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoordinateMode {
    Continuous,
    DigitalLanes,
    HarmonicStems,
    Other(u8),
}

impl CoordinateMode {
    fn read(record: Record<'_>) -> Self {
        // FUN_01CE6500 reads the mode after the coordinate and page IDs.
        match record.payload.get(8) {
            None | Some(0) => Self::Continuous,
            Some(1) => Self::DigitalLanes,
            Some(2) => Self::HarmonicStems,
            Some(&mode) => Self::Other(mode),
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct ChartAxis<'a> {
    pub id: u32,
    pub caption: ArchiveText<'a>,
    /// Appended to the caption as stored, including any punctuation.
    pub unit_suffix: &'a [u8],
    pub scale: AxisScale,
    pub decibels: bool,
    /// Orientation code stored by the native axis.
    pub orientation: u8,
    pub current_range: AxisRange,
    pub saved_range: AxisRange,
    pub formatting: ChartAxisFormatting<'a>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChartAxisFormatting<'a> {
    pub divisions: i32,
    /// The original selector used by the diagram's number formatter.
    pub number_format: u8,
    pub divide_by_factor: f64,
    pub precision: i32,
    pub caption_font: ChartFont<'a>,
    pub number_font: ChartFont<'a>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChartFont<'a> {
    pub family: &'a [u8],
    pub color: u32,
    pub size_points: i32,
    /// Native flags, with bold, italic, underline and strikeout in bits 0–3.
    pub style_flags: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CurveView {
    Values,
    Amplitude,
    Phase,
    Characteristic,
    Nyquist,
    GroupDelay,
    Noise(NoiseDiagram),
    Fourier(FourierView),
    OtherAnalog(u8),
    Digital,
}

impl CurveView {
    pub(super) const fn supports_fourier(self) -> bool {
        // FUN_01ABC400 also accepts the shared reader codes 2, 4 and 7.
        matches!(
            self,
            Self::Amplitude | Self::OtherAnalog(4) | Self::Phase | Self::Fourier(_)
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CurveSourceKind {
    Analog,
    ScalarDigital,
    DigitalBus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurveSource<'a> {
    pub provider_id: u32,
    pub signal_id: u16,
    /// Zero-based index accepted by the provider's sample readers.
    pub channel: usize,
    pub name: ArchiveText<'a>,
    pub kind: CurveSourceKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChartPen {
    /// Native Delphi color value.
    pub color: u32,
    pub style: u32,
    pub width: u32,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ChartCurve<'a> {
    pub id: u32,
    pub source: CurveSource<'a>,
    pub x_axis: u32,
    pub y_axis: u32,
    pub view: CurveView,
    pub pen: ChartPen,
    /// Only native analog line curves have marker fields.
    pub analog: Option<super::AnalogOptions>,
    /// The source permits a horizontal display shift in this session.
    pub shift_enabled: bool,
    /// Saved bus number system (0 binary, 1 octal, 2 decimal, 3 hexadecimal).
    /// Preserve unknown values for display-only access to newer archives.
    pub bus_numbers: Option<u8>,
    /// Saved bus-member selector in its legacy encoding, when present.
    pub member_selector: Option<&'a [u8]>,
}

impl<'a> Archive<'a> {
    /// Resolve saved page titles, axes and curve bindings in archive order.
    ///
    /// # Errors
    /// Reports malformed presentation records, unsupported revisions and
    /// missing or incompatible source and axis references.
    pub fn chart_pages(&self) -> io::Result<Vec<ChartPage<'a>>> {
        let mut pages = Vec::new();
        let mut page_positions = BTreeMap::new();
        let mut axes = BTreeMap::new();
        for object in &self.objects {
            match object.kind {
                ObjectKind::Page { id } => {
                    page_positions.insert(id, pages.len());
                    pages.push(read_page(id, root(object)?)?);
                }
                ObjectKind::PageItem {
                    id,
                    page,
                    coordinates,
                } if root(object)?.tag == AXIS => {
                    axes.insert(id, (page, coordinates));
                }
                _ => {}
            }
        }

        let mut coordinate_positions = BTreeMap::new();
        for object in &self.objects {
            if let ObjectKind::Coordinates { id, page } = object.kind {
                let page_index = *page_positions.get(&page).ok_or_else(|| {
                    invalid(format!(
                        "TDR coordinate system {id} references missing page {page}."
                    ))
                })?;
                let groups = &mut pages[page_index].coordinates;
                coordinate_positions.insert((page, id), (page_index, groups.len()));
                groups.push(ChartCoordinates {
                    id,
                    mode: CoordinateMode::read(root(object)?),
                    axes: Vec::new(),
                    curves: Vec::new(),
                });
            }
        }

        let channels = index_channels(&self.objects)?;
        for object in &self.objects {
            let ObjectKind::PageItem {
                id,
                page,
                coordinates,
            } = object.kind
            else {
                continue;
            };
            let &(page_index, coordinate_index) = coordinate_positions
                .get(&(page, coordinates))
                .ok_or_else(|| {
                    invalid(format!(
                        "TDR page item {id} has no coordinate system on page {page}."
                    ))
                })?;
            let group = &mut pages[page_index].coordinates[coordinate_index];
            let record = root(object)?;
            match record.tag {
                AXIS => group.axes.push(read_axis(id, record)?),
                ANALOG_CURVE | DIGITAL_CURVE | STEM_CURVE => {
                    let curve = read_curve(id, record, &channels)?;
                    for axis in [curve.x_axis, curve.y_axis] {
                        if axes.get(&axis) != Some(&(page, coordinates)) {
                            return Err(invalid(format!(
                                "TDR curve {id} references axis {axis} outside coordinate system {coordinates} on page {page}."
                            )));
                        }
                    }
                    group.curves.push(curve);
                }
                _ => {}
            }
        }
        for page in &pages {
            page.view.validate(page)?;
        }
        Ok(pages)
    }
}

fn root<'a>(object: &Object<'a>) -> io::Result<Record<'a>> {
    object
        .records
        .first()
        .copied()
        .ok_or_else(|| invalid("TDR object is missing its record."))
}

struct BoundChannel<'a> {
    source: CurveSource<'a>,
    mode: Option<u8>,
    shift_enabled: bool,
}

fn index_channels<'a>(
    objects: &[Object<'a>],
) -> io::Result<BTreeMap<(u32, u16), BoundChannel<'a>>> {
    let mut channels = BTreeMap::new();
    for object in objects {
        let ObjectKind::Provider {
            id, signal_count, ..
        } = object.kind
        else {
            continue;
        };
        let definitions = object
            .records
            .get(2..)
            .and_then(|records| records.get(..signal_count))
            .ok_or_else(|| invalid(format!("TDR provider {id} is missing signal definitions.")))?;
        let mode = object
            .records
            .get(1)
            .and_then(|list| list.payload.get(12))
            .copied();
        for (channel, &record) in definitions.iter().enumerate() {
            let signal = read_signal_header(record, &mut 0)?;
            let kind = match record.tag {
                ANALOG_SIGNAL => CurveSourceKind::Analog,
                DIGITAL_SIGNAL => CurveSourceKind::ScalarDigital,
                BUS_SIGNAL => CurveSourceKind::DigitalBus,
                _ => return Err(invalid(format!("Unsupported TDR signal in provider {id}."))),
            };
            // FUN_01CC5FA0 selects the first matching ID in provider order.
            channels.entry((id, signal.id)).or_insert(BoundChannel {
                source: CurveSource {
                    provider_id: id,
                    signal_id: signal.id,
                    channel,
                    name: signal.name,
                    kind,
                },
                mode,
                shift_enabled: signal.shift_enabled,
            });
        }
    }
    Ok(channels)
}

pub fn read_page(id: u32, record: Record<'_>) -> io::Result<ChartPage<'_>> {
    let mut at = 4;
    let title = obss::read_string_bytes(record.payload, &mut at).map_err(invalid)?;
    Ok(ChartPage {
        id,
        title,
        view: super::PageView::read(record, at + 32)?.0,
        coordinates: Vec::new(),
    })
}

pub const AXIS_FONTS_AT: usize = 30;

pub fn read_font<'a>(record: Record<'a>, at: &mut usize) -> io::Result<ChartFont<'a>> {
    // FUN_01D31C60 reads color, size in points and style after the font name.
    let family = obss::read_string_bytes(record.payload, at).map_err(invalid)?;
    let font = ChartFont {
        family,
        color: u32_at(record, *at)?,
        size_points: i32::from_le_bytes(field_at(record, *at + 4)?),
        style_flags: u32_at(record, *at + 8)?,
    };
    *at += 12;
    Ok(font)
}

pub fn read_axis_caption<'a>(record: Record<'a>, at: &mut usize) -> io::Result<ArchiveText<'a>> {
    if record.revision < 0x11 {
        Ok(ArchiveText::Legacy(
            obss::read_string_bytes(record.payload, at).map_err(invalid)?,
        ))
    } else {
        Ok(ArchiveText::Unicode(read_utf16(record, at)?))
    }
}

pub fn read_axis(id: u32, record: Record<'_>) -> io::Result<ChartAxis<'_>> {
    if !(0x10..=0x22).contains(&record.revision) {
        return Err(invalid(format!(
            "Unsupported TDR axis revision 0x{:04X}.",
            record.revision
        )));
    }
    let [mode] = field_at(record, 12)?;
    // FUN_01CD8B40 reads two fonts after the fixed fields, then the current
    // and saved ranges, caption, unit suffix and orientation.
    let mut at = AXIS_FONTS_AT;
    let caption_font = read_font(record, &mut at)?;
    let number_font = read_font(record, &mut at)?;
    let range = |offset| -> io::Result<AxisRange> {
        Ok(AxisRange::new(
            f64::from_le_bytes(field_at(record, offset)?),
            f64::from_le_bytes(field_at(record, offset + 8)?),
        ))
    };
    let current_range = range(at)?;
    let saved_range = range(at + 16)?;
    at += 32;
    let caption = read_axis_caption(record, &mut at)?;
    let unit_suffix = obss::read_string_bytes(record.payload, &mut at).map_err(invalid)?;
    let orientation = *record
        .payload
        .get(at)
        .ok_or_else(|| invalid(format!("TDR axis {id} is missing its orientation.")))?;
    Ok(ChartAxis {
        id,
        caption,
        unit_suffix,
        scale: AxisScale::from_code(mode),
        decibels: mode == 1,
        orientation,
        current_range,
        saved_range,
        formatting: ChartAxisFormatting {
            divisions: i32::from_le_bytes(field_at(record, 13)?),
            number_format: field_at::<1>(record, 17)?[0],
            divide_by_factor: f64::from_le_bytes(field_at(record, 18)?),
            precision: i32::from_le_bytes(field_at(record, 26)?),
            caption_font,
            number_font,
        },
    })
}

pub const fn curve_pen_at(tag: u16) -> usize {
    if tag == ANALOG_CURVE { 13 } else { 12 }
}

pub const fn curve_offsets(tag: u16) -> (usize, usize) {
    match tag {
        ANALOG_CURVE => (38, 47), // FUN_01AB4C60
        STEM_CURVE => (24, 33),   // FUN_01ABA0B0
        _ => (24, 32),            // FUN_01AB95E0
    }
}

fn read_curve<'a>(
    id: u32,
    record: Record<'a>,
    channels: &BTreeMap<(u32, u16), BoundChannel<'a>>,
) -> io::Result<ChartCurve<'a>> {
    let analog = record.tag != DIGITAL_CURVE;
    let max_revision = if analog { 0x20 } else { 0x30 };
    if !(0x10..=max_revision).contains(&record.revision) {
        return Err(invalid(format!(
            "Unsupported TDR curve revision 0x{:04X}.",
            record.revision
        )));
    }
    // The line, digital and stem readers place references after different
    // option fields. Signal IDs are serialized as signed shorts.
    let pen_at = curve_pen_at(record.tag);
    let (source_at, axes_at) = curve_offsets(record.tag);
    let provider = u32_at(record, source_at)?;
    let signal = i32::from_le_bytes(field_at(record, source_at + 4)?);
    let signal_id = u16::from_le_bytes(i16::try_from(signal).map_err(invalid)?.to_le_bytes());
    let BoundChannel {
        source,
        mode,
        shift_enabled,
    } = channels.get(&(provider, signal_id)).ok_or_else(|| {
        invalid(format!(
            "TDR curve {id} references missing signal {signal} in provider {provider}."
        ))
    })?;
    if analog != (source.kind == CurveSourceKind::Analog) {
        return Err(invalid(format!(
            "TDR curve {id} references an incompatible signal in provider {provider}."
        )));
    }
    let view = if analog {
        let [view] = field_at(record, axes_at - 1)?;
        match view {
            1 => CurveView::Values,
            2 => CurveView::Amplitude,
            7 => CurveView::Phase,
            8 => CurveView::Characteristic,
            9 => CurveView::Nyquist,
            11 => CurveView::GroupDelay,
            0x0c..=0x0f => {
                super::noise::diagram(view).map_or(CurveView::OtherAnalog(view), CurveView::Noise)
            }
            other => FourierView::from_code(other)
                .map_or(CurveView::OtherAnalog(other), CurveView::Fourier),
        }
    } else {
        CurveView::Digital
    };
    let fourier_mode = Some(SampleMode::Fourier as u8);
    let noise_mode = Some(SampleMode::Noise as u8);
    if analog
        && ((*mode == fourier_mode && !view.supports_fourier())
            || (mode.is_some() && *mode != fourier_mode && matches!(view, CurveView::Fourier(_)))
            || (mode.is_some() && (*mode == noise_mode) != matches!(view, CurveView::Noise(_))))
    {
        return Err(invalid(format!(
            "TDR curve {id} has a view incompatible with its sample mode."
        )));
    }
    let bus_numbers = if source.kind == CurveSourceKind::DigitalBus && record.revision > 0x10 {
        let [numbers] = field_at(record, 40)?;
        Some(numbers)
    } else {
        None
    };
    let member_selector = if !analog && record.revision > 0x10 {
        Some(obss::read_string_bytes(record.payload, &mut 41).map_err(invalid)?)
    } else {
        None
    };
    Ok(ChartCurve {
        id,
        source: source.clone(),
        x_axis: u32_at(record, axes_at)?,
        y_axis: u32_at(record, axes_at + 4)?,
        view,
        pen: ChartPen {
            color: u32_at(record, pen_at)?,
            style: u32_at(record, pen_at + 4)?,
            width: u32_at(record, pen_at + 8)?,
        },
        analog: super::AnalogOptions::read(record)?,
        shift_enabled: record.tag == ANALOG_CURVE && *shift_enabled,
        bus_numbers,
        member_selector,
    })
}
