//! Shared footprint and symbol operations for the library editor and inspectors.
mod drawing;
mod items;
mod manual;
pub mod record;
mod selection;

use serde::Serialize;
use wasm_bindgen::prelude::*;

type Point = [f64; 2];

fn encode(value: &impl Serialize) -> Result<String, JsError> {
    Ok(serde_json::to_string(value)?)
}

#[wasm_bindgen]
pub fn footprint_arc(points: &[f64]) -> Result<String, JsValue> {
    let [x, y, mx, my, ex, ey] = points else {
        return Err(js_sys::RangeError::new("an arc requires three points").into());
    };
    if !points.iter().all(|n| n.is_finite()) {
        return Err(js_sys::RangeError::new("arc points must be finite numbers").into());
    }
    // Canonicalize signed zero before formatting the SVG path.
    Ok(crate::footprint_layers::arc(
        [x + 0.0, y + 0.0],
        [mx + 0.0, my + 0.0],
        [ex + 0.0, ey + 0.0],
    ))
}
