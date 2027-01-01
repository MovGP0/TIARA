use super::{count, markup::formatted, svg_point, units};
use crate::footprint_layers::arc;
use dioxus::prelude::*;
use serde::Deserialize;

type Point = [f64; 2];
type Color = [f64; 4];

fn color(value: Option<Color>) -> String {
    if let Some([red, green, blue, alpha]) = value
        && alpha != 0.0
    {
        return format!("rgba({red}, {green}, {blue}, {})", alpha / 255.0);
    }
    "currentColor".into()
}

#[derive(Deserialize)]
struct Stroke {
    width_nm: f64,
    color: Option<Color>,
    pattern: String,
}

#[derive(Deserialize)]
struct Fill {
    kind: String,
    rgba: Option<Color>,
}

#[derive(Deserialize)]
struct Label {
    value: String,
    at: Point,
    angle: f64,
    size_nm: Point,
    thickness_nm: Option<f64>,
    face: Option<String>,
    #[serde(default)]
    bold: bool,
    #[serde(default)]
    italic: bool,
    #[serde(default)]
    justify: Vec<String>,
    color: Option<Color>,
    box_size: Option<Point>,
    #[serde(default)]
    margins: [f64; 4],
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Geometry {
    Rectangle {
        start: Point,
        end: Point,
    },
    Circle {
        center: Point,
        radius_nm: f64,
    },
    Polyline {
        points: Vec<Point>,
    },
    Bezier {
        points: Vec<Point>,
    },
    Arc {
        start: Point,
        mid: Point,
        end: Point,
    },
    Text {
        label: Box<Label>,
    },
}

#[derive(Deserialize)]
pub(super) struct Graphic {
    geometry: Geometry,
    stroke: Stroke,
    fill: Fill,
}

fn point(value: &Point) -> String {
    let [x, y] = svg_point(*value);
    format!("{x},{y}")
}

impl Graphic {
    pub(super) fn background(&self) -> bool {
        self.fill.kind == "background"
    }

    pub(super) fn draw(&self) -> Element {
        let ink = color(self.stroke.color);
        let pen = units(if self.stroke.width_nm == 0.0 {
            152_400.0
        } else {
            self.stroke.width_nm
        });
        let stroke = if pen < 0.0 { "none" } else { ink.as_str() };
        let pattern: &[f64] = match self.stroke.pattern.as_str() {
            "dash" => &[6.0, 3.0],
            "dot" => &[1.0, 3.0],
            "dash_dot" => &[6.0, 3.0, 1.0, 3.0],
            "dash_dot_dot" => &[6.0, 3.0, 1.0, 3.0, 1.0, 3.0],
            _ => &[],
        };
        let dash = (!pattern.is_empty()).then(|| {
            pattern
                .iter()
                .map(|n| (n * pen).to_string())
                .collect::<Vec<_>>()
                .join(" ")
        });
        let background = self.background().then_some("");
        let fill = match self.fill.kind.as_str() {
            "background" => "#fff3c7".into(),
            "outline" => ink.clone(),
            "color" => color(self.fill.rgba),
            _ => "none".into(),
        };
        match &self.geometry {
            Geometry::Rectangle { start, end } => rsx! {
                rect {
                    stroke: stroke,
                    stroke_width: "{pen}",
                    stroke_dasharray: dash,
                    "data-library-background": background,
                    fill: "{fill}",
                    x: "{units(start[0].min(end[0]))}",
                    y: "{-units(start[1].max(end[1]))}",
                    width: "{units((end[0]-start[0]).abs())}",
                    height: "{units((end[1]-start[1]).abs())}",
                }
            },
            Geometry::Circle { center, radius_nm } => rsx! {
                circle {
                    stroke: stroke,
                    stroke_width: "{pen}",
                    stroke_dasharray: dash,
                    "data-library-background": background,
                    fill: "{fill}",
                    cx: "{units(center[0])}",
                    cy: "{-units(center[1])}",
                    r: "{units(*radius_nm)}",
                }
            },
            Geometry::Polyline { points } => rsx! {
                polyline {
                    stroke: stroke,
                    stroke_width: "{pen}",
                    stroke_dasharray: dash,
                    "data-library-background": background,
                    fill: "{fill}",
                    points: points.iter().map(point).collect::<Vec<_>>().join(" "),
                }
            },
            Geometry::Text { label } => {
                let [width, height] = label.box_size.unwrap_or_default().map(units);
                rsx! {
                    g {
                        transform: "translate({point(&label.at)}) rotate({-label.angle/10.0})",
                        if label.box_size.is_some() {
                            rect {
                                stroke: stroke,
                    stroke_width: "{pen}",
                    stroke_dasharray: dash,
                    "data-library-background": background,
                    fill: "{fill}",
                                width: "{width}",
                                height: "{height}",
                            }
                        }
                        {label.draw()}
                    }
                }
            }
            geometry => rsx! {
                path {
                    stroke: stroke,
                    stroke_width: "{pen}",
                    stroke_dasharray: dash,
                    "data-library-background": background,
                    fill: "{fill}",
                    d: geometry.path(),
                }
            },
        }
    }
}

impl Geometry {
    fn path(&self) -> String {
        match self {
            Self::Arc { start, mid, end } => {
                arc(svg_point(*start), svg_point(*mid), svg_point(*end))
            }
            Self::Bezier { points } => {
                points
                    .split_first()
                    .map_or_else(String::new, |(first, rest)| {
                        format!(
                            "M {} C {}",
                            point(first),
                            rest.iter().map(point).collect::<Vec<_>>().join(" ")
                        )
                    })
            }
            _ => String::new(),
        }
    }
}

impl Label {
    fn draw(&self) -> Element {
        let [width, height] = self.box_size.unwrap_or_default().map(units);
        let [left, top, right, bottom] = self.margins.map(units);
        let has = |name| self.justify.iter().any(|side| side == name);
        let (x, anchor) = if has("left") {
            (left, "start")
        } else if has("right") {
            (width - right, "end")
        } else {
            (left.midpoint(width - right), "middle")
        };
        let lines: Vec<_> = self.value.split('\n').collect();
        let last = count(lines.len() - 1);
        let (y, baseline, offset) = if has("top") {
            (top, "hanging", 0.0)
        } else if has("bottom") {
            (height - bottom, "auto", last)
        } else {
            (top.midpoint(height - bottom), "central", last / 2.0)
        };
        let [vertical, horizontal] = self.size_nm.map(units);
        let dy = vertical * 1.25;
        let aspect = if vertical > 0.0 && horizontal > 0.0 {
            horizontal / vertical
        } else {
            1.0
        };
        let weight = units(self.thickness_nm.unwrap_or_default());
        let ink = color(self.color);
        rsx! {
            text {
                transform: "translate({x} 0) scale({aspect} 1)",
                fill: "{ink}",
                font_size: "{dy}",
                font_weight: self.bold.then_some("bold"),
                stroke: (weight > 0.0).then_some(ink.as_str()),
                stroke_width: "{weight}",
                stroke_linejoin: "round",
                font_style: self.italic.then_some("italic"),
                font_family: self.face.as_deref(),
                text_anchor: anchor,
                dominant_baseline: baseline,
                for (i, line) in lines.into_iter().enumerate() {
                    tspan {
                        x: "0",
                        y: "{dy.mul_add(count(i)-offset, y)}",
                        {formatted(line)}
                    }
                }
            }
        }
    }
}
