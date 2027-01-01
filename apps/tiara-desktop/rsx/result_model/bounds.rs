use super::{Axes, Axis, Scale};
use crate::plot_math::round_limits;
use js_sys::{Array, Float64Array};
use serde::Deserialize;
use wasm_bindgen::{
    JsCast,
    prelude::{JsError, wasm_bindgen},
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BoundsQuery {
    axes: Axes,
    adjust: Option<[bool; 2]>,
    #[serde(default)]
    harmonic_stems: bool,
    #[serde(default)]
    smith: bool,
}

struct Span {
    low: f64,
    high: f64,
}

impl Span {
    const fn new() -> Self {
        Self {
            low: f64::INFINITY,
            high: f64::NEG_INFINITY,
        }
    }

    const fn include(&mut self, value: f64) {
        if value.is_finite() {
            self.low = self.low.min(value);
            self.high = self.high.max(value);
        }
    }

    #[allow(clippy::float_cmp, reason = "Pad only a single exact coordinate")]
    fn pad(&mut self, scale: Scale, minimum: f64) -> bool {
        if self.low == self.high {
            let pad = if scale == Scale::Logarithmic {
                0.5
            } else {
                (self.low.abs() * 0.05).max(minimum)
            };
            self.low -= pad;
            self.high += pad;
        }
        (self.high - self.low).is_finite()
    }

    fn apply_axis(&mut self, axis: &Axis, limits: &[f64], expand: bool, adjust: bool) {
        if axis.manual_scale {
            let low = axis.scale.forward(limits[0]);
            let high = axis.scale.forward(limits[1]);
            self.low = if expand { low.min(self.low) } else { low };
            self.high = if expand { high.max(self.high) } else { high };
        } else if adjust {
            [self.low, self.high] = axis.round(self.low, self.high);
        }
    }
}

impl Axis {
    fn round(&self, low: f64, high: f64) -> [f64; 2] {
        round_limits(low, high, self.divisions, self.scale == Scale::Logarithmic)
    }
}

/// Each trace carries its horizontal displacement and the two limits reached
/// by earlier alignments. Invalid limits are ignored like unplottable samples.
#[wasm_bindgen]
pub fn result_bounds(
    input: &str,
    traces: &Array,
    shifts: &[f64],
    limits: &[f64],
) -> Result<Vec<f64>, JsError> {
    let BoundsQuery {
        axes,
        adjust,
        harmonic_stems,
        smith,
    } = serde_json::from_str(input)?;
    let mut x = Span::new();
    let mut y = Span::new();
    let mut shifted = false;
    for (trace, bounds) in traces.iter().zip(shifts.as_chunks::<3>().0) {
        let shift = bounds[0];
        shifted |= shift != 0.0;
        x.include(axes.x.scale.forward(bounds[1]));
        x.include(axes.x.scale.forward(bounds[2]));
        let points = trace.unchecked_into::<Float64Array>().to_vec();
        for pair in points.as_chunks::<2>().0 {
            let Some([px, py]) = axes.project(pair) else {
                continue;
            };
            if shift != 0.0 {
                x.include(axes.x.scale.forward(pair[0] - shift));
            }
            x.include(px);
            y.include(py);
        }
    }
    if !(y.high - y.low).is_finite() {
        return Ok(Vec::new());
    }
    if harmonic_stems && axes.y.scale == Scale::Linear {
        y.include(0.0);
    }
    if !x.pad(axes.x.scale, 0.5) || !y.pad(axes.y.scale, 1e-9) {
        return Ok(Vec::new());
    }
    if smith {
        let radius = 1.12
            * 1.0_f64
                .max(x.low.abs())
                .max(x.high.abs())
                .max(y.low.abs())
                .max(y.high.abs());
        let width = radius * 740.0 / 310.0;
        x = Span {
            low: -width,
            high: width,
        };
        y = Span {
            low: -radius,
            high: radius,
        };
    }
    if let Some([adjust_x, adjust_y]) = adjust {
        x.apply_axis(&axes.x, limits, shifted, adjust_x);
        y.apply_axis(&axes.y, &limits[2..], false, adjust_y);
    }
    Ok(vec![x.low, x.high, y.low, y.high])
}

#[derive(Deserialize)]
struct ZoomQuery {
    axes: Axes,
    adjust: [bool; 2],
}

/// Expand by one quarter of the displayed span on each side. Logarithmic
/// limits are already in decades. Round only axes that changed.
#[wasm_bindgen]
pub fn result_zoom_out(input: &str, range: &[f64], data: &[f64]) -> Result<Vec<f64>, JsError> {
    let ZoomQuery { axes, adjust } = serde_json::from_str(input)?;
    let mut result = range.to_vec();
    for (offset, axis, round) in [(0, axes.x, adjust[0]), (2, axes.y, adjust[1])] {
        let low = range[offset];
        let high = range[offset + 1];
        let min = data[offset];
        let max = data[offset + 1];
        if low <= min && high >= max {
            continue;
        }
        let step = (high - low) / 4.0;
        let mut lower = min.max(low - step);
        let mut upper = max.min(high + step);
        // The entire manual window may lie beyond the available data.
        if lower >= upper {
            [lower, upper] = [min, max];
        }
        if round {
            [lower, upper] = axis.round(lower, upper);
        }
        result[offset] = lower;
        result[offset + 1] = upper;
    }
    if result == range {
        result.clear();
    }
    Ok(result)
}

#[wasm_bindgen]
#[allow(
    clippy::suboptimal_flops,
    reason = "Preserve the order of browser arithmetic"
)]
pub fn result_scroll(range: &[f64], data: &[f64], direction: f64) -> Vec<f64> {
    let width = range[1] - range[0];
    if width >= data[1] - data[0] {
        return Vec::new();
    }
    let low = data[0].max((data[1] - width).min(range[0] + direction * width / 10.0));
    vec![low, low + width, range[2], range[3]]
}
