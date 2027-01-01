use std::fmt::Write as _;

use dioxus::prelude::*;
use serde::Deserialize;

use super::{Layout, Pad, Part, Point, Side};
use crate::footprint_layers::{Drawing, mark};

crate::instrument_view!(LegendGraphic, Legend, (), legend_view);
crate::instrument_view!(PackageArtwork, Ink, (), ink_view);
crate::instrument_view!(BoardPrintArtwork, Output, (), output_view);

#[derive(Deserialize)]
pub(super) struct Legend {
    text: String,
    at: Point,
    height: f64,
    rotation: f64,
    mirrored: bool,
    layer: String,
}

fn legend_view(item: &Legend, _: Callback<()>) -> Element {
    legend(item)
}

fn legend(item: &Legend) -> Element {
    let [x, y] = item.at;
    let scale = if item.mirrored { -1 } else { 1 };
    rsx! {
        g {
            "data-legend-layer": "{item.layer}",
            transform: "translate({x} {y}) rotate({item.rotation}) scale({scale} 1)",
            text {
                fill: "currentColor",
                stroke: "none",
                text_anchor: "middle",
                "dominant-baseline": "central",
                font_family: "Arial, sans-serif",
                font_size: item.height,
                style: "white-space: pre",
                "{item.text}"
            }
        }
    }
}

#[derive(Deserialize)]
pub(super) struct Graphic {
    layer: String,
    drawing: Drawing,
}

#[derive(Deserialize)]
struct Ink {
    reference: String,
    graphics: Vec<Graphic>,
    layer: String,
}

fn ink_view(view: &Ink, _: Callback<()>) -> Element {
    ink(&view.reference, &view.graphics, &view.layer)
}

pub(super) fn ink(reference: &str, graphics: &[Graphic], layer: &str) -> Element {
    let source = match layer {
        "frontSilk" => "F.SilkS",
        "backSilk" => "B.SilkS",
        "frontAssembly" => "F.Fab",
        _ => "B.Fab",
    };
    rsx! {
        if graphics.iter().any(|graphic| graphic.layer == source) {
            g {
                "data-package-ink": "{reference}",
                "data-ink-layer": "{layer}",
                "pointer-events": "none",
                for graphic in graphics.iter().filter(|graphic| graphic.layer == source) {
                    {mark(&graphic.drawing, 0.0)}
                }
            }
        }
    }
}

#[derive(Clone, Copy, Deserialize)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "The print dialog independently switches each output layer"
)]
pub(super) struct Layers {
    pub silk: bool,
    pub assembly: bool,
    pub copper: bool,
    pub holes: bool,
    pub outline: bool,
    pub mirror: bool,
}

#[derive(Deserialize)]
struct Output {
    layout: Layout,
    side: Side,
    layers: Layers,
    mono: bool,
    #[serde(default)]
    board: bool,
}

fn output_view(view: &Output, _: Callback<()>) -> Element {
    artwork(&view.layout, view.side, view.layers, view.mono, view.board)
}

fn transform([x, y]: Point, rotation: f64) -> String {
    format!("translate({x} {y}) rotate({rotation})")
}

fn origin(part: &Part) -> String {
    transform(part.at.unwrap_or_default(), f64::from(part.rotation))
}

fn pad_shape(pad: &Pad, side: Side, hole: bool) -> Element {
    let face = pad
        .stack
        .as_ref()
        .filter(|_| !hole && side == Side::Back)
        .map(|stack| &stack.back);
    let [dx, dy] = face.map_or([0.0; 2], |f| f.offset);
    let [width, height] = if hole {
        pad.drill.unwrap_or_default()
    } else {
        face.map_or(pad.size, |f| f.size)
    };
    let shape = if hole {
        "oval"
    } else {
        face.map_or(pad.shape.as_str(), |f| f.shape.as_str())
    };
    let radius = match shape {
        "rect" => 0.0,
        "roundrect" => pad.radius.unwrap_or_default(),
        _ => width.min(height) / 2.0,
    };
    rsx! {
        rect {
            "data-pad": "{pad.number}",
            transform: "{transform(pad.at, pad.angle)}",
            x: dx - width / 2.0,
            y: dy - height / 2.0,
            width,
            height,
            rx: radius,
        }
    }
}

fn envelope(part: &Part) -> [f64; 4] {
    let (mut left, mut top) = (f64::INFINITY, f64::INFINITY);
    let (mut right, mut bottom) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    for pad in &part.pads {
        let [x, y] = pad.at;
        let [width, height] = pad.size;
        let (sin, cos) = pad.angle.to_radians().sin_cos();
        let radius = if matches!(pad.shape.as_str(), "oval" | "circle") {
            width.min(height) / 2.0
        } else {
            pad.radius.unwrap_or_default()
        };
        let dx = (width / 2.0 - radius).mul_add(
            cos.abs(),
            (height / 2.0 - radius).mul_add(sin.abs(), radius),
        );
        let dy = (width / 2.0 - radius).mul_add(
            sin.abs(),
            (height / 2.0 - radius).mul_add(cos.abs(), radius),
        );
        left = left.min(x - dx);
        right = right.max(x + dx);
        top = top.min(y - dy);
        bottom = bottom.max(y + dy);
    }
    [left, top, right - left, bottom - top]
}

fn assembly(part: &Part) -> Element {
    let [x, y, width, height] = envelope(part);
    let cx = x + width / 2.0;
    let cy = y + height / 2.0;
    let count = |s: &str| f64::from(u32::try_from(s.encode_utf16().count()).unwrap_or(u32::MAX));
    let size = 1.2_f64
        .min(height / 2.2)
        .min(width / count(&part.reference).max(2.0));
    let value_size = (size * 0.78).min(width / (count(&part.value) * 0.8).max(2.0));
    let value = !part.value.is_empty() && value_size >= 0.45 && height > 1.8;
    rsx! {
        g {
            "data-assembly": "{part.reference}",
            font_family: "Arial, sans-serif",
            text_anchor: "middle",
            "dominant-baseline": "central",
            if !part.graphics.iter().any(|graphic| graphic.layer == "F.Fab") {
                rect {
                    x,
                    y,
                    width,
                    height,
                    fill: "none",
                    stroke: "currentColor",
                    stroke_width: "0.11",
                    stroke_dasharray: "0.5 0.18",
                }
            }
            if let Some(pin) = part.pads.iter().find(|pad| pad.number == "1") {
                g {
                    "data-pin-one": "{part.reference}",
                    transform: "{transform(pin.at, pin.angle)}",
                    path {
                        d: "M-0.85 -0.85 H-0.12 L-0.85 -0.12 Z",
                        transform: "scale({pin.size[0].min(pin.size[1]) / 2.0})",
                        fill: "currentColor",
                        stroke: "white",
                        stroke_width: "0.1",
                    }
                }
            }
            g {
                transform: "translate({cx} {cy})",
                fill: "currentColor",
                stroke: "white",
                stroke_width: size * 0.16,
                "paint-order": "stroke",
                text {
                    y: if value { -size * 0.48 } else { 0.0 },
                    font_size: size,
                    font_weight: "bold",
                    "{part.reference}"
                }
                if value {
                    text {
                        y: size * 0.55,
                        font_size: value_size,
                        "{part.value}"
                    }
                }
            }
        }
    }
}

fn points(line: &[Point]) -> String {
    let mut result = String::new();
    for [x, y] in line {
        let _ = write!(result, "{x},{y} ");
    }
    result
}

fn copper(layout: &Layout, side: Side, color: &str) -> Element {
    let layer = if side == Side::Front { "F.Cu" } else { "B.Cu" };
    rsx! {
        g {
            "data-output": "copper",
            fill: "{color}",
            for track in &layout.tracks {
                if track.layer.unwrap_or(Side::Front) == side {
                    polyline {
                        "data-net": "{track.net}",
                        points: "{points(&track.points)}",
                        fill: "none",
                        stroke: "{color}",
                        stroke_width: track.width,
                        stroke_linecap: "round",
                        stroke_linejoin: "round",
                    }
                }
            }
            for part in layout.parts.iter().filter(|part| part.at.is_some()) {
                g {
                    "data-package": "{part.reference}",
                    transform: "{origin(part)}",
                    for pad in &part.pads {
                        if pad.kind != "np_thru_hole" && pad.layers.iter().any(|item| item == "*.Cu" || item == layer) {
                            {pad_shape(pad, side, false)}
                        }
                    }
                }
            }
        }
    }
}

pub(super) fn artwork(
    layout: &Layout,
    side: Side,
    layers: Layers,
    mono: bool,
    board: bool,
) -> Element {
    let parts: Vec<_> = layout
        .parts
        .iter()
        .filter(|part| part.at.is_some())
        .collect();
    let copper_color = if board {
        "#d9aa63"
    } else if mono {
        "black"
    } else if side == Side::Front {
        "#b7522a"
    } else {
        "#23689b"
    };
    let assembly_color = if board {
        "#a3f4fd"
    } else if mono {
        "black"
    } else {
        "#263970"
    };
    let silk_color = if board { "white" } else { "black" };
    let silk = format!("{}Silk", side.label());
    let fab = format!("{}Assembly", side.label());
    let mirror = layers
        .mirror
        .then(|| format!("translate({} 0) scale(-1 1)", layout.width));
    rsx! {
        g {
            "data-artwork": "{side.label()}",
            transform: mirror,
            if layers.copper { {copper(layout, side, copper_color)} }
            if layers.holes {
                g {
                    "data-output": "holes",
                    fill: if board { "#101a26" } else { "white" },
                    stroke: "black",
                    stroke_width: "0.08",
                    for part in &parts {
                        g {
                            transform: "{origin(part)}",
                            for pad in part.pads.iter().filter(|pad| pad.drill.is_some()) {
                                {pad_shape(pad, side, true)}
                            }
                        }
                    }
                }
            }
            if layers.silk {
                g {
                    "data-output": "silk",
                    color: "{silk_color}",
                    for part in &parts {
                        g {
                            transform: "{origin(part)}",
                            {ink(&part.reference, &part.graphics, &silk)}
                        }
                    }
                }
            }
            if layers.assembly {
                g {
                    "data-output": "assembly",
                    color: "{assembly_color}",
                    for part in &parts {
                        g {
                            transform: "{origin(part)}",
                            {ink(&part.reference, &part.graphics, &fab)}
                            if side == Side::Front && !part.pads.is_empty() {
                                {assembly(part)}
                            }
                        }
                    }
                }
            }
            for item in &layout.legends {
                if (item.layer == silk && layers.silk) || (item.layer == fab && layers.assembly) {
                    g {
                        color: if item.layer == silk { silk_color } else { assembly_color },
                        {legend(item)}
                    }
                }
            }
            if layers.outline {
                rect {
                    "data-output": "outline",
                    width: layout.width,
                    height: layout.height,
                    stroke: "black",
                    stroke_width: "0.12",
                    fill: "none",
                }
            }
        }
    }
}
