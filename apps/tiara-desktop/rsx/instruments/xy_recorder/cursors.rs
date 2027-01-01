use super::projection::{Trace, cursor_value};
use serde::Serialize;
use wasm_bindgen::prelude::*;

#[derive(Clone, Copy, Serialize)]
pub(super) struct CursorAxis {
    pub values: [f64; 2],
    pub scale: f64,
    pub min: f64,
    pub max: f64,
    #[serde(skip)]
    positions: [f64; 2],
    #[serde(skip)]
    offset: f64,
    #[serde(skip)]
    limit: f64,
}

impl Trace {
    pub(super) fn axis(self, horizontal: bool) -> CursorAxis {
        let (positions, scale, offset, limit) = if horizontal {
            (self.cursors.x_div, self.x_per_div, self.x_offset, 5_f64)
        } else {
            (self.cursors.y_div, self.y_per_div, self.y_offset, 4_f64)
        };
        CursorAxis {
            values: positions.map(|p| cursor_value(p, scale, offset)),
            scale,
            min: (-limit).mul_add(scale, -offset),
            max: limit.mul_add(scale, -offset),
            limit,
            positions,
            offset,
        }
    }
}

impl CursorAxis {
    pub(super) fn moved(self, index: usize, value: f64, linked: bool) -> [f64; 2] {
        let mut positions = self.positions;
        let requested = (value + self.offset) / self.scale;
        let clamp = |n: f64| n.clamp(-self.limit, self.limit);
        if !linked {
            positions[index] = clamp(requested);
            return positions;
        }
        // Both cursors stop together when either one reaches the edge.
        let [a, b] = positions;
        let delta = (requested - positions[index])
            .max(-self.limit - a.min(b))
            .min(self.limit - a.max(b));
        positions.map(|position| clamp(position + delta))
    }
}

#[wasm_bindgen]
pub fn xy_cursor_axis(
    settings: &str,
    horizontal: bool,
    index: Option<usize>,
    value: f64,
    linked: bool,
) -> Result<String, JsError> {
    let trace: Trace = serde_json::from_str(settings)?;
    let axis = trace.axis(horizontal);
    Ok(if let Some(i @ 0..=1) = index {
        serde_json::to_string(&axis.moved(i, value, linked))?
    } else {
        serde_json::to_string(&axis)?
    })
}
