use std::fmt::Write;

use super::Point;
use dioxus::prelude::*;
use serde::Deserialize;

#[derive(Deserialize)]
struct Markers {
    kind: u8,
    width: f64,
    points: Vec<Point>,
    radius: f64,
}

crate::instrument_view!(CurveMarkers, Markers, (), markers);

// The square beneath a marker masks the trace regardless of its pen style.
fn markers(view: &Markers, _: Callback<()>) -> Element {
    marks(view)
}

fn marks(view: &Markers) -> Element {
    let half = view.radius + 1.0;
    rsx! {
        g {
            "pointer-events": "none",
            "aria-hidden": "true",
            fill: "none",
            stroke: "currentColor",
            stroke_dasharray: "none",
            stroke_width: if view.width == 0.0 { 1.0 } else { view.width },
            for &[x, y] in &view.points {
                g {
                    "data-curve-marker": "{view.kind}",
                    transform: "translate({x} {y})",
                    rect {
                        x: -half,
                        y: -half,
                        width: 2.0 * half,
                        height: 2.0 * half,
                        fill: "var(--sheet, white)",
                        stroke: "none",
                    }
                    {shape(view.kind, view.radius)}
                }
            }
        }
    }
}

fn shape(kind: u8, r: f64) -> Element {
    let low = -r;
    match kind {
        1 => rsx! { circle { r } },
        2 => rsx! { path { d: "M0 {low} L{r} {r} H{low} Z" } },
        3 => rsx! {
            rect {
                x: low,
                y: low,
                width: 2.0 * r,
                height: 2.0 * r,
            }
        },
        4 => rsx! { path { d: "M0 {low} V{r}" } },
        5 => rsx! { path { d: "M{low} {low} L{r} {r} M{r} {low} L{low} {r}" } },
        6 => rsx! { path { d: "M0 {low} V{r} M{low} 0 H{r}" } },
        _ => rsx! {},
    }
}

#[derive(Deserialize)]
struct Pen {
    width: f64,
    ratio: f64,
    dash: Option<String>,
    #[serde(default)]
    selected: bool,
}

impl Pen {
    fn pixels(&self) -> f64 {
        if self.width == 0.0 {
            self.ratio.recip()
        } else {
            self.width
        }
    }

    fn effect(&self) -> Option<&'static str> {
        (self.width == 0.0).then_some("non-scaling-stroke")
    }
}

#[derive(Deserialize)]
pub(super) struct Curve {
    #[serde(flatten)]
    pen: Pen,
    lines: Vec<Vec<Point>>,
    markers: Option<Markers>,
    #[serde(default)]
    activate: bool,
    #[serde(default)]
    compact: bool,
}

crate::instrument_view!(CurvePath, Curve, (), curve);

fn curve(view: &Curve, _: Callback<()>) -> Element {
    view.render()
}

impl Curve {
    pub(super) fn render(&self) -> Element {
        rsx! {
            for line in &self.lines {
                {self.segment(line)}
            }
            if let Some(markers) = &self.markers {
                {marks(markers)}
            }
        }
    }

    fn segment(&self, points: &[Point]) -> Element {
        if let &[[x, y]] = points {
            let radius = if self.compact {
                2
            } else if self.pen.selected {
                5
            } else {
                3
            };
            return rsx! {
                circle {
                    cx: x,
                    cy: y,
                    r: radius,
                    fill: "currentColor",
                }
            };
        }
        let mut path = String::new();
        for [x, y] in points {
            if !path.is_empty() {
                path.push(' ');
            }
            let _ = write!(path, "{x},{y}");
        }
        let width = self.pen.pixels();
        let stroke = rsx! {
            polyline {
                class: "curve-line",
                style: "stroke-width:{width}",
                stroke_dasharray: self.pen.dash.as_deref(),
                "vector-effect": self.pen.effect(),
                points: "{path}",
            }
        };
        if self.compact {
            return stroke;
        }
        rsx! {
            g {
                if self.pen.selected {
                    polyline {
                        class: "result-selection",
                        style: "stroke-width:{width + 2.0}",
                        points: "{path}",
                    }
                }
                if self.activate {
                    path {
                        class: "curve-drawing-interactions",
                        d: "M{path}",
                        fill: "none",
                        stroke: "transparent",
                        stroke_width: width.max(8.0),
                    }
                }
                {stroke}
            }
        }
    }
}

#[derive(Deserialize)]
pub(super) struct Stems {
    #[serde(flatten)]
    pen: Pen,
    points: Vec<Point>,
    baseline: f64,
}

crate::instrument_view!(HarmonicStems, Stems, (), stems);

fn stems(view: &Stems, _: Callback<()>) -> Element {
    view.render()
}

impl Stems {
    pub(super) fn render(&self) -> Element {
        if self.points.is_empty() {
            return rsx! {};
        }
        let width = self.pen.pixels();
        let mut path = String::new();
        for [x, y] in &self.points {
            if !path.is_empty() {
                path.push(' ');
            }
            let _ = write!(path, "M{x},{}V{y}", self.baseline);
        }
        rsx! {
            if self.pen.selected {
                path {
                    class: "result-selection",
                    style: "stroke-width:{width + 2.0}",
                    d: "{path}",
                }
            }
            path {
                "data-result-stems": "true",
                class: "curve-line",
                style: "stroke-width:{width}",
                stroke_dasharray: self.pen.dash.as_deref(),
                "vector-effect": self.pen.effect(),
                d: "{path}",
            }
        }
    }
}
