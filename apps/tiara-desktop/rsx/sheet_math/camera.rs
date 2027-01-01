use super::{Bounds, Camera, Extents, GRID, Point};
use wasm_bindgen::prelude::*;

const MIN_ZOOM: f64 = 0.25;
const MAX_ZOOM: f64 = 4.0;
const MARGIN: f64 = 12.0;
const FIT_FLOOR: f64 = 0.000_001;

#[wasm_bindgen]
pub fn sheet_scales() -> Vec<f64> {
    vec![GRID, MIN_ZOOM, MAX_ZOOM]
}

impl Camera {
    pub const fn world(self, point: Point, grid: f64) -> Point {
        Point {
            x: (point.x - self.x) / self.scale / grid,
            y: (point.y - self.y) / self.scale / grid,
        }
    }
}

#[wasm_bindgen]
pub fn sheet_world(x: f64, y: f64, pan_x: f64, pan_y: f64, scale: f64) -> Vec<f64> {
    let camera = Camera {
        x: pan_x,
        y: pan_y,
        scale,
    };
    let world = camera.world(Point { x, y }, GRID);
    vec![world.x, world.y]
}

#[wasm_bindgen]
pub fn sheet_snap(x: f64, y: f64) -> Vec<f64> {
    let point = Point { x, y }.snap();
    vec![point.x, point.y]
}

#[wasm_bindgen]
#[allow(
    clippy::suboptimal_flops,
    reason = "Keep pointer anchors consistent with non-fused browser arithmetic"
)]
pub fn sheet_zoom(
    x: f64,
    y: f64,
    scale: f64,
    factor: f64,
    anchor_x: f64,
    anchor_y: f64,
) -> Vec<f64> {
    let zoom = (scale * factor).clamp(MIN_ZOOM, MAX_ZOOM);
    let ratio = zoom / scale;
    vec![
        anchor_x - (anchor_x - x) * ratio,
        anchor_y - (anchor_y - y) * ratio,
        zoom,
    ]
}

const fn fit_scale(size: f64, extent: f64) -> f64 {
    (size - (MARGIN + MARGIN)).max(1.0) / extent
}

#[allow(
    clippy::suboptimal_flops,
    reason = "Match the native sheet fit and pixel rounding"
)]
fn centered(width: f64, height: f64, bounds: Bounds, scale: f64) -> Vec<f64> {
    vec![
        width / 2.0 - (bounds.left + bounds.right) * GRID / 2.0 * scale,
        height / 2.0 - (bounds.top + bounds.bottom) * GRID / 2.0 * scale,
        scale,
    ]
}

// Window zoom fits continuously, outside the percentage zoom ladder.
#[wasm_bindgen]
pub fn sheet_fit_window(
    x: f64,
    y: f64,
    tx: f64,
    ty: f64,
    width: f64,
    height: f64,
) -> Option<Vec<f64>> {
    let across = (tx - x).abs() * GRID;
    let down = (ty - y).abs() * GRID;
    if across == 0.0 || down == 0.0 {
        return None;
    }
    let scale = fit_scale(width, across)
        .min(fit_scale(height, down))
        .max(FIT_FLOOR);
    Some(centered(
        width,
        height,
        Bounds::between(Point { x, y }, Point { x: tx, y: ty }),
        scale,
    ))
}

#[wasm_bindgen]
#[allow(
    clippy::suboptimal_flops,
    reason = "Preserve the half-pixel origin when fitting the printed page"
)]
pub fn sheet_fit_page(across: f64, down: f64, width: f64, height: Option<f64>) -> Vec<f64> {
    let horizontal = fit_scale(width, across);
    let scale = height
        .map_or(horizontal, |viewport| {
            horizontal.min(fit_scale(viewport, down))
        })
        .max(FIT_FLOOR);
    let left = width / 2.0 - across / 2.0 * scale;
    let top = height.map_or(MARGIN, |viewport| viewport / 2.0 - down / 2.0 * scale);
    vec![left, top, scale]
}

#[wasm_bindgen]
pub fn sheet_fit(query: &str, width: f64, height: f64) -> Result<Vec<f64>, JsError> {
    let objects: Extents = serde_json::from_str(query)?;
    let Some(area) = objects
        .entries()
        .map(|(_, bounds)| bounds)
        .reduce(Bounds::merge)
    else {
        return Ok(vec![48.0, 48.0, 1.0]);
    };
    let padded = Bounds {
        left: area.left - 6.0,
        top: area.top - 6.0,
        right: area.right + 6.0,
        bottom: area.bottom + 6.0,
    };
    let horizontal = width / ((padded.right - padded.left) * GRID);
    let vertical = height / ((padded.bottom - padded.top) * GRID);
    Ok(centered(
        width,
        height,
        padded,
        horizontal.min(vertical).clamp(MIN_ZOOM, 2.0),
    ))
}
