//! Reject shorts before assigning electrical identities to a new package.
use super::{Item, Mount, Point, Shape};
use std::io::Result;
use tiara_kicad_sexpr::invalid;

// Rounding noise at a tangent, far below the writer's 1 nm grid.
const EPS: f64 = 1e-10;

fn dot(a: Point, b: Point) -> f64 {
    a[0].mul_add(b[0], a[1] * b[1])
}

// Each supported land is an oriented rectangle swept by a disk. The core
// can be a point (circle) or a segment (oval).
struct Land {
    at: Point,
    axes: [Point; 2],
    half: Point,
    radius: f64,
    reach: f64,
}

impl Land {
    fn new(shape: Shape, at: Point, size: Point, rotation: f64) -> Self {
        let (s, c) = (-rotation).to_radians().sin_cos();
        let short = size[0].min(size[1]);
        let radius = match shape {
            Shape::Rect => 0.,
            Shape::Circle | Shape::Oval => short / 2.,
            Shape::Roundrect => (short * 250_000.).round() / 1e6,
        };
        let half = size.map(|d| d / 2. - radius);
        Self {
            at,
            axes: [[c, s], [-s, c]],
            half,
            radius,
            reach: half[0].hypot(half[1]) + radius,
        }
    }

    fn extent(&self, axis: Point) -> f64 {
        dot(self.half, self.axes.map(|v| dot(v, axis).abs()))
    }

    fn corner_near(&self, other: &Self, limit: f64) -> bool {
        for x in [-self.half[0], self.half[0]] {
            for y in [-self.half[1], self.half[1]] {
                let v: Point = std::array::from_fn(|i| {
                    x.mul_add(
                        self.axes[0][i],
                        y.mul_add(self.axes[1][i], self.at[i] - other.at[i]),
                    )
                });
                let d: Point =
                    std::array::from_fn(|i| (dot(v, other.axes[i]).abs() - other.half[i]).max(0.));
                if d[0].hypot(d[1]) <= limit {
                    return true;
                }
            }
        }
        false
    }

    fn touches(&self, other: &Self) -> bool {
        let delta: Point = std::array::from_fn(|i| self.at[i] - other.at[i]);
        if delta
            .iter()
            .any(|d| d.abs() > self.reach + other.reach + EPS)
        {
            return false;
        }
        let limit = self.radius + other.radius + EPS;
        // Intersecting cores have no separating axis. For disjoint cores
        // a closest pair always includes a vertex, even for parallel edges.
        let mut intersect = true;
        for axis in self.axes.into_iter().chain(other.axes) {
            let gap = dot(delta, axis).abs() - self.extent(axis) - other.extent(axis);
            if gap > limit {
                return false;
            }
            intersect &= gap <= EPS;
        }
        intersect || self.corner_near(other, limit) || other.corner_near(self, limit)
    }
}

struct Pad<'a> {
    number: &'a str,
    mount: Mount,
    outer: Land,
    inner: Option<Land>,
}

impl Pad<'_> {
    fn touches(&self, other: &Self) -> bool {
        let both_through = self.mount == Mount::ThroughHole && other.mount == Mount::ThroughHole;
        if self.mount != other.mount
            && self.mount != Mount::ThroughHole
            && other.mount != Mount::ThroughHole
        {
            return false;
        }
        self.outer.touches(&other.outer)
            || (both_through
                && (self.inner.is_some() || other.inner.is_some())
                && self
                    .inner
                    .as_ref()
                    .unwrap_or(&self.outer)
                    .touches(other.inner.as_ref().unwrap_or(&other.outer)))
    }
}

pub(super) fn check(items: &[Item]) -> Result<()> {
    let mut pads: Vec<Pad<'_>> = Vec::new();
    for item in items {
        let Item::Pad {
            number,
            mount,
            shape,
            at,
            size,
            rotation,
            inner_size,
            ..
        } = item
        else {
            continue;
        };
        let land = |dimensions| Land::new(*shape, *at, dimensions, *rotation);
        let pad = Pad {
            number,
            mount: *mount,
            outer: land(*size),
            inner: inner_size.map(land),
        };
        if let Some(other) = pads.iter().find(|other| pad.touches(other)) {
            return Err(invalid(format!(
                "Pads {} and {number} touch or overlap on a shared copper layer.",
                other.number
            )));
        }
        pads.push(pad);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corner_clearance_depends_on_actual_shape() {
        for (shape, touch) in [
            (Shape::Rect, true),
            (Shape::Roundrect, false),
            (Shape::Circle, false),
        ] {
            let a = Land::new(shape, [0.; 2], [2.; 2], 0.);
            let b = Land::new(shape, [1.9; 2], [2.; 2], 0.);
            assert_eq!(a.touches(&b), touch);
            assert_eq!(b.touches(&a), touch);
        }
        let oval = Land::new(Shape::Oval, [0.; 2], [4., 2.], 0.);
        assert!(oval.touches(&Land::new(Shape::Circle, [3., 0.], [2.; 2], 0.)));
        assert!(!oval.touches(&Land::new(Shape::Circle, [3.000_001, 0.], [2.; 2], 0.)));
    }

    #[test]
    fn rotated_lands_cross_or_clear_in_top_view() {
        let a = Land::new(Shape::Rect, [0.; 2], [7., 1.], 45.);
        assert!(a.touches(&Land::new(Shape::Rect, [0.; 2], [7., 1.], -45.)));
        assert!(!a.touches(&Land::new(Shape::Rect, [1.; 2], [7., 1.], 45.)));
        assert!(a.touches(&Land::new(Shape::Rect, [1., -1.], [7., 1.], 45.)));
    }

    #[test]
    fn only_compare_shared_layers_including_unmodified_inner_copper() {
        let pad = |number, mount, x, inner_size| Item::Pad {
            number: String::from(number),
            mount,
            shape: Shape::Circle,
            at: [x, 0.],
            size: [2.; 2],
            rotation: 0.,
            drill: (mount == Mount::ThroughHole).then_some([1.; 2]),
            inner_size,
            mask: true,
            paste: false,
        };
        let first = pad("1", Mount::ThroughHole, 0., Some([4.; 2]));
        assert!(check(&[first.clone(), pad("2", Mount::ThroughHole, 3., None)]).is_err());
        assert!(check(&[first.clone(), pad("2", Mount::Back, 3., None)]).is_ok());
        assert!(check(&[first, pad("2", Mount::Back, 2., None)]).is_err());
        assert!(
            check(&[
                pad("1", Mount::Front, 0., None),
                pad("2", Mount::Back, 0., None)
            ])
            .is_ok()
        );
    }
}
