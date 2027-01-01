//! Triangulate convex copper outlines in local Y-up coordinates.
use super::{Point, Vector};
use serde::Deserialize;
use std::f64::consts::{PI, TAU};

#[derive(Deserialize)]
pub(super) struct Pad {
    pub number: String,
    pub kind: String,
    pub layers: Vec<String>,
    shape: String,
    position_mm: [Option<f64>; 2],
    angle: Option<f64>,
    size_mm: [Option<f64>; 2],
    #[serde(default = "zero_offset")]
    offset_mm: [Option<f64>; 2],
    pub drill_mm: Option<[Option<f64>; 2]>,
    corner_radius_mm: Option<f64>,
    #[serde(default)]
    has_shape_overrides: bool,
}

const fn zero_offset() -> [Option<f64>; 2] {
    [Some(0.0); 2]
}

#[derive(Default, serde::Serialize)]
pub(super) struct Land {
    pub positions: Vec<Vector>,
    pub triangles: Vec<[usize; 3]>,
}

fn dimensions(pair: [Option<f64>; 2]) -> Result<Point, String> {
    match pair {
        [Some(width), Some(height)] if width > 0.0 && height > 0.0 => Ok([width, height]),
        _ => Err("Invalid dimensions.".into()),
    }
}

impl Pad {
    #[allow(
        clippy::float_cmp,
        reason = "A concentric circular drill requires exact nominal dimensions."
    )]
    pub(super) fn missing_ring(&self) -> bool {
        self.kind == "thru_hole"
            && self.shape == "circle"
            && self.size_mm[0] == self.size_mm[1]
            && self
                .drill_mm
                .is_some_and(|[x, y]| x == y && x >= self.size_mm[0])
            && self.offset_mm == zero_offset()
    }

    #[allow(
        clippy::float_cmp,
        reason = "A circle requires equal nominal dimensions."
    )]
    fn radius(&self, size: Point) -> Result<f64, String> {
        let limit = size[0].min(size[1]) / 2.0;
        match self.shape.as_str() {
            "rect" => Some(0.0),
            "oval" => Some(limit),
            "circle" if size[0] == size[1] => Some(limit),
            "roundrect" => self.corner_radius_mm.filter(|r| (0.0..=limit).contains(r)),
            _ => None,
        }
        .ok_or_else(|| format!("Unsupported pad outline ({}).", self.shape))
    }

    pub(super) fn append(&self, target: &mut Land, guide: bool) -> Result<usize, String> {
        if self.has_shape_overrides && !guide {
            return Err("The copper outline is unverified.".into());
        }
        let size = dimensions(self.size_mm)?;
        let drill = self.drill_mm.map(dimensions).transpose()?;
        let ([Some(cx), Some(cy)], Some(angle), [Some(dx), Some(dy)]) =
            (self.position_mm, self.angle, self.offset_mm)
        else {
            return Err("Invalid dimensions.".into());
        };
        let outer = if guide {
            // Mark only the bore. The thin line is not a copper ring.
            let [w, h] = drill.ok_or("Missing mechanical drill.")?;
            outline([w + 0.12, h + 0.12], w.min(h) / 2.0 + 0.06, [0.0; 2])
        } else {
            outline(size, self.radius(size)?, [dx, dy])
        };
        let (sin, cos) = (angle % 360.0).to_radians().sin_cos();
        let position = |[x, y]: Point| {
            [
                y.mul_add(-sin, x.mul_add(cos, cx)),
                y.mul_add(cos, x.mul_add(sin, -cy)),
                0.0,
            ]
        };
        let base = target.positions.len();
        if let Some([w, h]) = drill {
            let inner = outline([w, h], w.min(h) / 2.0, [0.0; 2]);
            // Finish validating the entire ring before modifying the shared surface.
            let vertices = ring(&outer, &inner)?;
            for i in (0..vertices.len()).step_by(2) {
                let a = base + i;
                let b = base + (i + 2) % vertices.len();
                target.triangles.extend([[a, b, b + 1], [a, b + 1, a + 1]]);
            }
            target.positions.extend(vertices.into_iter().map(position));
        } else {
            target
                .triangles
                .extend((2..outer.len()).map(|i| [base, base + i - 1, base + i]));
            target.positions.extend(outer.into_iter().map(position));
        }
        Ok(target.positions.len() - base)
    }
}

fn outline([w, h]: Point, radius: f64, [dx, dy]: Point) -> Vec<Point> {
    let x = w / 2.0 - radius;
    let y = h / 2.0 - radius;
    let mut points = Vec::with_capacity(36);
    for corner in 0..4 {
        let cx = dx + if corner == 0 || corner == 3 { x } else { -x };
        let cy = -dy + if corner < 2 { y } else { -y };
        if radius == 0.0 {
            points.push([cx, cy]);
            continue;
        }
        for step in 0..=8 {
            // Coincident arc ends on circles and slots share one vertex.
            let gap = if corner % 2 == 0 { x } else { y };
            if step == 8 && gap == 0.0 {
                continue;
            }
            let (sin, cos) = (f64::from(8 * corner + step) * PI / 16.0).sin_cos();
            points.push([radius.mul_add(cos, cx), radius.mul_add(sin, cy)]);
        }
    }
    points
}

struct Side {
    delta: Point,
    distance: f64,
}

fn cross([ax, ay]: Point, [bx, by]: Point) -> f64 {
    ax.mul_add(by, -ay * bx)
}

fn sides(points: &[Point]) -> Result<Vec<Side>, String> {
    points
        .iter()
        .zip(points.iter().cycle().skip(1))
        .map(|(&a, &b)| {
            let distance = cross(a, b);
            if distance <= 0.0 {
                return Err("Drill centre lies outside the land.".into());
            }
            Ok(Side {
                delta: [b[0] - a[0], b[1] - a[1]],
                distance,
            })
        })
        .collect()
}

fn radial(edges: &[Side], ray: Point) -> f64 {
    edges
        .iter()
        .filter_map(|side| {
            let rate = cross(ray, side.delta);
            (rate > 0.0).then_some(side.distance / rate)
        })
        .fold(f64::INFINITY, f64::min)
}

// Both contours enclose the drill centre. A ray through every corner preserves
// straight edges even for offset lands with a different drill shape.
fn ring(outer: &[Point], inner: &[Point]) -> Result<Vec<Point>, String> {
    const EPSILON: f64 = 1e-10;
    let edge = sides(outer)?;
    let opening = sides(inner)?;
    let mut angles: Vec<_> = outer
        .iter()
        .chain(inner)
        .map(|[x, y]| (y.atan2(*x) + TAU) % TAU)
        .collect();
    angles.sort_unstable_by(f64::total_cmp);
    let mut points = Vec::with_capacity(2 * angles.len());
    for (index, &angle) in angles.iter().enumerate() {
        if (index > 0 && angle - angles[index - 1] <= EPSILON) || angle - angles[0] >= TAU - EPSILON
        {
            continue;
        }
        let (sin, cos) = angle.sin_cos();
        let radius = radial(&edge, [cos, sin]);
        let drill = radial(&opening, [cos, sin]);
        if !radius.is_finite() || !drill.is_finite() || radius <= drill + EPSILON {
            return Err("Drill meets the land boundary.".into());
        }
        for distance in [radius, drill] {
            points.push([distance * cos, distance * sin]);
        }
    }
    Ok(points)
}
