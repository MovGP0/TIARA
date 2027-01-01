use super::Point;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use wasm_bindgen::prelude::*;

#[derive(Deserialize)]
struct Policy {
    preference: Option<bool>,
    drag: Option<i64>,
    #[serde(default)]
    selected: HashSet<i64>,
    #[serde(default)]
    groups: Vec<Vec<i64>>,
}

#[wasm_bindgen]
pub fn sheet_route_policy(input: &str) -> Result<Vec<u8>, JsError> {
    let policy: Policy = serde_json::from_str(input)?;
    let group_drag = policy.drag.is_some_and(|id| {
        let all_selected = policy.selected.contains(&id);
        policy
            .groups
            .iter()
            .flatten()
            .any(|member| *member == id || (all_selected && policy.selected.contains(member)))
    });
    let wire = group_drag.then_some(true).or(policy.preference);
    // Before the preference arrives, show local wiring but defer routing requests.
    Ok(vec![
        u8::from(wire.unwrap_or(true)),
        u8::from(wire == Some(true) || policy.drag.is_some()),
    ])
}

#[derive(Default)]
#[wasm_bindgen]
pub struct SheetRouteSession {
    running: u8,
}

#[wasm_bindgen]
impl SheetRouteSession {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    #[allow(
        clippy::missing_const_for_fn,
        reason = "wasm-bindgen cannot export const functions"
    )]
    pub fn reserve(&mut self) -> bool {
        if self.running >= 2 {
            return false;
        }
        self.running += 1;
        true
    }

    #[allow(
        clippy::missing_const_for_fn,
        reason = "wasm-bindgen cannot export const functions"
    )]
    pub fn complete(&mut self) {
        self.running = self.running.saturating_sub(1);
    }
}

// Use numeric calls for the hot projection loop. The host can keep the
// original objects and apply only the changed indices and coordinates.
#[derive(Default)]
#[wasm_bindgen]
pub struct RouteProjection {
    moved: HashMap<u64, (usize, Point)>,
    wires: HashMap<u64, (Point, Point)>,
    shifts: HashMap<u64, Point>,
}

const fn key(id: f64) -> u64 {
    (id + 0.0).to_bits()
}

#[wasm_bindgen]
impl RouteProjection {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record(&mut self, id: f64, x: f64, y: f64, index: usize) {
        self.moved.insert(key(id), (index, Point { x, y }));
    }

    pub fn part(&mut self, id: f64, x: f64, y: f64) -> Option<usize> {
        let &(index, at) = self.moved.get(&key(id))?;
        let original = Point { x, y };
        if original == at {
            return None;
        }
        self.shifts.insert(key(id), at.offset(original));
        Some(index)
    }

    pub fn wire(&mut self, id: f64, x: f64, y: f64, tx: f64, ty: f64) {
        self.wires
            .insert(key(id), (Point { x, y }, Point { x: tx, y: ty }));
    }

    pub fn start(&mut self, id: f64, x: f64, y: f64) {
        if let Some((from, _)) = self.wires.get(&key(id)) {
            self.shifts.insert(key(id), from.offset(Point { x, y }));
        }
    }

    pub fn label(&self, id: f64, x: f64, y: f64) -> Option<Vec<f64>> {
        let shift = self.shifts.get(&key(id))?;
        Some(vec![x + shift.x, y + shift.y])
    }

    pub fn midpoint(&self, id: f64) -> Option<Vec<f64>> {
        let (from, to) = self.wires.get(&key(id))?;
        Some(vec![
            from.x.midpoint(to.x).trunc(),
            from.y.midpoint(to.y).trunc(),
        ])
    }
}
