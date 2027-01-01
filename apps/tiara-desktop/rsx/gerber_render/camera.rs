//! Artwork coordinates use millimetres with positive Y upwards.
//! View offsets and viewport dimensions use CSS pixels.
use tiara_artwork::Bounds;
use wasm_bindgen::prelude::*;

use super::decode;

const FIT_MARGIN_PX: f64 = 24.0;
const MIN_ZOOM: f64 = 1.0 / 8.0;
const MAX_ZOOM: f64 = 4096.0;

#[wasm_bindgen]
pub fn gerber_extent(bounds: &str) -> Result<String, JsValue> {
    let layers: Vec<Option<Bounds>> = decode(bounds)?;
    let extent = layers
        .into_iter()
        .flatten()
        .reduce(|mut combined, layer| {
            combined.min.x = combined.min.x.min(layer.min.x);
            combined.min.y = combined.min.y.min(layer.min.y);
            combined.max.x = combined.max.x.max(layer.max.x);
            combined.max.y = combined.max.y.max(layer.max.y);
            combined
        })
        .filter(|bounds| {
            let width = bounds.max.x - bounds.min.x;
            let height = bounds.max.y - bounds.min.y;
            width.is_finite() && height.is_finite() && (width > 0.0 || height > 0.0)
        });
    serde_json::to_string(&extent).map_err(|error| JsValue::from_str(&error.to_string()))
}

fn fit_scale(room: f64, length: f64) -> f64 {
    if length > 0.0 {
        room / length
    } else {
        f64::INFINITY
    }
}

#[wasm_bindgen]
pub fn gerber_fit(extent: &str, width: f64, height: f64) -> Result<Option<Vec<f64>>, JsValue> {
    let Bounds { min, max } = decode(extent)?;
    let room_x = 2.0_f64.mul_add(-FIT_MARGIN_PX, width);
    let room_y = 2.0_f64.mul_add(-FIT_MARGIN_PX, height);
    if room_x <= 0.0 || room_y <= 0.0 {
        return Ok(None);
    }
    let scale = fit_scale(room_x, max.x - min.x).min(fit_scale(room_y, max.y - min.y));
    Ok(Some(vec![
        scale,
        min.x.midpoint(max.x).mul_add(-scale, width / 2.0),
        min.y.midpoint(max.y).mul_add(scale, height / 2.0),
    ]))
}

#[wasm_bindgen]
pub fn gerber_zoom(
    scale: f64,
    offset_x: f64,
    offset_y: f64,
    fit_scale: f64,
    factor: f64,
    screen_x: f64,
    screen_y: f64,
) -> Vec<f64> {
    let next = (scale * factor).clamp(fit_scale * MIN_ZOOM, fit_scale * MAX_ZOOM);
    let ratio = next / scale;
    vec![
        next,
        (screen_x - offset_x).mul_add(-ratio, screen_x),
        (screen_y - offset_y).mul_add(-ratio, screen_y),
    ]
}

#[wasm_bindgen]
pub fn gerber_point(
    scale: f64,
    offset_x: f64,
    offset_y: f64,
    screen_x: f64,
    screen_y: f64,
) -> Vec<f64> {
    vec![(screen_x - offset_x) / scale, (offset_y - screen_y) / scale]
}

#[wasm_bindgen]
pub fn gerber_millimetres(value: f64) -> String {
    // At negative half increments the original cursor rounds towards positive infinity.
    let rounded = js_sys::Math::round(value * 1000.0) / 1000.0;
    let display = if rounded == 0.0 { 0.0 } else { rounded };
    format!("{display:.3} mm")
}
