use std::fmt::Write as _;

use windows_sys::Win32::Graphics::Gdi::{DEFAULT_CHARSET, LOGFONTW};

use super::super::AxisFont;

pub struct NativeSeed {
    original: AxisFont,
    pub logfont: LOGFONTW,
    pub rgb: u32,
    pub alpha: u8,
}

pub fn seed(font: &AxisFont, theme: &str, dpi: i32) -> Result<NativeSeed, String> {
    let color = super::resolved_color(font, theme)?;
    let family = font.family.encode_utf16().collect::<Vec<_>>();
    if family.len() >= 32 || family.contains(&0) {
        return Err(
            "The system font picker needs a family of at most 31 UTF-16 units without a NUL."
                .into(),
        );
    }
    if dpi <= 0 {
        return Err("The font picker display resolution is not available.".into());
    }
    // LOGFONT MM_TEXT character height: -MulDiv(points, LOGPIXELSY, 72).
    let pixels = (i64::from(font.size_points) * i64::from(dpi) + 36) / 72;
    let height = i32::try_from(-pixels).map_err(|error| error.to_string())?;
    if height == 0 {
        return Err("The font size cannot be represented at this display resolution.".into());
    }
    let mut logfont = LOGFONTW {
        lfHeight: height,
        lfWeight: if font.bold { 700 } else { 400 },
        lfItalic: u8::from(font.italic),
        lfUnderline: u8::from(font.underline),
        lfStrikeOut: u8::from(font.strikeout),
        lfCharSet: DEFAULT_CHARSET,
        ..Default::default()
    };
    logfont.lfFaceName[..family.len()].copy_from_slice(&family);
    // resolved_color validated ASCII RGB/RGBA before these byte slices.
    let component =
        |at| u8::from_str_radix(&color[at..at + 2], 16).map_err(|error| error.to_string());
    let rgb = u32::from_le_bytes([component(1)?, component(3)?, component(5)?, 0]);
    let alpha = if color.len() == 9 { component(7)? } else { 255 };
    Ok(NativeSeed {
        original: font.clone(),
        logfont,
        rgb,
        alpha,
    })
}

pub fn complete(
    input: &NativeSeed,
    chosen: &LOGFONTW,
    tenths: i32,
    rgb: u32,
) -> Result<AxisFont, String> {
    if tenths <= 0 || tenths % 10 != 0 {
        return Err("Choose a whole point size; fractional sizes are not represented by the axis font model.".into());
    }
    let bold = match chosen.lfWeight {
        400 => false,
        700 => true,
        weight => {
            return Err(format!(
                "The axis font model cannot represent native font weight {weight}. Choose Normal or Bold."
            ));
        }
    };
    let end = chosen
        .lfFaceName
        .iter()
        .position(|unit| *unit == 0)
        .ok_or("The system font family is not terminated.")?;
    let family = String::from_utf16(&chosen.lfFaceName[..end])
        .map_err(|error| format!("Invalid system font family: {error}"))?;
    if rgb & 0xff00_0000 != 0 {
        return Err("The system font color is not an RGB COLORREF.".into());
    }
    let color = if rgb == input.rgb {
        input.original.color.clone()
    } else {
        let [red, green, blue, _] = rgb.to_le_bytes();
        let mut color = format!("#{red:02x}{green:02x}{blue:02x}");
        if input.alpha != 255 {
            let _ = write!(color, "{:02x}", input.alpha);
        }
        Some(color)
    };
    let selected = AxisFont {
        family,
        size_points: u16::try_from(tenths / 10).map_err(|error| error.to_string())?,
        bold,
        italic: chosen.lfItalic != 0,
        underline: chosen.lfUnderline != 0,
        strikeout: chosen.lfStrikeOut != 0,
        color,
    };
    selected.validate()?;
    Ok(selected)
}

#[cfg(feature = "desktop")]
pub(super) fn show(
    window: &tauri::WebviewWindow,
    font: &AxisFont,
    theme: &str,
) -> Result<Option<AxisFont>, String> {
    use windows_sys::Win32::Graphics::Gdi::{GetDC, GetDeviceCaps, LOGPIXELSY, ReleaseDC};
    use windows_sys::Win32::UI::Controls::Dialogs::{
        CF_EFFECTS, CF_INITTOLOGFONTSTRUCT, CF_LIMITSIZE, CF_NOSCRIPTSEL, CF_SCREENFONTS,
        CHOOSEFONTW, ChooseFontW, CommDlgExtendedError,
    };
    let owner = window.hwnd().map_err(|error| error.to_string())?.0;
    if owner.is_null() {
        return Err("The font picker window is not available.".into());
    }
    let resolution_index = i32::try_from(LOGPIXELSY).map_err(|error| error.to_string())?;
    // SAFETY: the Tauri host runs this call on its main thread with the live
    // caller window. The display context is released on that same thread.
    let context = unsafe { GetDC(owner) };
    if context.is_null() {
        return Err("The font picker display context is not available.".into());
    }
    // SAFETY: context is the checked display context acquired above.
    let dpi = unsafe { GetDeviceCaps(context, resolution_index) };
    // SAFETY: this releases precisely the context acquired from owner above.
    unsafe {
        ReleaseDC(owner, context);
    }
    let input = seed(font, theme, dpi)?;
    let mut chosen = input.logfont;
    let mut dialog = CHOOSEFONTW {
        lStructSize: u32::try_from(std::mem::size_of::<CHOOSEFONTW>())
            .map_err(|error| error.to_string())?,
        hwndOwner: owner,
        lpLogFont: &raw mut chosen,
        iPointSize: i32::from(font.size_points) * 10,
        Flags: CF_SCREENFONTS | CF_INITTOLOGFONTSTRUCT | CF_EFFECTS | CF_LIMITSIZE | CF_NOSCRIPTSEL,
        rgbColors: input.rgb,
        nSizeMin: 1,
        nSizeMax: 144,
        ..Default::default()
    };
    // SAFETY: official windows-sys ABI structs, with the exact size and an
    // owned LOGFONT that remains alive throughout the synchronous dialog.
    if unsafe { ChooseFontW(&raw mut dialog) } == 0 {
        // SAFETY: queried immediately after the failed dialog on this thread.
        let code = unsafe { CommDlgExtendedError() };
        return if code == 0 {
            Ok(None)
        } else {
            Err(format!("The system font picker failed (0x{code:04X})."))
        };
    }
    complete(&input, &chosen, dialog.iPointSize, dialog.rgbColors).map(Some)
}
