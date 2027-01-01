//! Axis-aligned run extraction. Mask component boxes on a private copy,
//! but check junction dots against the unmodified scan.
use super::{
    Bounds,
    associate::{Point, Wire},
};
use serde::Deserialize;
use wasm_bindgen::prelude::*;

#[derive(Deserialize)]
struct Body {
    a: Point,
    b: Point,
    #[serde(rename = "box")]
    bounds: Bounds,
}

#[derive(Clone, Copy)]
enum Axis {
    Horizontal,
    Vertical,
}

impl Axis {
    const fn pair(self, point: Point) -> (usize, usize) {
        match self {
            Self::Horizontal => (point.x, point.y),
            Self::Vertical => (point.y, point.x),
        }
    }

    const fn point(self, along: usize, across: usize) -> Point {
        match self {
            Self::Horizontal => Point {
                x: along,
                y: across,
            },
            Self::Vertical => Point {
                x: across,
                y: along,
            },
        }
    }
}

struct Stripe {
    first: usize,
    last: usize,
    start: usize,
    end: usize,
}

struct Line {
    start: usize,
    end: usize,
    center: usize,
    cuts: Vec<usize>,
}

impl Line {
    fn snap(&mut self, axis: Axis, pins: &[Point], stroke: usize) {
        for endpoint in [&mut self.start, &mut self.end] {
            if let Some((along, across)) = pins
                .iter()
                .map(|&pin| axis.pair(pin))
                .filter(|&(along, across)| {
                    across.abs_diff(self.center) <= stroke.div_ceil(2)
                        && along.abs_diff(*endpoint) <= stroke + 2
                })
                .min_by_key(|&(along, _)| along.abs_diff(*endpoint))
            {
                *endpoint = along;
                self.center = across;
            }
        }
    }

    const fn spans(&self, value: usize, radius: usize) -> bool {
        value >= self.start.saturating_sub(radius) && value <= self.end.saturating_add(radius)
    }

    const fn trim(&mut self, value: usize, radius: usize) -> bool {
        if value.abs_diff(self.start) <= radius {
            self.start = value;
        } else if value.abs_diff(self.end) <= radius {
            self.end = value;
        } else {
            return false;
        }
        true
    }

    fn emit(mut self, axis: Axis, output: &mut Vec<Wire>) {
        self.cuts.extend([self.start, self.end]);
        self.cuts.sort_unstable();
        self.cuts.dedup();
        output.extend(self.cuts.array_windows::<2>().map(|&[start, end]| Wire {
            a: axis.point(start, self.center),
            b: axis.point(end, self.center),
        }));
    }
}

struct Raster<'a> {
    width: usize,
    height: usize,
    stroke: usize,
    ink: &'a [u8],
}

impl Raster<'_> {
    fn lines(&self, axis: Axis, mask: &[u8], pins: &[Point]) -> Result<Vec<Line>, JsError> {
        let (length, depth) = axis.pair(Point {
            x: self.width,
            y: self.height,
        });
        let minimum = 12.max(6 * self.stroke);
        let tolerance = 2 * self.stroke;
        let mut stripes = Vec::<Stripe>::new();
        let mut previous = Vec::<usize>::new();
        let mut row = Vec::new();
        for across in 0..depth {
            let mut start = 0;
            row.clear();
            for along in 0..=length {
                let Point { x, y } = axis.point(along, across);
                if along < length && mask[y * self.width + x] != 0 {
                    continue;
                }
                if along - start >= minimum {
                    let end = along - 1;
                    if let Some(&index) = previous.iter().find(|&&i| {
                        let above = &stripes[i];
                        above.start.abs_diff(start) <= tolerance
                            && above.end.abs_diff(end) <= tolerance
                    }) {
                        stripes[index].last = across;
                        row.push(index);
                    } else {
                        if stripes.len() >= 2048 {
                            return Err(JsError::new(
                                "Too many lines. Crop to a smaller, clearer circuit.",
                            ));
                        }
                        row.push(stripes.len());
                        stripes.push(Stripe {
                            first: across,
                            last: across,
                            start,
                            end,
                        });
                    }
                }
                start = along + 1;
            }
            std::mem::swap(&mut previous, &mut row);
        }
        Ok(stripes
            .into_iter()
            .filter(|s| s.last - s.first < tolerance)
            .map(|s| {
                let mut line = Line {
                    start: s.start,
                    end: s.end,
                    center: (s.first + s.last).div_ceil(2),
                    cuts: Vec::new(),
                };
                line.snap(axis, pins, self.stroke);
                line
            })
            .collect())
    }

    // Ordinary intersections leave white pixels in at least one quadrant.
    fn dotted(&self, x: usize, y: usize) -> bool {
        let d = self.stroke / 2 + 1;
        x >= d
            && y >= d
            && x + d < self.width
            && y + d < self.height
            && [x - d, x + d].into_iter().all(|i| {
                [y - d, y + d]
                    .into_iter()
                    .all(|j| self.ink[j * self.width + i] != 0)
            })
    }

    fn join(&self, horizontal: &mut [Line], vertical: &mut [Line]) {
        let radius = self.stroke.div_ceil(2).max(1);
        for h in horizontal {
            for v in &mut *vertical {
                let (x, y) = (v.center, h.center);
                if !h.spans(x, radius) || !v.spans(y, radius) {
                    continue;
                }
                let dot = self.dotted(x, y);
                let cap = if dot { self.stroke * 2 } else { radius };
                // Both lines must be trimmed, even when the first ends here.
                let h_end = h.trim(x, cap);
                let v_end = v.trim(y, cap);
                if dot || h_end || v_end {
                    h.cuts.push(x);
                    v.cuts.push(y);
                }
            }
        }
    }
}

pub(super) fn detect(
    width: usize,
    height: usize,
    stroke: usize,
    ink: &[u8],
    symbols: impl Iterator<Item = (Bounds, Point, Point)>,
) -> Result<Vec<Wire>, JsError> {
    if width == 0
        || height == 0
        || width.checked_mul(height) != Some(ink.len())
        || stroke > usize::MAX / 6
    {
        return Err(JsError::new("Invalid image dimensions."));
    }
    let raster = Raster {
        width,
        height,
        stroke,
        ink,
    };
    let mut mask = ink.to_vec();
    let mut pins = Vec::new();
    for (bounds, a, b) in symbols {
        pins.extend([a, b]);
        let right = width.min(bounds.right.saturating_add(1));
        if bounds.left >= right {
            continue;
        }
        for y in bounds.top..=bounds.bottom.min(height - 1) {
            mask[y * width + bounds.left..y * width + right].fill(0);
        }
    }
    let mut horizontal = raster.lines(Axis::Horizontal, &mask, &pins)?;
    let mut vertical = raster.lines(Axis::Vertical, &mask, &pins)?;
    if horizontal.len() + vertical.len() > 512 {
        return Err(JsError::new(
            "Crop to a circuit with fewer than 512 wire segments.",
        ));
    }
    raster.join(&mut horizontal, &mut vertical);
    let mut wires = Vec::new();
    for (axis, lines) in [(Axis::Horizontal, horizontal), (Axis::Vertical, vertical)] {
        for line in lines {
            line.emit(axis, &mut wires);
            if wires.len() > 512 {
                return Err(JsError::new(
                    "Too many junctions. Crop to a smaller circuit.",
                ));
            }
        }
    }
    Ok(wires)
}

#[wasm_bindgen]
pub fn detect_image_wires(
    width: usize,
    height: usize,
    stroke: usize,
    ink: &[u8],
    symbols: &str,
) -> Result<String, JsError> {
    let bodies: Vec<Body> = serde_json::from_str(symbols)?;
    let wires = detect(
        width,
        height,
        stroke,
        ink,
        bodies.into_iter().map(|b| (b.bounds, b.a, b.b)),
    )?;
    Ok(serde_json::to_string(&wires)?)
}
