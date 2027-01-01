use super::Point;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(ResultTextFigure, Figure, Message, render);

#[derive(Deserialize)]
pub(super) struct Figure {
    background: Option<String>,
    border: bool,
    #[serde(default)]
    dotted: bool,
    size: f64,
    color: Option<String>,
    width: Option<f64>,
    height: Option<f64>,
    outline: bool,
    leader: Option<Point>,
}

#[derive(Serialize)]
struct Frame {
    width: f64,
    height: f64,
    ink: Option<&'static str>,
}

#[derive(Serialize)]
enum Message {
    FrameEvent(Frame),
}

fn linear(channel: u8) -> f64 {
    let fraction = f64::from(channel) / 255.;
    if fraction <= 0.04045 {
        fraction / 12.92
    } else {
        ((fraction + 0.055) / 1.055).powf(2.4)
    }
}

fn contrast(color: &str) -> &'static str {
    let rgb = u32::from_str_radix(color.trim_start_matches('#'), 16).unwrap_or_default();
    let [_, red, green, blue] = rgb.to_be_bytes();
    let luminance =
        linear(red).mul_add(0.2126, linear(green).mul_add(0.7152, linear(blue) * 0.0722));
    if luminance >= 0.179 {
        "#000000"
    } else {
        "#ffffff"
    }
}

impl Figure {
    fn frame(&self) -> Frame {
        let scale = self.size * 4. / 33.;
        Frame {
            width: self.width.unwrap_or_default().mul_add(scale, 8.).max(12.),
            height: self.height.unwrap_or_default().mul_add(scale, 8.).max(12.),
            ink: self
                .background
                .as_deref()
                .filter(|_| self.color.is_none())
                .map(contrast),
        }
    }
}

fn render(figure: &Figure, send: Callback<Message>) -> Element {
    let snapshot = use_context::<Signal<Figure>>();
    use_effect(move || send.call(Message::FrameEvent(snapshot.read().frame())));
    draw(figure, "equation", figure.leader)
}

pub(super) fn draw(figure: &Figure, slot: &str, endpoint: Option<Point>) -> Element {
    let frame = figure.frame();
    let scale = figure.size * 4. / 33.;
    let color = figure
        .color
        .as_deref()
        .or(frame.ink)
        .unwrap_or("var(--text, currentColor)");
    let fill = if figure.outline {
        "transparent"
    } else {
        figure.background.as_deref().unwrap_or("transparent")
    };
    let stroke = if figure.outline {
        "var(--accent-bright)"
    } else if figure.border {
        color
    } else {
        "transparent"
    };
    let dash = if figure.outline {
        Some("4 3")
    } else {
        (figure.dotted && figure.border).then_some("1 2")
    };
    rsx! {
        g {
            if let Some(end) = endpoint.filter(|_| !figure.outline) {
                {leader(end, &frame, color)}
            }
            rect {
                "data-result-text-frame": "true",
                width: "{frame.width}",
                height: "{frame.height}",
                rx: "1",
                fill,
                stroke,
                stroke_dasharray: dash,
            }
            g {
                transform: "translate(4 4) scale({scale})",
                // Keep hits on the frame. The nested equation has its own
                // event boundary and would swallow the annotation's drag.
                pointer_events: "none",
                opacity: figure.outline.then_some("0"),
                g {
                    "data-rsx-slot": slot,
                    style: frame.ink.map(|ink| format!("--text: {ink}")),
                }
            }
        }
    }
}

fn leader([end_x, end_y]: Point, frame: &Frame, color: &str) -> Element {
    let start_x = if end_x > frame.width / 2. {
        frame.width
    } else {
        0.
    };
    let start_y = if end_y > frame.height / 2. {
        frame.height
    } else {
        0.
    };
    let angle = (end_y - start_y).atan2(end_x - start_x).to_degrees();
    rsx! {
        line {
            "data-result-text-leader": "true",
            pointer_events: "none",
            stroke: color,
            x1: "{start_x}",
            y1: "{start_y}",
            x2: "{end_x}",
            y2: "{end_y}",
        }
        path {
            "data-result-text-arrow": "true",
            pointer_events: "none",
            fill: color,
            d: "M0 0 L-8 -3 L-8 3 Z",
            transform: "translate({end_x} {end_y}) rotate({angle})",
        }
    }
}
