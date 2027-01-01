use super::{Bounds, Detection, Frame, Kind, Raster, pixels};

impl Raster<'_> {
    // Flood-fill white components independently of attached wires. Discard
    // background regions touching the edge and tiny pockets of noise.
    pub(super) fn cavities(&self, mut visit: impl FnMut(Bounds, i32)) {
        let mut seen = self.ink.to_vec();
        let mut queue = Vec::new();
        let width = usize::try_from(self.width).unwrap_or_default();
        for start in 0..seen.len() {
            if seen[start] != 0 {
                continue;
            }
            queue.clear();
            queue.push(start);
            seen[start] = 1;
            let mut hole = Bounds {
                left: self.width,
                right: 0,
                top: self.height,
                bottom: 0,
            };
            let mut cursor = 0;
            while cursor < queue.len() {
                let index = queue[cursor];
                cursor += 1;
                let x = i32::try_from(index % width).unwrap_or_default();
                let y = i32::try_from(index / width).unwrap_or_default();
                hole.left = hole.left.min(x);
                hole.right = hole.right.max(x);
                hole.top = hole.top.min(y);
                hole.bottom = hole.bottom.max(y);
                let mut add = |neighbor: usize| {
                    if seen[neighbor] == 0 {
                        seen[neighbor] = 1;
                        queue.push(neighbor);
                    }
                };
                if x > 0 {
                    add(index - 1);
                }
                if x + 1 < self.width {
                    add(index + 1);
                }
                if y > 0 {
                    add(index - width);
                }
                if y + 1 < self.height {
                    add(index + width);
                }
            }
            if hole.left > 0
                && hole.top > 0
                && hole.right + 1 < self.width
                && hole.bottom + 1 < self.height
                && cursor >= 24
            {
                visit(hole, i32::try_from(cursor).unwrap_or_default());
            }
        }
    }
}

#[derive(PartialEq, Eq)]
enum Sign {
    Plus,
    Minus,
}

impl Frame<'_> {
    // Inspect one half of the source rim. A rotated minus may be either a
    // horizontal or vertical stroke. Check both arms of a possible plus.
    fn sign(&self, u: i32, v: i32, radius: f64, side: i32) -> Option<Sign> {
        let inner = 0.88 * radius;
        let extent = pixels(radius.ceil());
        let mut marks = Bounds {
            left: extent,
            right: -extent,
            top: extent,
            bottom: 0,
        };
        let inner_squared = inner * inner;
        for y in 1..pixels(inner.ceil()) {
            let span = pixels(
                f64::from(y)
                    .mul_add(-f64::from(y), inner_squared)
                    .sqrt()
                    .floor(),
            );
            for x in -span..=span {
                if self.ink(u + x, v + side * y) {
                    marks.left = marks.left.min(x);
                    marks.right = marks.right.max(x);
                    marks.top = marks.top.min(y);
                    marks.bottom = marks.bottom.max(y);
                }
            }
        }
        let major = f64::from(marks.width().max(marks.height()));
        let minor = f64::from(marks.width().min(marks.height()));
        if major < radius * 0.22 || f64::from((marks.left + marks.right).abs()) > radius * 0.4 {
            return None;
        }
        if minor <= major * 0.44 {
            return Some(Sign::Minus);
        }
        let x = u + marks.center_x();
        let y = v + side * marks.center_y();
        (minor >= major * 0.62
            && (marks.left + 1..marks.right).all(|i| self.ink(u + i, y))
            && (marks.top + 1..marks.bottom).all(|i| self.ink(x, v + side * i)))
        .then_some(Sign::Plus)
    }

    fn polarity(&self, u: i32, v: i32, radius: f64) -> Option<Sign> {
        // A square containing similar markings lacks the diagonal rim.
        let diagonal =
            pixels((radius + f64::from(self.raster.stroke) / 2.0) / std::f64::consts::SQRT_2);
        for x in [-1, 1] {
            for y in [-1, 1] {
                let dx = u + diagonal * x;
                let dy = v + diagonal * y;
                if !self.ink(dx, dy) && !self.ink(dx - x, dy) && !self.ink(dx + x, dy) {
                    return None;
                }
            }
        }
        let first = self.sign(u, v, radius, -1)?;
        let last = self.sign(u, v, radius, 1)?;
        (first != last).then_some(first)
    }

    pub(super) fn enclosed(&self, hole: Bounds, area: i32) -> Option<Detection> {
        let stroke = self.raster.stroke;
        let oriented = if self.vertical {
            hole
        } else {
            Bounds {
                left: hole.top,
                right: hole.bottom,
                top: hole.left,
                bottom: hole.right,
            }
        };
        let width = oriented.width();
        let w = f64::from(width);
        let h = f64::from(oriented.height());
        let fill = f64::from(area) / (w * h);
        let resistor = fill >= 0.965 && h >= w * 1.65 && h <= w * 6.0;
        let source = fill > 0.52 && fill < 0.82 && (w - h).abs() <= 0.1 * w;
        if !(resistor || source) || width < 5.max(stroke * 2) {
            return None;
        }
        let center = oriented.center_x();
        let start = oriented.top - (stroke + 1) / 2;
        let end = oriented.bottom + stroke / 2 + 1;
        if !self.lead(center, start, -1, width) || !self.lead(center, end, 1, width) {
            return None;
        }
        let bounds = Bounds {
            left: (hole.left - stroke).max(0),
            top: (hole.top - stroke).max(0),
            right: (hole.right + stroke).min(self.raster.width - 1),
            bottom: (hole.bottom + stroke).min(self.raster.height - 1),
        };
        let mut a = self.point(center, start);
        let mut b = self.point(center, end);
        if resistor {
            return Some(Detection {
                kind: Kind::Resistor,
                a,
                b,
                bounds,
                score: 0.97 * fill,
            });
        }
        if self.polarity(center, oriented.center_y(), (w + h) / 4.0)? == Sign::Minus {
            std::mem::swap(&mut a, &mut b);
        }
        Some(Detection {
            kind: Kind::VoltageSource,
            a,
            b,
            bounds,
            score: 0.96 - (w - h).abs() / w,
        })
    }
}
