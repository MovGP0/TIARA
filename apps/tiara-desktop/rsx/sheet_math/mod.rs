//! Shared world-grid geometry for the live sheet, drawing preview and print.
mod camera;
mod groups;
mod route;
mod shape;
mod symbol;

use crate::schematic_state::{Camera, Point};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

const GRID: f64 = 12.0;

#[derive(Clone, Copy, Deserialize, Serialize)]
struct Bounds {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}

impl Bounds {
    const fn between(first: Point, last: Point) -> Self {
        Self {
            left: first.x.min(last.x),
            top: first.y.min(last.y),
            right: first.x.max(last.x),
            bottom: first.y.max(last.y),
        }
    }

    const fn merge(self, other: Self) -> Self {
        Self {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }

    const fn contains(self, other: Self) -> bool {
        self.left <= other.left
            && self.top <= other.top
            && self.right >= other.right
            && self.bottom >= other.bottom
    }

    const fn units(self, grid: f64) -> Self {
        Self {
            left: self.left / grid,
            top: self.top / grid,
            right: self.right / grid,
            bottom: self.bottom / grid,
        }
    }

    fn coordinates(self) -> Vec<f64> {
        vec![self.left, self.top, self.right, self.bottom]
    }
}

#[wasm_bindgen]
pub fn sheet_endpoints(x: f64, y: f64, tx: f64, ty: f64) -> Vec<f64> {
    Bounds::between(Point { x, y }, Point { x: tx, y: ty }).coordinates()
}

#[derive(Deserialize)]
struct Extents {
    labels: Vec<(Option<i64>, Point)>,
    parts: Vec<(i64, Bounds)>,
    wires: Vec<(i64, Point, Point)>,
    annotations: Vec<(i64, Bounds)>,
    pictures: Vec<Panel>,
    blocks: Vec<Panel>,
}

#[derive(Deserialize)]
struct Panel {
    id: i64,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

impl Extents {
    fn entries(&self) -> impl Iterator<Item = (Option<i64>, Bounds)> {
        let parts = self.parts.iter().map(|&(id, bounds)| (Some(id), bounds));
        let wires = self
            .wires
            .iter()
            .map(|&(id, first, last)| (Some(id), Bounds::between(first, last)));
        let annotations = self
            .annotations
            .iter()
            .map(|&(id, bounds)| (Some(id), bounds));
        let panels = self.pictures.iter().chain(&self.blocks).map(|p| {
            (
                Some(p.id),
                Bounds::between(
                    Point { x: p.x, y: p.y },
                    Point {
                        x: p.x + p.width,
                        y: p.y + p.height,
                    },
                ),
            )
        });
        let labels = self
            .labels
            .iter()
            .map(|&(id, at)| (id, Bounds::between(at, at)));
        parts
            .chain(wires)
            .chain(annotations)
            .chain(panels)
            .chain(labels)
    }
}

#[wasm_bindgen]
pub fn sheet_selection(query: &str, x: f64, y: f64, tx: f64, ty: f64) -> Result<String, JsError> {
    let objects: Extents = serde_json::from_str(query)?;
    let region = Bounds::between(Point { x, y }, Point { x: tx, y: ty });
    let mut ids: Vec<_> = objects
        .entries()
        .filter(|(_, area)| region.contains(*area))
        .filter_map(|(id, _)| id)
        .collect();
    ids.sort_unstable();
    Ok(serde_json::to_string(&ids)?)
}
