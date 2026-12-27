use tiara_core::diagram_axis::AxisRange;
use tiara_core::diagram_persistence::tdr::{
    AxisEdit, AxisMode, ChartAxis, ChartAxisFormatting, ChartFont, ChartPen, NewChartAxis, PenEdit,
};

use crate::result_axis::{AxisFont, AxisNumberFormat, AxisPresentation, AxisScale};
use crate::result_presentation::{CurvePresentation, PenStyle};

use super::super::{legacy_text, project_font};

pub(super) struct StagedAxis<'a> {
    edit: AxisEdit<'a>,
    caption_font: Option<NativeFont>,
    number_font: Option<NativeFont>,
}

impl StagedAxis<'_> {
    pub(super) fn as_edit(&self) -> AxisEdit<'_> {
        AxisEdit {
            caption_font: self.caption_font.as_ref().map(NativeFont::as_font),
            number_font: self.number_font.as_ref().map(NativeFont::as_font),
            ..self.edit
        }
    }
}

pub(super) fn caption_edit<'a>(
    native: &ChartAxis<'_>,
    previous: &str,
    title: &'a str,
) -> (Option<&'a str>, Option<&'static [u8]>) {
    if previous == title {
        return (None, None);
    }
    let suffix = legacy_text(native.unit_suffix);
    title.strip_suffix(&suffix).map_or_else(
        || (Some(title), Some(b"".as_slice())),
        |caption| (Some(caption), None),
    )
}

pub(super) fn axis_edit<'a>(
    native: &ChartAxis<'a>,
    previous: &AxisPresentation,
    accepted: &'a AxisPresentation,
) -> Result<StagedAxis<'a>, String> {
    let (caption, unit_suffix) = caption_edit(native, &previous.title, &accepted.title);
    if native.decibels != (previous.scale == AxisScale::Decibels) {
        return Err("The decibel setting has changed. Reopen the axis editor.".into());
    }
    let range = (native.decibels != (accepted.scale == AxisScale::Decibels)
        || changed_number(previous.lower, accepted.lower).is_some()
        || changed_number(previous.upper, accepted.upper).is_some())
    .then_some(AxisRange::new(accepted.lower, accepted.upper));
    let mode = (previous.scale != accepted.scale).then_some(match accepted.scale {
        AxisScale::Linear => AxisMode::Linear,
        AxisScale::Logarithmic => AxisMode::Logarithmic,
        AxisScale::Decibels => AxisMode::Decibels,
    });
    let divisions = (previous.divisions != accepted.divisions)
        .then(|| i32::try_from(accepted.divisions).map_err(|error| error.to_string()))
        .transpose()?;
    let number_format = (previous.number_format != accepted.number_format)
        .then(|| number_format(accepted.number_format))
        .transpose()?;
    let edit = AxisEdit {
        caption,
        unit_suffix,
        mode,
        current_range: range,
        saved_range: range,
        divisions,
        number_format,
        divide_by_factor: changed_number(previous.divide_by_factor, accepted.divide_by_factor),
        precision: (previous.precision != accepted.precision)
            .then_some(i32::from(accepted.precision)),
        ..AxisEdit::default()
    };
    Ok(StagedAxis {
        edit,
        caption_font: NativeFont::changed(
            native.formatting.caption_font,
            &previous.axis_font,
            &accepted.axis_font,
        )?,
        number_font: NativeFont::changed(
            native.formatting.number_font,
            &previous.number_font,
            &accepted.number_font,
        )?,
    })
}

fn changed_number(previous: f64, next: f64) -> Option<f64> {
    (previous.to_bits() != next.to_bits()).then_some(next)
}

const fn number_format(value: AxisNumberFormat) -> Result<u8, &'static str> {
    match value {
        AxisNumberFormat::Decimal => Ok(0),
        AxisNumberFormat::Engineering => Ok(1),
        AxisNumberFormat::ArchiveScientific => Ok(2),
        _ => Err("Choose Decimal, Engineering or Scientific for an archived axis."),
    }
}

pub(super) struct NativeFont {
    family: Vec<u8>,
    color: u32,
    size_points: i32,
    style_flags: u32,
}

impl NativeFont {
    pub(super) fn changed(
        native: ChartFont<'_>,
        previous: &AxisFont,
        accepted: &AxisFont,
    ) -> Result<Option<Self>, String> {
        if previous == accepted {
            return Ok(None);
        }
        Self::edited(native, previous, accepted).map(Some)
    }

    fn edited(
        native: ChartFont<'_>,
        previous: &AxisFont,
        accepted: &AxisFont,
    ) -> Result<Self, String> {
        let family = if previous.family == accepted.family {
            native.family.to_vec()
        } else {
            legacy_bytes(&accepted.family)?
        };
        let color = if previous.color == accepted.color {
            native.color
        } else {
            native_color(accepted.color.as_deref())?
        };
        let size_points = if previous.size_points == accepted.size_points {
            native.size_points
        } else {
            i32::from(accepted.size_points)
        };
        let mut style_flags = native.style_flags;
        // Keep unknown bits and any native flag for a field the user did not edit.
        for (index, (old, new)) in [
            (previous.bold, accepted.bold),
            (previous.italic, accepted.italic),
            (previous.underline, accepted.underline),
            (previous.strikeout, accepted.strikeout),
        ]
        .into_iter()
        .enumerate()
        {
            if old != new {
                style_flags = (style_flags & !(1 << index)) | (u32::from(new) << index);
            }
        }
        Ok(Self {
            family,
            color,
            size_points,
            style_flags,
        })
    }

    pub(super) fn as_font(&self) -> ChartFont<'_> {
        ChartFont {
            family: &self.family,
            color: self.color,
            size_points: self.size_points,
            style_flags: self.style_flags,
        }
    }
}

pub(super) fn pen_edit(
    previous: &CurvePresentation,
    accepted: &CurvePresentation,
) -> Result<Option<PenEdit>, String> {
    let color = (previous.color != accepted.color)
        .then(|| native_color(accepted.color.as_deref()))
        .transpose()?;
    let style =
        (previous.line_style != accepted.line_style).then(|| native_pen_style(accepted.line_style));
    let width =
        (previous.line_width != accepted.line_width).then_some(u32::from(accepted.line_width));
    Ok(
        (color.is_some() || style.is_some() || width.is_some()).then_some(PenEdit {
            color,
            style,
            width,
        }),
    )
}

pub(super) const fn native_pen_style(style: PenStyle) -> u32 {
    match style {
        PenStyle::Solid => 0,
        PenStyle::Dash => 1,
        PenStyle::Dot => 2,
        PenStyle::DashDot => 3,
        PenStyle::DashDotDot => 4,
        PenStyle::Clear => 5,
        PenStyle::InsideFrame => 6,
    }
}

pub(super) fn chart_pen(curve: &CurvePresentation) -> Result<ChartPen, String> {
    Ok(ChartPen {
        color: native_color(curve.color.as_deref())?,
        style: native_pen_style(curve.line_style),
        width: u32::from(curve.line_width),
    })
}

pub(super) struct ComputedAxis {
    view: AxisPresentation,
    saved_range: AxisRange,
    caption_font: NativeFont,
    number_font: NativeFont,
}

impl ComputedAxis {
    pub(super) fn new(view: AxisPresentation, range: [f64; 2]) -> Result<Self, String> {
        Self::with_template(view, range, None)
    }

    // Imported row axes inherit the original record's system colors, legacy
    // font names and unexposed style flags when splitting or collecting curves.
    pub(super) fn with_template(
        view: AxisPresentation,
        [minimum, maximum]: [f64; 2],
        template: Option<&ChartAxis<'_>>,
    ) -> Result<Self, String> {
        let view = view.validated()?;
        let font = |native: Option<ChartFont<'_>>, accepted: &AxisFont| {
            native.map_or_else(
                || NativeFont::from_view(accepted),
                |original| NativeFont::edited(original, &project_font(original), accepted),
            )
        };
        let caption_font = font(template.map(|a| a.formatting.caption_font), &view.axis_font)?;
        let number_font = font(
            template.map(|a| a.formatting.number_font),
            &view.number_font,
        )?;
        Ok(Self {
            view,
            saved_range: AxisRange::new(minimum, maximum),
            caption_font,
            number_font,
        })
    }

    pub(super) fn chart(
        &self,
        orientation: u8,
        decibels: bool,
    ) -> Result<NewChartAxis<'_>, String> {
        let mode = match (self.view.scale, decibels) {
            (AxisScale::Linear, false) => AxisMode::Linear,
            (AxisScale::Logarithmic, false) => AxisMode::Logarithmic,
            (AxisScale::Linear, true) => AxisMode::Decibels,
            (AxisScale::Decibels, true) if orientation == 1 => AxisMode::Decibels,
            (AxisScale::Decibels, _) => {
                return Err("Decibels require a magnitude Y axis.".into());
            }
            (AxisScale::Logarithmic, true) => {
                return Err("The native archive uses a linear axis for decibel values.".into());
            }
        };
        let number_format = match self.view.number_format {
            AxisNumberFormat::General | AxisNumberFormat::Fixed => 0,
            AxisNumberFormat::Scientific => 2,
            value => number_format(value)?,
        };
        Ok(NewChartAxis {
            caption: &self.view.title,
            unit_suffix: b"",
            mode,
            orientation,
            current_range: AxisRange::new(self.view.lower, self.view.upper),
            saved_range: self.saved_range,
            formatting: ChartAxisFormatting {
                divisions: i32::try_from(self.view.divisions).map_err(|error| error.to_string())?,
                precision: i32::from(self.view.precision),
                number_format,
                divide_by_factor: self.view.divide_by_factor,
                caption_font: self.caption_font.as_font(),
                number_font: self.number_font.as_font(),
            },
        })
    }
}

impl NativeFont {
    pub(super) fn from_view(font: &AxisFont) -> Result<Self, String> {
        let styles = [font.bold, font.italic, font.underline, font.strikeout];
        Ok(Self {
            family: legacy_bytes(&font.family)?,
            color: native_color(font.color.as_deref())?,
            size_points: i32::from(font.size_points),
            style_flags: styles
                .into_iter()
                .enumerate()
                .fold(0, |flags, (bit, on)| flags | (u32::from(on) << bit)),
        })
    }
}

pub(super) fn native_color(color: Option<&str>) -> Result<u32, String> {
    let Some(color) = color else {
        // Delphi clDefault is also the adapter's theme-color placeholder.
        return Ok(0x2000_0000);
    };
    let hex = color
        .strip_prefix('#')
        .ok_or("Archive colors require #RRGGBB.")?;
    let rgb = match hex.len() {
        6 => hex,
        8 if hex.as_bytes()[6..].eq_ignore_ascii_case(b"ff") => &hex[..6],
        _ => return Err("TINA diagram colors must be opaque RGB.".into()),
    };
    let [_, r, g, b] = u32::from_str_radix(rgb, 16)
        .map_err(|error| error.to_string())?
        .to_be_bytes();
    Ok(u32::from_le_bytes([r, g, b, 0]))
}

#[cfg(windows)]
pub(super) fn legacy_bytes(text: &str) -> Result<Vec<u8>, String> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Globalization::{CP_ACP, WideCharToMultiByte};

    if text.is_empty() {
        return Ok(Vec::new());
    }
    let units: Vec<_> = text.encode_utf16().collect();
    let length = i32::try_from(units.len()).map_err(|error| error.to_string())?;
    // Both calls use a length-delimited UTF-16 slice. The first call requests
    // the required byte count, then the second fills exactly that buffer.
    let count = unsafe {
        WideCharToMultiByte(
            CP_ACP,
            0,
            units.as_ptr(),
            length,
            null_mut(),
            0,
            null(),
            null_mut(),
        )
    };
    let mut bytes = vec![0; usize::try_from(count).map_err(|error| error.to_string())?];
    if count <= 0 {
        return Err("The archive text could not be encoded in the Windows code page.".into());
    }
    let written = unsafe {
        WideCharToMultiByte(
            CP_ACP,
            0,
            units.as_ptr(),
            length,
            bytes.as_mut_ptr(),
            count,
            null(),
            null_mut(),
        )
    };
    if written != count || legacy_text(&bytes) != text {
        return Err("The archive text contains characters outside the Windows code page.".into());
    }
    Ok(bytes)
}

#[cfg(not(windows))]
pub(super) fn legacy_bytes(text: &str) -> Result<Vec<u8>, String> {
    if text.is_ascii() {
        Ok(text.as_bytes().to_vec())
    } else {
        Err("This archive field needs the original Windows code page.".into())
    }
}
