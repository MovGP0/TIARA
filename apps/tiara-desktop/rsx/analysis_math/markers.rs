//! Markers walk the projected polyline, rather than sampling by trace index.
#![allow(
    clippy::float_cmp,
    clippy::suboptimal_flops,
    reason = "The projected pixel grid is integral and interpolation must retain separate rounding before nearest-even conversion"
)]

use wasm_bindgen::prelude::*;

type Point = [f64; 2];
const LIMIT: usize = 4096;
const MAX_PIXEL: f64 = 2_147_483_647.0;

fn pixel(value: f64) -> f64 {
    value.clamp(-MAX_PIXEL, MAX_PIXEL).round_ties_even()
}

struct Viewport {
    left: f64,
    right: f64,
    top: f64,
    bottom: f64,
}

impl Viewport {
    fn interval(&self, vertices: &[Point], size: f64, count: f64) -> f64 {
        let mut min = self.right;
        let mut max = self.left;
        for &[x, y] in vertices {
            if x.is_finite() && y.is_finite() {
                min = min.min(x);
                max = max.max(x);
            }
        }
        let span = self.right.min(pixel(max)) - self.left.max(pixel(min));
        ((span - size - 2.0) / count).trunc()
    }

    // Restrict both axes before iterating so nearly vertical edges far above or
    // below the viewport cannot cause millions of invisible crossings.
    fn crossings(
        &self,
        output: &mut Vec<f64>,
        anchor: f64,
        stride: f64,
        steps: f64,
        [x0, y0]: Point,
        [x1, y1]: Point,
    ) {
        if y0.max(y1) < self.top - 1.0 || y0.min(y1) > self.bottom + 1.0 {
            return;
        }
        let mut low = self.left - 1.0;
        let mut high = self.right + 1.0;
        if y1 != y0 {
            let slope = (x1 - x0) / (y1 - y0);
            let start = x0 + (self.top - 1.5 - y0) * slope;
            let end = x0 + (self.bottom + 1.5 - y0) * slope;
            low = low.max(start.min(end).floor());
            high = high.min(start.max(end).ceil());
        }
        if low > high {
            return;
        }
        let (entry, exit) = if stride > 0.0 {
            (low, high)
        } else {
            (high, low)
        };
        let mut index = ((entry - anchor) / stride).ceil().max(1.0);
        let last = ((exit - anchor) / stride).floor().min(steps);
        while output.len() <= 2 * LIMIT {
            if index > last {
                break;
            }
            let x = anchor + stride * index;
            let y = pixel((x - x0) * (y1 - y0) / (x1 - x0) + y0);
            // Accept axial neighbours, but exclude diagonal corners.
            let tolerance = if x >= self.left && x <= self.right {
                1.0
            } else {
                0.0
            };
            if y >= self.top - tolerance && y <= self.bottom + tolerance {
                output.extend([x, y]);
            }
            index += 1.0;
        }
    }

    fn trace(&self, points: &[Point], step: f64, output: &mut Vec<f64>) {
        let mut previous = None;
        let mut anchor = 0.0;
        let mut direction = 0.0;
        for &[source_x, source_y] in points {
            if !(source_x.is_finite() && source_y.is_finite()) {
                previous = None;
                continue;
            }
            let point = [pixel(source_x), pixel(source_y)];
            let x = point[0];
            let Some(start) = previous.replace(point) else {
                anchor = x;
                direction = 0.0;
                continue;
            };
            if x == start[0] || x == anchor {
                continue;
            }
            let next = (x - anchor).signum();
            // The first crossing after a reversal revisits the previous mark.
            if direction != 0.0 && next != direction {
                anchor += direction * step;
            }
            direction = next;
            let steps = ((x - anchor).abs() / step).floor();
            if steps > 0.0 {
                let stride = direction * step;
                self.crossings(output, anchor, stride, steps, start, point);
                if output.len() > LIMIT * 2 {
                    return;
                }
                anchor += steps * stride;
            }
        }
    }
}

/// Packed XY input uses nonfinite pairs as segment boundaries. The output
/// starts with the radius followed by bounded, interleaved SVG coordinates.
#[wasm_bindgen]
pub fn result_marker_geometry(
    coordinates: &[f64],
    marker: f64,
    count: f64,
    size: f64,
    viewport: &[f64],
) -> Vec<f64> {
    let &[left, top, width, height] = viewport else {
        return vec![0.0];
    };
    if ![marker, count, size]
        .into_iter()
        .all(|n| n.fract() == 0.0 && n > 0.0 && n <= MAX_PIXEL)
        || marker > 6.0
        || !viewport.iter().all(|v| v.is_finite())
        || width <= 0.0
        || height <= 0.0
    {
        return vec![0.0];
    }
    let area = Viewport {
        left,
        top,
        right: left + width,
        bottom: top + height,
    };
    let vertices = coordinates.as_chunks::<2>().0;
    let step = area.interval(vertices, size, count);
    if step < 1.0 {
        return vec![0.0];
    }
    let diameter = 2.0_f64
        .max(pixel(width / 400.0 * size))
        .max(pixel(height / 250.0 * size));
    let mut output = vec![(diameter / 2.0).floor()];
    area.trace(vertices, step, &mut output);
    output
}
