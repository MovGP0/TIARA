use crate::instruments::units::reading;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use std::fmt::Write as _;

#[derive(Deserialize)]
pub(super) struct Sample {
    pub hz: f64,
    pub db: f64,
    pub phase: f64,
}

#[derive(Deserialize)]
pub(super) struct Curve {
    pub points: Vec<Sample>,
    pub edges: Vec<Sample>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Settings {
    start_hz: f64,
    stop_hz: f64,
    pass_db: f64,
    stop_db: f64,
    pass_db2: Option<f64>,
    stop_db2: Option<f64>,
}

impl Settings {
    pub(super) fn limits(&self) -> (f64, f64) {
        (
            self.pass_db.min(self.pass_db2.unwrap_or(self.pass_db)),
            self.stop_db.max(self.stop_db2.unwrap_or(self.stop_db)),
        )
    }
}

#[derive(Deserialize)]
struct Snapshot {
    clip: String,
    spec: Settings,
    preview: Curve,
}

#[derive(Serialize)]
enum PlotCommand {}

crate::instrument_view!(FilterMagnitude, Snapshot, PlotCommand, render);

fn render(view: &Snapshot, _send: Callback<PlotCommand>) -> Element {
    magnitude(&view.clip, &view.spec, &view.preview)
}

struct Scale {
    start: f64,
    span: f64,
    top: f64,
    step: f64,
}

impl Scale {
    fn new(spec: &Settings, curve: &Curve) -> Self {
        let (_, stop) = spec.limits();
        // Keep transmission zeros from compressing the useful part of the curve.
        let mut peak = 0.0_f64;
        let mut loss = 0.0_f64;
        for point in &curve.points {
            peak = peak.max(point.db);
            loss = loss.max(-point.db);
        }
        let extent = curve.edges.iter().fold(
            stop.max(loss.min(2.0_f64.mul_add(stop, 10.0))),
            |limit, edge| limit.max(-edge.db),
        );
        let top = if peak > 1e-6 {
            (peak / 5.0).ceil() * 5.0
        } else {
            0.0
        };
        Self {
            start: spec.start_hz,
            span: ((spec.stop_hz - spec.start_hz) / spec.start_hz).ln_1p(),
            top,
            step: (((extent + top) / 25.0).ceil() * 5.0).max(1.0),
        }
    }

    fn x(&self, hz: f64) -> f64 {
        let offset = ((hz - self.start) / self.start).ln_1p();
        (offset / self.span).mul_add(390.0, 55.0)
    }

    fn y(&self, db: f64) -> f64 {
        ((self.top - db) / (self.step * 5.0)).mul_add(174.0, 18.0)
    }

    fn ticks(&self, stop: f64) -> Vec<f64> {
        let mut ticks = vec![self.start];
        let mut previous = self.x(self.start);
        let mut power = self.start.log10().ceil();
        let high = stop.log10();
        while power.is_finite() && power < high {
            let hz = 10.0_f64.powf(power);
            let x = self.x(hz);
            if x - previous > 92.0 && self.x(stop) - x > 92.0 {
                ticks.push(hz);
                previous = x;
            }
            power += 1.0;
        }
        ticks.push(stop);
        ticks
    }

    fn points(&self, samples: &[Sample]) -> String {
        let mut points = String::new();
        for sample in samples {
            if !points.is_empty() {
                points.push(' ');
            }
            let _ = write!(points, "{},{}", self.x(sample.hz), self.y(sample.db));
        }
        points
    }
}

pub(super) fn magnitude(clip: &str, spec: &Settings, curve: &Curve) -> Element {
    let (pass, stop) = spec.limits();
    let scale = Scale::new(spec, curve);
    let points = scale.points(&curve.points);
    rsx! {
        svg {
            view_box: "0 0 490 230",
            role: "img",
            "aria-label": "Magnitude in dB over logarithmic frequency",
            for hz in scale.ticks(spec.stop_hz) {
                g {
                    line {
                        x1: scale.x(hz),
                        x2: scale.x(hz),
                        y1: 18,
                        y2: 192,
                    }
                    text {
                        x: scale.x(hz),
                        y: 214,
                        text_anchor: "middle",
                        {reading(hz, "Hz")}
                    }
                }
            }
            for index in 0..6 {
                {grid_line(&scale,index)}
            }
            for db in [-pass,-stop] {
                line {
                    class: "filter-limit",
                    x1: 55,
                    x2: 445,
                    y1: scale.y(db),
                    y2: scale.y(db),
                }
            }
            defs {
                clipPath {
                    id: clip,
                    rect {
                        x: 55,
                        y: 16,
                        width: 390,
                        height: 176,
                    }
                }
            }
            polyline {
                clip_path: "url(#{clip})",
                points,
            }
            for edge in &curve.edges {
                circle {
                    cx: scale.x(edge.hz),
                    cy: scale.y(edge.db),
                    r: 4,
                    title {
                        {reading(edge.hz, "Hz")}
                        " · {edge.db:.2} dB"
                    }
                }
            }
        }
    }
}

fn grid_line(scale: &Scale, index: i32) -> Element {
    let db = f64::from(-index).mul_add(scale.step, scale.top);
    let y = scale.y(db);
    rsx! {
        g {
            line {
                x1: 55,
                x2: 445,
                y1: y,
                y2: y,
            }
            text {
                x: 46,
                y: y+4.0,
                text_anchor: "end",
                "{db}"
                if index == 0 { " dB" }
            }
        }
    }
}
