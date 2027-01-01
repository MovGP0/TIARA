use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use std::fmt::Write;

crate::instrument_view!(DrawingShape, Snapshot, (), render);

#[derive(Deserialize)]
struct Snapshot {
    kind: Kind,
    pen: Pen,
    points: Vec<[Option<f64>; 2]>,
    hit: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Line,
    Circle,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pen {
    pub color: Option<String>,
    line_style: String,
    line_width: u32,
}

fn render(model: &Snapshot, _: Callback<()>) -> Element {
    draw(model.kind, &model.pen, &model.points, model.hit)
}

pub fn draw(kind: Kind, pen: &Pen, coordinates: &[[Option<f64>; 2]], hit: bool) -> Element {
    if !hit && pen.line_style == "clear" {
        return rsx! {};
    }
    let class = if hit {
        "phasor-drawing-hit"
    } else {
        "phasor-drawing-stroke"
    };
    let width = if hit { 14 } else { pen.line_width.max(1) };
    let vector = (hit || pen.line_width == 0).then_some("non-scaling-stroke");
    let dash = match (hit, pen.line_style.as_str()) {
        (false, "dash") => Some("8 4"),
        (false, "dot") => Some("2 3"),
        (false, "dashDot") => Some("8 3 2 3"),
        (false, "dashDotDot") => Some("8 3 2 3 2 3"),
        _ => None,
    };
    let Some([Some(left), Some(top)]) = coordinates.first().copied() else {
        return rsx! {};
    };
    if matches!(kind, Kind::Line) && coordinates.len() > 1 {
        let mut points = String::new();
        for point in coordinates {
            let [Some(horizontal), Some(vertical)] = point else {
                return rsx! {};
            };
            if !points.is_empty() {
                points.push(' ');
            }
            let _ = write!(points, "{horizontal},{vertical}");
        }
        return rsx! {
            polyline {
                points,
                class,
                stroke_width: "{width}",
                stroke_dasharray: dash,
                "vector-effect": vector,
            }
        };
    }
    let [Some(right), Some(bottom)] = coordinates
        .get(1)
        .copied()
        .unwrap_or([Some(left), Some(top)])
    else {
        return rsx! {};
    };
    let horizontal = (right - left).abs() / 2.;
    let vertical = (bottom - top).abs() / 2.;
    if ![left + right, top + bottom, horizontal, vertical]
        .into_iter()
        .all(f64::is_finite)
    {
        return rsx! {};
    }
    rsx! {
        if horizontal == 0. && vertical == 0. {
            circle {
                cx: "{left}",
                cy: "{top}",
                r: if hit { "5" } else { "1" },
                class,
                stroke_width: "{width}",
                stroke_dasharray: dash,
                "vector-effect": vector,
            }
        } else if horizontal == 0. || vertical == 0. {
            line {
                x1: "{left}",
                y1: "{top}",
                x2: "{right}",
                y2: "{bottom}",
                class,
                stroke_width: "{width}",
                stroke_dasharray: dash,
                "vector-effect": vector,
            }
        } else {
            ellipse {
                cx: "{left.midpoint(right)}",
                cy: "{top.midpoint(bottom)}",
                rx: "{horizontal}",
                ry: "{vertical}",
                class,
                stroke_width: "{width}",
                stroke_dasharray: dash,
                "vector-effect": vector,
            }
        }
    }
}
