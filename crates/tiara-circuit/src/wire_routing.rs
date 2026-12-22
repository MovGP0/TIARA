//! The reference editor's row-first Auto Wire route in sheet grid coordinates.

use crate::schematic_document::Point;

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

#[cfg(test)]
#[path = "wire_routing_tests.rs"]
mod tests;
