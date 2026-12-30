//! Row-first Auto Wire routing in sheet grid coordinates.

use std::collections::BTreeSet;

use crate::netlist::on_segment;
use crate::schematic_document::{Point, Wire, WireKind};

#[must_use]
pub fn route(from: Point, to: Point, automatic: bool) -> Vec<(Point, Point)> {
    if from == to {
        Vec::new()
    } else if automatic && from.x != to.x && from.y != to.y {
        let corner = Point::new(to.x, from.y);
        vec![(from, corner), (corner, to)]
    } else {
        vec![(from, to)]
    }
}

/// Inclusive limits of a component or pin in absolute sheet grid coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Body {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Body {
    fn span(a: Point, b: Point) -> Self {
        Self {
            left: a.x.min(b.x),
            top: a.y.min(b.y),
            right: a.x.max(b.x),
            bottom: a.y.max(b.y),
        }
    }

    #[must_use]
    pub const fn contains(self, point: Point) -> bool {
        self.left <= point.x
            && point.x <= self.right
            && self.top <= point.y
            && point.y <= self.bottom
    }

    pub(crate) const fn overlaps(self, other: Self) -> bool {
        self.left <= other.right
            && other.left <= self.right
            && self.top <= other.bottom
            && other.top <= self.bottom
    }

    pub(crate) fn intersects(self, from: Point, to: Point) -> bool {
        if !self.overlaps(Self::span(from, to)) {
            return false;
        }
        if from.x == to.x || from.y == to.y {
            return true;
        }
        // A manual diagonal also needs a separating-axis test on its normal.
        // Products of two full-range grid differences can exceed i64.
        let dx = i128::from(to.x) - i128::from(from.x);
        let dy = i128::from(to.y) - i128::from(from.y);
        let side = |x, y| {
            (i128::from(x) - i128::from(from.x)) * dy - (i128::from(y) - i128::from(from.y)) * dx
        };
        let sides = [
            side(self.left, self.top),
            side(self.left, self.bottom),
            side(self.right, self.top),
            side(self.right, self.bottom),
        ];
        sides.iter().any(|&s| s <= 0) && sides.iter().any(|&s| s >= 0)
    }

    const fn exits(self, pin: Point, next: Point) -> bool {
        if !self.contains(pin) || self.contains(next) {
            return false;
        }
        // A lead may sit one square inside the edge of a rounded native
        // outline. Never run along a one-dimensional body to reach its end.
        let (low, high, start, end) = if pin.y == next.y {
            (self.left, self.right, pin.x, next.x)
        } else {
            (self.top, self.bottom, pin.y, next.y)
        };
        let distance = start.abs_diff(if end < start { low } else { high });
        distance == 0
            || (distance == 1
                && low < start
                && start < high
                && self.left != self.right
                && self.top != self.bottom)
    }
}

type Leg = (Point, Point);

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Score {
    crossings: usize,
    length: u64,
    legs: usize,
    same_kind: usize,
}

struct Search<'a> {
    from: Point,
    to: Point,
    kind: WireKind,
    bodies: &'a [Body],
    wires: &'a [Wire],
    best: Option<(Score, Vec<Leg>)>,
}

impl Search<'_> {
    // Collinear overlap is never a valid junction. Deliberate taps at the
    // requested ends are valid for either kind, as buses have separate nets.
    fn crossing(&self, a: Point, b: Point, wire: &Wire) -> Option<bool> {
        let span = Body::span(a, b);
        let (p, q) = (wire.from, wire.to);
        if !span.intersects(p, q) {
            return Some(false);
        }
        let other = Body::span(p, q);
        let parallel = (a.y == b.y && p.y == q.y) || (a.x == b.x && p.x == q.x);
        if parallel
            && (span.left.max(other.left) < span.right.min(other.right)
                || span.top.max(other.top) < span.bottom.min(other.bottom))
        {
            return None;
        }
        if (a == self.from && on_segment(a, p, q)) || (b == self.to && on_segment(b, p, q)) {
            return Some(false);
        }
        // No endpoint may become an unintended T-junction. Reject diagonal
        // intersections even when they fall between grid points.
        if (p.x != q.x && p.y != q.y)
            || span.contains(p)
            || span.contains(q)
            || other.contains(a)
            || other.contains(b)
        {
            return None;
        }
        Some(true)
    }

    fn consider(&mut self, points: &[Point]) {
        let mut path = Vec::new();
        let mut crossings = 0;
        let mut same_kind = 0;
        let mut length = 0;
        for pair in points.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if a == b {
                continue;
            }
            if self.bodies.iter().any(|body| {
                body.intersects(a, b)
                    && !(a == self.from && body.exits(a, b))
                    && !(b == self.to && body.exits(b, a))
            }) {
                return;
            }
            if path
                .iter()
                .rev()
                .skip(1)
                .any(|&(p, q)| Body::span(a, b).intersects(p, q))
            {
                return;
            }
            for wire in self.wires {
                match self.crossing(a, b, wire) {
                    None => return,
                    Some(true) => {
                        crossings += 1;
                        same_kind += usize::from(wire.kind == self.kind);
                    }
                    Some(false) => {}
                }
            }
            length += u64::from(a.x.abs_diff(b.x)) + u64::from(a.y.abs_diff(b.y));
            path.push((a, b));
        }
        let score = Score {
            crossings,
            length,
            legs: path.len(),
            same_kind,
        };
        if self.best.as_ref().is_none_or(|(best, _)| score < *best) {
            self.best = Some((score, path));
        }
    }

    fn clear(&self) -> bool {
        self.best
            .as_ref()
            .is_some_and(|(score, _)| score.crossings == 0)
    }
}

// Search one orientation at a time. Transposing the grid reuses the same
// candidate generation for vertical lanes without transposing the obstacles.
const fn orient(p: Point, transpose: bool) -> Point {
    if transpose { Point::new(p.y, p.x) } else { p }
}

impl Search<'_> {
    fn lanes(&self, transpose: bool) -> Vec<i32> {
        // Keep only nearby lanes, independent of coordinates and sheet size.
        let a = orient(self.from, transpose).y;
        let b = orient(self.to, transpose).y;
        let mut choices = BTreeSet::new();
        let mut add = |y: i32| {
            if y != a && y != b {
                let distance = u64::from(y.abs_diff(a)) + u64::from(y.abs_diff(b));
                choices.insert((distance, y));
                if choices.len() > 10 {
                    choices.pop_last();
                }
            }
        };
        add(a.midpoint(b));
        let area = Body::span(self.from, self.to);
        for body in std::iter::once(area)
            .chain(self.bodies.iter().copied())
            .chain(self.wires.iter().map(|w| Body::span(w.from, w.to)))
            .filter(|bounds| area.overlaps(*bounds))
        {
            let (low, high) = if transpose {
                (body.left, body.right)
            } else {
                (body.top, body.bottom)
            };
            add(low.saturating_sub(1));
            add(high.saturating_add(1));
        }
        choices.into_iter().map(|(_, y)| y).collect()
    }

    fn escapes(&self, pin: Point, transpose: bool) -> [i32; 3] {
        let x = orient(pin, transpose).x;
        let mut low = x;
        let mut high = x;
        for body in self.bodies.iter().filter(|body| body.contains(pin)) {
            let (left, right) = if transpose {
                (body.top, body.bottom)
            } else {
                (body.left, body.right)
            };
            low = low.min(left);
            high = high.max(right);
        }
        [x, low.saturating_sub(1), high.saturating_add(1)]
    }

    fn detours(&mut self, transpose: bool, extended: bool) {
        let start = orient(self.from, transpose);
        let end = orient(self.to, transpose);
        let starts = self.escapes(self.from, transpose);
        let ends = self.escapes(self.to, transpose);
        let count = if extended { 3 } else { 1 };
        let point = |x, y| orient(Point::new(x, y), transpose);
        for y in self.lanes(transpose) {
            for &x1 in &starts[..count] {
                for &x2 in &ends[..count] {
                    if extended && x1 == start.x && x2 == end.x {
                        continue;
                    }
                    // Optional short leads at either end let a pin face
                    // away from the destination or leave a blocked corner.
                    if x1 != x2 {
                        self.consider(&[
                            self.from,
                            point(x1, start.y),
                            point(x1, y),
                            point(x2, y),
                            point(x2, end.y),
                            self.to,
                        ]);
                    }
                }
            }
        }
    }
}

/// Find a short orthogonal path without adding junctions away from the
/// requested ends.
///
/// Prefer a straight or row-first path. If no clear route
/// is found, allow perpendicular crossings strictly inside both segments.
///
/// # Errors
/// Returns an error when the bounded set of candidate paths is obstructed.
pub fn clear_path(
    from: Point,
    to: Point,
    kind: WireKind,
    bodies: &[Body],
    wires: &[Wire],
) -> Result<Vec<(Point, Point)>, String> {
    if from == to {
        return Ok(Vec::new());
    }
    let mut search = Search {
        from,
        to,
        kind,
        bodies,
        wires,
        best: None,
    };
    search.consider(&[from, Point::new(to.x, from.y), to]);
    if !search.clear() && from.x != to.x && from.y != to.y {
        search.consider(&[from, Point::new(from.x, to.y), to]);
    }
    if !search.clear() {
        search.detours(false, false);
        search.detours(true, false);
    }
    if !search.clear() {
        search.detours(false, true);
        search.detours(true, true);
    }
    search
        .best
        .map(|(_, path)| path)
        .ok_or_else(|| "No clear wire route between these endpoints.".to_owned())
}

#[cfg(test)]
#[path = "wire_routing_tests.rs"]
mod tests;
