//! Owned font selection. The adapter returns data; the outer axis edit owns
//! the eventual commit to the result presentation.

use super::AxisFont;

#[cfg(windows)]
pub(super) mod windows;

fn resolved_color<'a>(font: &'a AxisFont, theme: &'a str) -> Result<&'a str, String> {
    font.validate()?;
    let color = font.color.as_deref().unwrap_or(theme);
    let resolved = AxisFont {
        color: Some(color.into()),
        ..font.clone()
    };
    resolved.validate()?;
    Ok(color)
}

pub fn select_with(
    font: &AxisFont,
    theme: &str,
    select: impl FnOnce(&AxisFont, &str) -> Result<Option<AxisFont>, String>,
) -> Result<Option<AxisFont>, String> {
    resolved_color(font, theme)?;
    let selected = select(font, theme)?;
    if let Some(font) = &selected {
        font.validate()?;
    }
    Ok(selected)
}

#[cfg(feature = "desktop")]
pub fn show(
    window: &tauri::WebviewWindow,
    font: &AxisFont,
    theme: &str,
) -> Result<Option<AxisFont>, String> {
    #[cfg(windows)]
    {
        windows::show(window, font, theme)
    }
    #[cfg(not(windows))]
    {
        let _ = (window, font, theme);
        Err("The system font picker is available on Windows.".into())
    }
}
