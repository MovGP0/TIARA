use super::{
    LiveQuery, Mapping,
    samples::{Axes, Cursor},
};
use js_sys::Function;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use wasm_bindgen::prelude::*;

#[derive(Deserialize)]
pub(super) struct State {
    pub axes: Option<Axes>,
    pub groups: Option<Vec<Vec<usize>>>,
    a: Option<Cursor>,
    b: Option<Cursor>,
    #[serde(default)]
    selected: Vec<usize>,
    #[serde(default)]
    visible: BTreeSet<usize>,
    drawings: Option<Vec<Drawing>>,
}

type Point = [f64; 2];

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Shape {
    Line,
    Circle,
}

#[derive(Deserialize)]
struct Drawing {
    anchor: Option<usize>,
    kind: Shape,
    #[serde(default)]
    pixels: Vec<Point>,
}

#[derive(Serialize)]
#[serde(untagged)]
enum DrawingPatch {
    Attached { anchor: usize },
    Line { points: Vec<Point> },
    Circle { first: Point, second: Point },
}

#[derive(Serialize)]
struct Layout {
    selected: Vec<usize>,
    visible: Vec<usize>,
    styles: Vec<(usize, usize)>,
    drawings: Vec<Option<DrawingPatch>>,
}

// Missing patch preserves the existing cursor object. A present null clears it.
#[derive(Serialize)]
#[serde(transparent)]
struct CursorPatch(Option<Cursor>);

#[derive(Serialize)]
struct StateResponse {
    from: usize,
    to: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    a: Option<CursorPatch>,
    #[serde(skip_serializing_if = "Option::is_none")]
    b: Option<CursorPatch>,
    layout: Option<Layout>,
}

impl Mapping {
    fn drawing(&self, drawing: &Drawing) -> Option<DrawingPatch> {
        let old = drawing.anchor?;
        if let Some(&anchor) = self.curves.get(&old) {
            return Some(DrawingPatch::Attached { anchor });
        }
        // Detached drawings retain the last on-screen geometry.
        let mut points = drawing.pixels.iter().map(|[x, y]| [x / 880.0, y / 400.0]);
        Some(match drawing.kind {
            Shape::Line => DrawingPatch::Line {
                points: points.collect(),
            },
            Shape::Circle => DrawingPatch::Circle {
                first: points.next()?,
                second: points.next()?,
            },
        })
    }

    fn layout(&self, state: &State) -> Layout {
        let inverse: BTreeMap<_, _> = self.curves.iter().map(|(&from, &to)| (to, from)).collect();
        Layout {
            selected: state
                .selected
                .iter()
                .filter_map(|index| self.curves.get(index).copied())
                .collect(),
            visible: (0..self.length)
                .filter(|index| {
                    inverse
                        .get(index)
                        .is_none_or(|old| state.visible.contains(old))
                })
                .collect(),
            styles: self.curves.iter().map(|(&from, &to)| (from, to)).collect(),
            drawings: state
                .drawings
                .iter()
                .flatten()
                .map(|d| self.drawing(d))
                .collect(),
        }
    }

    fn response(&self, state: &State, frequency: bool, read: &Function) -> StateResponse {
        let change = |old: Option<Cursor>| {
            let new = old.and_then(|c| self.cursor(c, state.axes.as_ref(), frequency, read));
            (old != new).then_some(CursorPatch(new))
        };
        StateResponse {
            from: self.from,
            to: self.to,
            a: change(state.a),
            b: change(state.b),
            layout: (!self.unchanged).then(|| self.layout(state)),
        }
    }
}

#[wasm_bindgen(js_name = liveStates)]
pub fn live_states(input: &str, read: &Function) -> Result<String, JsError> {
    let query: LiveQuery = serde_json::from_str(input)?;
    let result: Vec<_> = query
        .states
        .iter()
        .filter_map(|(&from, state)| {
            Some(query.mapping(from)?.response(state, query.frequency, read))
        })
        .collect();
    Ok(serde_json::to_string(&result)?)
}
