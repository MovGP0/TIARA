use std::collections::BTreeSet;

use serde::Deserialize;

use super::{Id, Point, Shape, ShapeKind, Sheet};

#[cfg(test)]
#[path = "schematic_shape_tests.rs"]
mod tests;

#[derive(Deserialize)]
pub(super) struct StoredShape {
    id: Id,
    kind: ShapeKind,
    from: Point,
    to: Point,
    points: Option<Vec<Point>>,
}

impl TryFrom<StoredShape> for Shape {
    type Error = &'static str;

    fn try_from(stored: StoredShape) -> Result<Self, Self::Error> {
        let StoredShape {
            id,
            kind,
            from,
            to,
            points,
        } = stored;
        if let Some(vertices) = &points {
            if kind != ShapeKind::Polygon {
                return Err("Only polygons can have vertices.");
            }
            if polygon_bounds(vertices)? != (from, to) {
                return Err("Polygon bounds do not match its vertices.");
            }
        } else if from == to {
            return Err("Invalid drawing anchors.");
        }
        // Earlier drafts allowed a flat arc or triangle. Keep both anchors so
        // those sheets can still open and the collapsed outline can be moved.
        Ok(Self {
            id,
            kind,
            from,
            to,
            points: points.unwrap_or_default(),
        })
    }
}

fn valid_anchors(kind: ShapeKind, from: Point, to: Point) -> bool {
    match kind {
        ShapeKind::Polygon | ShapeKind::Arc => from.x != to.x && from.y != to.y,
        _ => from != to,
    }
}

fn polygon_bounds(points: &[Point]) -> Result<(Point, Point), &'static str> {
    if !(3..=4096).contains(&points.len()) {
        return Err("A polygon needs 3 to 4096 vertices.");
    }
    let origin = points[0];
    let mut low = origin;
    let mut high = origin;
    let mut seen = BTreeSet::new();
    let mut has_turn = false;
    // Differences of i32 coordinates can require 33 bits before multiplication.
    let vector = |p: Point| {
        (
            i128::from(p.x) - i128::from(origin.x),
            i128::from(p.y) - i128::from(origin.y),
        )
    };
    let (dx, dy) = vector(points[1]);
    for &p in points {
        if !seen.insert(p) {
            return Err("Polygon vertices must be distinct.");
        }
        let (x, y) = vector(p);
        has_turn |= dx * y != dy * x;
        low = Point::new(low.x.min(p.x), low.y.min(p.y));
        high = Point::new(high.x.max(p.x), high.y.max(p.y));
    }
    if !has_turn {
        return Err("Polygon vertices cannot all lie on one line.");
    }
    Ok((low, high))
}

impl Shape {
    pub(super) fn can_move(&self, dx: i32, dy: i32) -> bool {
        // Polygon anchors bound every vertex, so testing both covers the entire path.
        [self.from, self.to]
            .iter()
            .all(|p| p.x.checked_add(dx).is_some() && p.y.checked_add(dy).is_some())
    }

    pub(super) fn translate(&mut self, dx: i32, dy: i32) {
        self.from = self.from.moved(dx, dy);
        self.to = self.to.moved(dx, dy);
        for p in &mut self.points {
            *p = p.moved(dx, dy);
        }
    }
}

impl Sheet {
    pub fn draw_shape(&mut self, kind: ShapeKind, from: Point, to: Point) -> Option<Id> {
        valid_anchors(kind, from, to).then(|| self.insert_shape(kind, from, to, Vec::new()))
    }

    /// Finish an entire polygon in one undo step.
    ///
    /// # Errors
    /// Rejects repeated or collinear vertices and counts outside 3 to 4096.
    pub fn draw_polygon(&mut self, points: Vec<Point>) -> Result<Id, &'static str> {
        let (from, to) = polygon_bounds(&points)?;
        Ok(self.insert_shape(ShapeKind::Polygon, from, to, points))
    }

    fn insert_shape(&mut self, kind: ShapeKind, from: Point, to: Point, points: Vec<Point>) -> Id {
        self.remember();
        let id = self.document.take_id();
        self.document.shapes.push(Shape {
            id,
            kind,
            from,
            to,
            points,
        });
        id
    }
}
