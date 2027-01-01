//! Text appearance, spacing and shared equation substitution rules.
mod background;
mod font;
mod settings;

use serde::{Deserialize, Serialize};

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Properties {
    font_family: String,
    font_size: u32,
    font_color: u32,
    font_style: u32,
    ratios: [u16; 6],
}

// Windows COLORREF stores red in the low byte.
const fn swap_red_blue(color: u32) -> u32 {
    color.swap_bytes() >> 8
}

fn css(color: u32) -> String {
    format!("#{:06x}", swap_red_blue(color))
}

fn color_ref(text: &str) -> Option<u32> {
    let digits = text.strip_prefix('#')?;
    if digits.len() != 6 || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(digits, 16).ok().map(swap_red_blue)
}
