use super::PreviewCommand;
use dioxus::prelude::*;
use serde::Deserialize;

crate::instrument_view!(PrintSheet, Sheet, PreviewCommand, sheet);

#[derive(Deserialize)]
struct Sheet {
    grid: f64,
    pictures: Vec<i64>,
    blocks: Vec<i64>,
    wires: Vec<Wire>,
    parts: Vec<Part>,
    annotations: Vec<i64>,
}

#[derive(Deserialize)]
struct Point {
    x: f64,
    y: f64,
}

#[derive(Deserialize)]
struct Wire {
    id: i64,
    kind: String,
    from: Point,
    to: Point,
}

#[derive(Deserialize)]
struct Part {
    id: i64,
    label: String,
    kind: String,
    at: Point,
    bottom: Option<f64>,
    notices: Option<Vec<String>>,
    available: bool,
}

fn wires(items: &[Wire], grid: f64) -> Element {
    rsx! {
        for wire in items {
            g {
                key: "{wire.id}",
                "data-print-item": "{wire.id}",
                "data-print-pad": if wire.kind == "Bus" { "2" } else { "1" },
                line {
                    x1: wire.from.x * grid,
                    y1: wire.from.y * grid,
                    x2: wire.to.x * grid,
                    y2: wire.to.y * grid,
                    stroke: "black",
                    stroke_width: if wire.kind == "Bus" { "4" } else { "0.8" },
                }
            }
        }
    }
}

fn notice(part: &Part, grid: f64) -> Element {
    let mut message = part
        .notices
        .as_ref()
        .map_or_else(String::new, |list| list.join(" "));
    if message.is_empty() && !part.available {
        message = format!(
            "{}: symbol unavailable ({}). Saved pins are shown.",
            part.label, part.kind
        );
    }
    let offset = part
        .bottom
        .unwrap_or_default()
        .mul_add(grid, 18.0)
        .max(42.0);
    rsx! {
        if !message.is_empty() {
            text {
                class: "print-symbol-notice",
                x: part.at.x * grid,
                y: part.at.y.mul_add(grid, offset),
                "{message}"
            }
        }
    }
}

fn sheet(view: &Sheet, _send: Callback<PreviewCommand>) -> Element {
    rsx! {
        for id in &view.pictures {
            g {
                key: "picture-{id}",
                "data-print-item": "{id}",
                "data-print-pad": "0",
                g { "data-rsx-slot": "picture-{id}" }
            }
        }
        for id in &view.blocks {
            g {
                key: "block-{id}",
                "data-print-item": "{id}",
                "data-print-pad": "0",
                g { "data-rsx-slot": "block-{id}" }
            }
        }
        {wires(&view.wires, view.grid)}
        for part in &view.parts {
            g {
                key: "part-{part.id}",
                "data-print-item": "{part.id}",
                g { "data-rsx-slot": "part-{part.id}" }
                {notice(part, view.grid)}
            }
        }
        for id in &view.annotations {
            g {
                key: "annotation-{id}",
                "data-print-item": "{id}",
                g { "data-rsx-slot": "annotation-{id}" }
            }
        }
        g { "data-rsx-slot": "labels" }
    }
}
