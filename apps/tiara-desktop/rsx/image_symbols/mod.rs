//! Axis-aligned component recognition on an immutable, row-major ink mask.
mod enclosed;
mod parallel;
mod zigzag;

use serde::Serialize;
use wasm_bindgen::prelude::*;

#[derive(Clone, Copy, Serialize)]
struct Point {
    x: i32,
    y: i32,
}

#[derive(Clone, Copy, Serialize)]
struct Bounds {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl Bounds {
    const fn new(start: Point, end: Point) -> Self {
        Self {
            left: start.x,
            top: start.y,
            right: end.x,
            bottom: end.y,
        }
    }

    const fn width(self) -> i32 {
        self.right - self.left + 1
    }

    const fn height(self) -> i32 {
        self.bottom - self.top + 1
    }

    const fn center_x(self) -> i32 {
        mid(self.left, self.right)
    }

    const fn center_y(self) -> i32 {
        mid(self.top, self.bottom)
    }
}

#[derive(Serialize)]
enum Kind {
    #[serde(rename = "R")]
    Resistor,
    #[serde(rename = "V")]
    VoltageSource,
    #[serde(rename = "GND")]
    Ground,
    #[serde(rename = "C")]
    Capacitor,
}

#[derive(Serialize)]
struct Detection {
    kind: Kind,
    a: Point,
    b: Point,
    #[serde(rename = "box")]
    bounds: Bounds,
    score: f64,
}

// Math.round breaks ties towards positive infinity, even for negative offsets.
const fn mid(left: i32, right: i32) -> i32 {
    (left + right + 1).div_euclid(2)
}

// Pixel distances are bounded by the dimensions of the scan.
#[allow(clippy::cast_possible_truncation)]
const fn pixels(distance: f64) -> i32 {
    distance.round() as i32
}

struct Raster<'a> {
    ink: &'a [u8],
    width: i32,
    height: i32,
    stroke: i32,
}

// The leads follow v. Plates and bars run along u.
struct Frame<'a> {
    raster: &'a Raster<'a>,
    vertical: bool,
    size: i32,
    depth: i32,
}

impl Frame<'_> {
    const fn point(&self, u: i32, v: i32) -> Point {
        if self.vertical {
            Point { x: u, y: v }
        } else {
            Point { x: v, y: u }
        }
    }

    fn ink(&self, u: i32, v: i32) -> bool {
        if !(0..self.size).contains(&u) || !(0..self.depth).contains(&v) {
            return false;
        }
        let Point { x, y } = self.point(u, v);
        let index = usize::try_from(y * self.raster.width + x).unwrap_or_default();
        self.raster.ink[index] != 0
    }

    fn lead(&self, u: i32, v: i32, direction: i32, breadth: i32) -> bool {
        let stroke = self.raster.stroke;
        let length = (stroke + 2).max((breadth + 2) / 5);
        let radius = (stroke / 2).max(1);
        for distance in 1..=length {
            let row = v + direction * distance;
            if !self.ink(u, row) && !self.ink(u - radius, row) && !self.ink(u + radius, row) {
                return false;
            }
        }
        // Reject continuations of a thick body, including text strokes.
        let side = (stroke + 1).max((breadth + 2) / 4);
        let row = v + direction * length;
        !self.ink(u - side, row) && !self.ink(u + side, row)
    }

    fn lines(&self, along: &Self, found: &mut Vec<Detection>) {
        let minimum = 6.max(4 * self.raster.stroke);
        for v in 0..self.depth {
            let mut u = 0;
            while u < self.size {
                if !self.ink(u, v) {
                    u += 1;
                    continue;
                }
                let start = u;
                while self.ink(u, v) {
                    u += 1;
                }
                if u - start >= minimum {
                    found.extend(self.parallel(start, u - 1, v));
                    found.extend(along.zigzag(v, u - 1));
                }
            }
        }
    }
}

/// Recognize schematic symbols without altering the input pixels.
///
/// # Errors
/// Returns an error if the detections cannot be encoded as JSON.
#[wasm_bindgen]
pub fn detect_image_symbols(
    width: i32,
    height: i32,
    stroke: f64,
    ink: &[u8],
) -> Result<String, JsError> {
    if width <= 0
        || height <= 0
        || width
            .checked_mul(height)
            .and_then(|n| usize::try_from(n).ok())
            != Some(ink.len())
    {
        return Ok("[]".into());
    }
    let raster = Raster {
        width,
        height,
        ink,
        stroke: pixels(stroke).clamp(1, width.max(height)),
    };
    let vertical = Frame {
        raster: &raster,
        vertical: true,
        size: width,
        depth: height,
    };
    let horizontal = Frame {
        raster: &raster,
        vertical: false,
        size: height,
        depth: width,
    };
    let mut found = Vec::new();
    raster.cavities(|hole, area| {
        found.extend(vertical.enclosed(hole, area));
        found.extend(horizontal.enclosed(hole, area));
    });
    vertical.lines(&horizontal, &mut found);
    horizontal.lines(&vertical, &mut found);
    found.sort_by_key(|item| (item.bounds.top, item.bounds.left));
    Ok(serde_json::to_string(&found)?)
}
