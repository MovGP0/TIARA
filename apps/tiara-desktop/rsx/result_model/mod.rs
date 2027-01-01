//! Numeric plot operations consume packed XY pairs. A NaN in the X slot
//! preserves a gap's sample index for cursor navigation.
mod arrangement;
mod bounds;

use js_sys::{Array, Float64Array};
use serde::Deserialize;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::{JsError, wasm_bindgen};

#[derive(Deserialize, PartialEq, Eq, Clone, Copy)]
#[serde(rename_all = "camelCase")]
enum Scale {
    Linear,
    Logarithmic,
    Decibels,
}

impl Scale {
    fn forward(self, value: f64) -> f64 {
        crate::plot_math::plot_forward(value, self == Self::Logarithmic)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Axis {
    scale: Scale,
    manual_scale: bool,
    divisions: f64,
}

#[derive(Deserialize)]
struct Axes {
    x: Axis,
    y: Axis,
}

impl Axes {
    fn project(&self, pair: &[f64]) -> Option<[f64; 2]> {
        let x = self.x.scale.forward(pair[0]);
        let y = self.y.scale.forward(pair[1]);
        (x.is_finite() && y.is_finite()).then_some([x, y])
    }
}

/// Keep the full set of samples including gaps and coincident transitions.
#[wasm_bindgen]
pub fn result_shift(points: &mut [f64], shift: f64) {
    for pair in points.as_chunks_mut::<2>().0 {
        let x = pair[0] + shift;
        pair[0] = if x.is_finite() { x } else { f64::NAN };
    }
}

#[wasm_bindgen]
#[allow(
    clippy::float_cmp,
    reason = "An unchanged trace must keep object identity"
)]
pub fn result_alignment(
    points: &[f64],
    before: f64,
    target: f64,
    start: f64,
    logarithmic: bool,
    limits: &[f64],
) -> Result<Vec<f64>, JsError> {
    let shift = before + (target - start);
    if shift == before {
        return Ok(Vec::new());
    }
    let mut low = limits.first().copied().unwrap_or(f64::INFINITY);
    let mut high = limits.get(1).copied().unwrap_or(f64::NEG_INFINITY);
    for pair in points.as_chunks::<2>().0 {
        if pair[0].is_nan() {
            continue;
        }
        let x = pair[0] + shift;
        if !x.is_finite() || (logarithmic && x <= 0.0) {
            return Err(JsError::new(
                "Cannot align this curve outside its X axis range.",
            ));
        }
        low = low.min(pair[0] + before).min(x);
        high = high.max(pair[0] + before).max(x);
    }
    if !(high - low).is_finite() {
        return Err(JsError::new(
            "The shifted curve exceeds the supported range.",
        ));
    }
    Ok(vec![shift, low, high])
}

#[derive(Deserialize)]
enum Direction {
    #[serde(rename = "ArrowLeft")]
    Left,
    #[serde(rename = "ArrowRight")]
    Right,
    #[serde(rename = "ArrowUp")]
    Up,
    #[serde(other)]
    #[serde(rename = "ArrowDown")]
    Down,
}

#[derive(Deserialize)]
struct NavigationQuery {
    axes: Axes,
    key: Direction,
    curve: u32,
    sample: usize,
}

fn seek(origin: usize, length: usize, backwards: bool) -> impl Iterator<Item = usize> {
    std::iter::successors(Some(origin), move |index| {
        if backwards {
            index.checked_sub(1)
        } else {
            index.checked_add(1)
        }
    })
    .skip(1)
    .take_while(move |index| *index < length)
}

#[wasm_bindgen]
pub fn result_navigate(input: &str, traces: &Array) -> Result<Vec<u32>, JsError> {
    let NavigationQuery {
        axes,
        key,
        curve,
        sample,
    } = serde_json::from_str(input)?;
    let backwards = matches!(key, Direction::Left | Direction::Up);
    let valid = |point: &[f64]| axes.project(point).is_some();
    let current = curve as usize;
    if matches!(key, Direction::Left | Direction::Right) {
        let points = traces.get(curve).unchecked_into::<Float64Array>().to_vec();
        if let Some(next) =
            seek(sample, points.len() / 2, backwards).find(|&index| valid(&points[index * 2..]))
        {
            return Ok(vec![curve, u32::try_from(next)?]);
        }
    } else {
        for index in seek(current, traces.length() as usize, backwards) {
            let next = u32::try_from(index)?;
            let trace = traces.get(next);
            if trace.is_null() {
                continue;
            }
            let points = trace.unchecked_into::<Float64Array>().to_vec();
            if sample < points.len() / 2 && valid(&points[sample * 2..]) {
                return Ok(vec![next, u32::try_from(sample)?]);
            }
            if let Some(first) = points
                .as_chunks::<2>()
                .0
                .iter()
                .position(|pair| valid(pair))
            {
                return Ok(vec![next, u32::try_from(first)?]);
            }
        }
    }
    Ok(Vec::new())
}

#[wasm_bindgen]
pub fn result_validate(input: &str, traces: &Array, range: &[f64]) -> Result<(), JsError> {
    let axes: Axes = serde_json::from_str(input)?;
    for trace in traces.iter() {
        let points = trace.unchecked_into::<Float64Array>().to_vec();
        for [x, y] in points
            .as_chunks::<2>()
            .0
            .iter()
            .filter_map(|pair| axes.project(pair))
        {
            let px = (x - range[0]) / (range[1] - range[0]) * 880.0;
            let py = (y - range[2]) / (range[3] - range[2]) * 400.0;
            if !px.is_finite() || !py.is_finite() {
                return Err(JsError::new(
                    "The axis range exceeds supported plot coordinates. Use wider limits.",
                ));
            }
        }
    }
    Ok(())
}
