use super::{Bounds, Point};
use js_sys::Math;
use serde::{Deserialize, Serialize};
use std::f64::consts::SQRT_2;
use std::fmt::Write;
use wasm_bindgen::prelude::*;

#[derive(Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
pub(super) enum Kind {
    Line,
    ArrowLinear,
    ArrowRoundedCorner,
    ArrowCircular,
    Polygon,
    Rectangle,
    Ellipse,
    Arc,
}

#[derive(Deserialize)]
pub(super) struct Shape {
    pub kind: Kind,
    pub from: Point,
    pub to: Point,
    pub points: Option<Vec<Point>>,
}

#[derive(Serialize)]
pub(super) struct GeometryResponse {
    pub path: String,
    bounds: Bounds,
}

const fn pixels(point: Point, grid: f64) -> Point {
    Point {
        x: point.x * grid,
        y: point.y * grid,
    }
}

fn polygon(points: &[Point], area: Bounds, grid: f64) -> String {
    if points.is_empty() {
        // Legacy triangular polygons store only the bounding rectangle.
        let Bounds {
            left,
            top,
            right,
            bottom,
        } = area;
        let middle = left.midpoint(right);
        return format!("M{middle} {top} L{right} {bottom} L{left} {bottom} Z");
    }
    let mut path = String::new();
    for (index, point) in points.iter().enumerate() {
        let Point { x, y } = pixels(*point, grid);
        let mode = if index == 0 { "M" } else { " L" };
        let _ = write!(path, "{mode}{x} {y}");
    }
    path.push_str(" Z");
    path
}

struct Shaft {
    start: Point,
    end: Point,
    delta: Point,
    length: f64,
    sweep: u8,
}

impl Shaft {
    fn new(start: Point, end: Point) -> Self {
        let delta = end.offset(start);
        Self {
            start,
            end,
            delta,
            length: Math::hypot(delta.x, delta.y),
            sweep: u8::from(delta.x * delta.y > 0.0),
        }
    }

    fn rounded(&self, path: &mut String) -> Point {
        let Point { x, y } = self.end;
        let top = self.start.y;
        let radius = 24.0_f64.min(self.delta.x.abs()).min(self.delta.y.abs());
        let dx = radius.copysign(self.delta.x);
        let dy = radius.copysign(self.delta.y);
        let _ = write!(
            path,
            " L{} {top} A{radius} {radius} 0 0 {} {x} {} L{x} {y}",
            x - dx,
            self.sweep,
            top + dy
        );
        Point {
            x: 0.0,
            y: self.delta.y.signum(),
        }
    }

    fn circular(&self, path: &mut String, area: &mut Bounds) -> Point {
        let radius = self.length / SQRT_2;
        let Point { x, y } = self.end;
        let _ = write!(path, " A{radius} {radius} 0 0 1 {x} {y}");
        // Include cardinal extrema of the clockwise quarter-circle.
        let cx = (self.start.x + x - self.delta.y) / 2.0;
        let cy = (self.start.y + y + self.delta.x) / 2.0;
        if area.left >= cx {
            area.right = cx + radius;
        }
        if area.right <= cx {
            area.left = cx - radius;
        }
        if area.top >= cy {
            area.bottom = cy + radius;
        }
        if area.bottom <= cy {
            area.top = cy - radius;
        }
        let denominator = self.length * SQRT_2;
        Point {
            x: (self.delta.x - self.delta.y) / denominator,
            y: (self.delta.y + self.delta.x) / denominator,
        }
    }

    #[allow(
        clippy::suboptimal_flops,
        reason = "Keep both sides symmetric at browser rounding boundaries"
    )]
    fn head(&self, direction: Point, path: &mut String, area: &mut Bounds) {
        let size = self.length.min(8.0);
        let base = Point {
            x: self.end.x - direction.x * size,
            y: self.end.y - direction.y * size,
        };
        let half = Point {
            x: direction.y * size / 2.0,
            y: direction.x * size / 2.0,
        };
        let left = Point {
            x: base.x - half.x,
            y: base.y + half.y,
        };
        let right = Point {
            x: base.x + half.x,
            y: base.y - half.y,
        };
        *area = area.merge(Bounds::between(left, right));
        let _ = write!(
            path,
            " M{} {} L{} {} L{} {}",
            left.x, left.y, self.end.x, self.end.y, right.x, right.y
        );
    }

    fn append(&self, kind: Kind, path: &mut String, area: &mut Bounds) {
        let Point { x, y } = self.end;
        let direction = match kind {
            Kind::Arc => {
                let _ = write!(
                    path,
                    " A{} {} 0 0 {} {x} {y}",
                    self.delta.x.abs(),
                    self.delta.y.abs(),
                    self.sweep
                );
                return;
            }
            Kind::ArrowRoundedCorner if self.delta.x != 0.0 && self.delta.y != 0.0 => {
                self.rounded(path)
            }
            Kind::ArrowCircular if self.length > 0.0 => self.circular(path, area),
            Kind::ArrowLinear | Kind::ArrowRoundedCorner if self.length > 0.0 => {
                let _ = write!(path, " L{x} {y}");
                Point {
                    x: self.delta.x / self.length,
                    y: self.delta.y / self.length,
                }
            }
            _ => {
                let _ = write!(path, " L{x} {y}");
                return;
            }
        };
        self.head(direction, path, area);
    }
}

impl Shape {
    pub(super) fn geometry(&self, grid: f64) -> GeometryResponse {
        let start = pixels(self.from, grid);
        let end = pixels(self.to, grid);
        let mut area = Bounds::between(start, end);
        let path = if self.kind == Kind::Polygon {
            polygon(self.points.as_deref().unwrap_or_default(), area, grid)
        } else {
            let mut path = format!("M{} {}", start.x, start.y);
            Shaft::new(start, end).append(self.kind, &mut path, &mut area);
            path
        };
        GeometryResponse {
            path,
            bounds: area.units(grid),
        }
    }
}

#[wasm_bindgen]
pub fn sheet_shape_geometry(input: &str, grid: f64) -> Result<String, JsError> {
    let shape: Shape = serde_json::from_str(input)?;
    Ok(serde_json::to_string(&shape.geometry(grid))?)
}
