use serde::Deserialize;
use serde_json::json;
use wasm_bindgen::prelude::*;

use super::{decimal, encode, parse};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(clippy::struct_excessive_bools)] // Independent font decorations from the plot snapshot.
struct Font {
    family: String,
    size_points: f64,
    bold: bool,
    italic: bool,
    underline: bool,
    strikeout: bool,
    color: Option<String>,
}

#[wasm_bindgen]
pub fn plot_font_style(source: &str) -> Result<String, JsError> {
    let font: Font = parse(source)?;
    let decoration = match (font.underline, font.strikeout) {
        (true, true) => "underline line-through",
        (true, false) => "underline",
        (false, true) => "line-through",
        (false, false) => "none",
    };
    let mut style = json!({
        "fontFamily": font.family,
        "fontSize": format!("{}pt", decimal(font.size_points)),
        "fontWeight": if font.bold { "bold" } else { "normal" },
        "fontStyle": if font.italic { "italic" } else { "normal" },
        "textDecoration": decoration
    });
    if let Some(color) = font.color {
        style["fill"] = color.into();
    }
    encode(&style)
}

fn hex(color: &str) -> bool {
    color
        .strip_prefix('#')
        .is_some_and(|s| s.as_bytes().iter().all(u8::is_ascii_hexdigit))
}

#[wasm_bindgen]
pub fn plot_font_channels(color: Option<String>) -> Result<String, JsError> {
    let color = color.unwrap_or_else(|| "#ffffff".into());
    if !matches!(color.len(), 7 | 9) || !hex(&color) {
        return Err(JsError::new(
            "Axis font color must be #RRGGBB or #RRGGBBAA.",
        ));
    }
    let (rgb, suffix) = color.split_at(7);
    let alpha = if suffix.is_empty() {
        255
    } else {
        u8::from_str_radix(suffix, 16)?
    };
    encode(&json!({"rgb": rgb, "alpha": alpha}))
}

#[wasm_bindgen]
pub fn plot_font_color(rgb: &str, alpha: f64) -> Result<String, JsError> {
    if rgb.len() != 7 || !hex(rgb) {
        return Err(JsError::new("Axis font RGB must be #RRGGBB."));
    }
    if !(0.0..=255.0).contains(&alpha) || alpha.fract() != 0.0 {
        return Err(JsError::new(
            "Axis font alpha must be an integer between 0 and 255.",
        ));
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let byte = alpha as u8; // Range and integrality checked above.
    if byte == 255 {
        Ok(rgb.into())
    } else {
        Ok(format!("{rgb}{byte:02x}"))
    }
}
