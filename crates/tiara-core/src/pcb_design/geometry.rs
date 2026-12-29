//! Every supported copper primitive is an oriented box expanded by a disk.
//! A capsule's core has zero height, a circle's has zero width as well.
use super::{EPS, Face, Land, Layout, Package, Point};

#[derive(Clone, Copy, Debug)]
pub(super) struct Bounds {
    pub min: Point,
    pub max: Point,
}

impl Bounds {
    pub const fn union(self, other: Self) -> Self {
        Self {
            min: [self.min[0].min(other.min[0]), self.min[1].min(other.min[1])],
            max: [self.max[0].max(other.max[0]), self.max[1].max(other.max[1])],
        }
    }

    pub fn near(self, other: Self, gap: f64) -> bool {
        (0..2).all(|axis| {
            self.max[axis] + gap >= other.min[axis] && other.max[axis] + gap >= self.min[axis]
        })
    }

    pub fn inside(self, layout: &Layout) -> bool {
        let clearance = layout.rules.clearance;
        self.min[0] >= clearance - EPS
            && self.min[1] >= clearance - EPS
            && self.max[0] <= layout.width - clearance + EPS
            && self.max[1] <= layout.height - clearance + EPS
    }

    pub fn size(self) -> Point {
        sub(self.max, self.min)
    }
}

fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}
fn dot(a: Point, b: Point) -> f64 {
    a[0].mul_add(b[0], a[1] * b[1])
}
pub(super) fn length(a: Point, b: Point) -> f64 {
    let v = sub(a, b);
    v[0].hypot(v[1])
}

pub(super) const fn center(origin: Point, turn: u16, local: Point) -> Point {
    let [x, y] = local;
    let [dx, dy] = match turn {
        90 => [-y, x],
        180 => [-x, -y],
        270 => [y, -x],
        _ => [x, y],
    };
    [origin[0] + dx, origin[1] + dy]
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Shape {
    pub bounds: Bounds,
    pub at: Point,
    axes: [Point; 2],
    half: Point,
    radius: f64,
}

impl Shape {
    fn new(at: Point, direction: Point, half: Point, radius: f64) -> Self {
        let axes = [direction, [-direction[1], direction[0]]];
        let span = |i: usize| {
            axes[0][i]
                .abs()
                .mul_add(half[0], axes[1][i].abs() * half[1])
                + radius
        };
        let size = [span(0), span(1)];
        Self {
            bounds: Bounds {
                min: sub(at, size),
                max: [at[0] + size[0], at[1] + size[1]],
            },
            at,
            axes,
            half,
            radius,
        }
    }

    pub fn land(origin: Point, rotation: u16, pad: &Land) -> Self {
        Self::contour(origin, rotation, pad, None)
    }

    pub fn contour(origin: Point, rotation: u16, pad: &Land, face: Option<&Face>) -> Self {
        let at = center(origin, rotation, pad.at);
        let [w, h] = face.map_or(pad.size, |f| f.size);
        let radius = match face.map_or(pad.shape.as_str(), |f| f.shape.as_str()) {
            "circle" | "oval" => w.min(h) * 0.5,
            _ => pad.radius.unwrap_or(0.0),
        };
        let angle = (pad.angle.rem_euclid(360.0) + f64::from(rotation)).to_radians();
        let (sin, cos) = angle.sin_cos();
        let at = face.map_or(at, |f| {
            let [x, y] = f.offset;
            [
                cos.mul_add(x, (-sin).mul_add(y, at[0])),
                sin.mul_add(x, cos.mul_add(y, at[1])),
            ]
        });
        Self::new(
            at,
            [cos, sin],
            [w.mul_add(0.5, -radius), h.mul_add(0.5, -radius)],
            radius,
        )
    }

    pub fn segment(start: Point, end: Point, width: f64) -> Self {
        let delta = sub(end, start);
        let span = length(start, end);
        let axis = if span > EPS {
            [delta[0] / span, delta[1] / span]
        } else {
            [1.0, 0.0]
        };
        Self::new(
            [start[0].midpoint(end[0]), start[1].midpoint(end[1])],
            axis,
            [span * 0.5, 0.0],
            width * 0.5,
        )
    }

    fn extent(self, axis: Point) -> f64 {
        dot(self.axes[0], axis)
            .abs()
            .mul_add(self.half[0], dot(self.axes[1], axis).abs() * self.half[1])
    }

    fn vertex_distance(self, other: Self) -> f64 {
        let mut nearest = f64::INFINITY;
        let delta = sub(self.at, other.at);
        for x in [-self.half[0], self.half[0]] {
            for y in [-self.half[1], self.half[1]] {
                let coord =
                    |i: usize| self.axes[0][i].mul_add(x, self.axes[1][i].mul_add(y, delta[i]));
                let point = [coord(0), coord(1)];
                let dx = (dot(point, other.axes[0]).abs() - other.half[0]).max(0.0);
                let dy = (dot(point, other.axes[1]).abs() - other.half[1]).max(0.0);
                nearest = nearest.min(dx.mul_add(dx, dy * dy));
            }
        }
        nearest
    }

    /// The separating axes detect crossing segments and full containment.
    /// For disjoint cores a nearest pair always contains at least one vertex.
    pub fn gap(self, other: Self) -> f64 {
        let delta = sub(self.at, other.at);
        let separate = self
            .axes
            .into_iter()
            .chain(other.axes)
            .any(|axis| dot(delta, axis).abs() > self.extent(axis) + other.extent(axis) + EPS);
        let distance = if separate {
            self.vertex_distance(other)
                .min(other.vertex_distance(self))
                .sqrt()
        } else {
            0.0
        };
        distance - self.radius - other.radius
    }

    pub fn blocks(self, other: Self, clearance: f64) -> bool {
        self.bounds.near(other.bounds, clearance) && self.gap(other) < clearance - EPS
    }
}

pub(super) fn envelope(package: &Package, origin: Point, rotation: u16) -> Bounds {
    package
        .pads
        .iter()
        .map(|pad| {
            let mut bounds = Shape::land(origin, rotation, pad).bounds;
            if let Some(stack) = &pad.stack {
                for face in stack.inner.iter().chain([&stack.back]) {
                    bounds = bounds.union(Shape::contour(origin, rotation, pad, Some(face)).bounds);
                }
            }
            bounds
        })
        .reduce(Bounds::union)
        .unwrap_or(Bounds {
            min: origin,
            max: origin,
        })
}
