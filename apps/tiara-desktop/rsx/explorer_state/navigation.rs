use wasm_bindgen::prelude::*;

// A component occupies one grid square. Preserve automatic fitting when the
// whole square is visible, and allow negative sheet origins on a reveal.
#[wasm_bindgen]
pub fn explorer_pan(values: &[f64]) -> Option<Vec<f64>> {
    let &[x, y, scale, at_x, at_y, width, height, grid, margin] = values else {
        return None;
    };
    if width <= 0.0 || height <= 0.0 || scale <= 0.0 || grid <= 0.0 {
        return None;
    }
    let left = -x / scale / grid;
    let top = -y / scale / grid;
    let across = width / scale / grid;
    let down = height / scale / grid;
    if at_x >= left && at_y >= top && at_x + 1.0 <= left + across && at_y + 1.0 <= top + down {
        return None;
    }
    let reveal = |value: f64, start: f64, extent: f64| {
        let padding = margin.max(0.0).min(extent / 2.0);
        let origin = if value - padding < start {
            value - padding
        } else if value + padding >= start + extent {
            value + padding - extent + 1.0
        } else {
            start
        };
        let pixels = js_sys::Math::round(origin) * grid * scale;
        12.0 - pixels
    };
    Some(vec![reveal(at_x, left, across), reveal(at_y, top, down)])
}
