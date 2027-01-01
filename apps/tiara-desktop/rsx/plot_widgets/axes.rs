use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Direction {
    X,
    Y,
}

impl Direction {
    const fn key(self) -> &'static str {
        match self {
            Self::X => "x",
            Self::Y => "y",
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Independent text decorations and typeface properties."
)]
struct Font {
    family: String,
    size_points: f64,
    bold: bool,
    italic: bool,
    underline: bool,
    strikeout: bool,
    color: Option<String>,
}

impl Font {
    const fn pixels(&self) -> f64 {
        self.size_points * 4.0 / 3.0
    }

    fn style(&self, override_px: Option<f64>) -> String {
        let size =
            override_px.map_or_else(|| format!("{}pt", self.size_points), |px| format!("{px}px"));
        let weight = if self.bold { "bold" } else { "normal" };
        let slant = if self.italic { "italic" } else { "normal" };
        let decoration = match (self.underline, self.strikeout) {
            (true, true) => "underline line-through",
            (true, false) => "underline",
            (false, true) => "line-through",
            (false, false) => "none",
        };
        let family = self.family.replace(';', "");
        let fill = self
            .color
            .as_ref()
            .map_or_else(String::new, |color| format!(";fill:{color}"));
        format!(
            "font-family:{family};font-size:{size};font-weight:{weight};font-style:{slant};text-decoration:{decoration}{fill}"
        )
    }

    fn fit(&self, text: &str, width: f64) -> Option<f64> {
        let length = u32::try_from(text.encode_utf16().count()).unwrap_or(u32::MAX);
        (f64::from(length) * self.pixels() > width).then_some(width)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Fonts {
    axis_font: Font,
    number_font: Font,
}

#[derive(Deserialize)]
struct Tick {
    fraction: f64,
    label: String,
}

impl Tick {
    fn anchor(&self) -> &'static str {
        if self.fraction == 0.0 {
            "start"
        } else if self.fraction >= 1.0 {
            "end"
        } else {
            "middle"
        }
    }
}

#[derive(Deserialize)]
struct Labels {
    axis: Fonts,
    title: String,
    ticks: Vec<Tick>,
}

#[derive(Deserialize)]
pub(super) struct Axes {
    #[serde(rename = "box")]
    bounds: [f64; 4],
    x: Labels,
    y: Labels,
    grid: bool,
    show: bool,
}

crate::instrument_view!(PlotAxes, Axes, Direction, plot);

fn plot(view: &Axes, send: Callback<Direction>) -> Element {
    view.render(Some(send))
}

impl Axes {
    pub(super) fn compact(&self) -> Element {
        self.render(None)
    }

    fn render(&self, send: Option<Callback<Direction>>) -> Element {
        let [left, top, width, height] = self.bounds;
        let bottom = top + height;
        let x_style = self.x.axis.number_font.style(None);
        let y_style = self.y.axis.number_font.style(None);
        rsx! {
            if self.grid {
                g {
                    class: "result-grid",
                    for tick in &self.x.ticks {
                        path { d: "M{width.mul_add(tick.fraction, left)} {top}v{height}" }
                    }
                    for tick in &self.y.ticks {
                        path { d: "M{left} {height.mul_add(tick.fraction, top)}h{width}" }
                    }
                }
            }
            if self.show {
                g {
                    class: "result-axes",
                    path {
                        class: "plot-axis",
                        d: "M{left} {top}v{height}h{width}",
                    }
                    for tick in &self.x.ticks {
                        text {
                            "data-axis-tick": "x",
                            x: width.mul_add(tick.fraction, left),
                            y: bottom + 19.0,
                            text_anchor: tick.anchor(),
                            style: "{x_style}",
                            "{tick.label}"
                        }
                    }
                    for tick in &self.y.ticks {
                        text {
                            "data-axis-tick": "y",
                            x: left - 5.0,
                            y: height.mul_add(1.0 - tick.fraction, top),
                            text_anchor: "end",
                            style: "{y_style}",
                            "{tick.label}"
                        }
                    }
                    for (key, labels, offset) in [(Direction::X, &self.x, 38.0), (Direction::Y, &self.y, 55.0)] {
                        text {
                            "data-axis-title": key.key(),
                            x: left + width / 2.0,
                            y: bottom + offset,
                            text_anchor: "middle",
                            style: labels.axis.axis_font.style(None),
                            ondoubleclick: move |event| {
                                event.stop_propagation();
                                event.as_web_event().stop_propagation();
                                if let Some(send) = send {
                                    send.call(key);
                                }
                            },
                            "{labels.title}"
                        }
                    }
                }
            }
        }
    }
}

#[derive(Deserialize)]
struct Bindings {
    show: bool,
    scales: Vec<Scale>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Scale {
    key: Direction,
    binding: i32,
    id: Option<i64>,
    side: f64,
    line: f64,
    tick_width: f64,
    draw_grid: bool,
    #[serde(flatten)]
    labels: Labels,
}

#[derive(Serialize, Clone, Copy)]
struct EditCommand {
    binding: i32,
    key: Direction,
}

crate::instrument_view!(BindingAxes, Bindings, EditCommand, bindings);

fn bindings(view: &Bindings, send: Callback<EditCommand>) -> Element {
    rsx! {
        for scale in view.scales.iter().filter(|s| s.draw_grid) {
            g {
                class: "result-grid",
                "data-grid-axis": scale.id.map(|v| v.to_string()),
                for tick in &scale.labels.ticks {
                    if scale.key == Direction::Y {
                        path { d: "M78 {tick.fraction.mul_add(-310.0, 340.0)}h740" }
                    } else {
                        path { d: "M{tick.fraction.mul_add(740.0, 78.0)} 30v310" }
                    }
                }
            }
        }
        if view.show {
            for scale in &view.scales {
                {scale.render(send)}
            }
        }
    }
}

impl Scale {
    fn render(&self, send: Callback<EditCommand>) -> Element {
        let vertical = self.key == Direction::Y;
        let font = &self.labels.axis.number_font;
        let size = font.pixels();
        let intervals = u32::try_from(self.labels.ticks.len().saturating_sub(1))
            .unwrap_or(u32::MAX)
            .max(1);
        let spacing = 310.0 / f64::from(intervals);
        let number_style = font.style((vertical && spacing < size * 1.2).then_some(spacing / 1.2));
        let axis_font = &self.labels.axis.axis_font;
        let tick_space = if vertical { self.tick_width } else { size };
        let title_at = self
            .side
            .mul_add(tick_space + 13.0 + axis_font.pixels() / 2.0, self.line);
        let transform = if vertical {
            format!("translate({title_at} 185) rotate(-90)")
        } else {
            format!("translate(448 {title_at})")
        };
        let length = axis_font.fit(&self.labels.title, if vertical { 306.0 } else { 736.0 });
        let edit = EditCommand {
            binding: self.binding,
            key: self.key,
        };
        rsx! {
            g {
                class: "result-axes",
                "data-axis-id": self.id.map(|id| id.to_string()),
                "data-axis-binding": "{self.binding}",
                "data-axis-key": self.key.key(),
                onpointerdown: move |event| {
                    event.stop_propagation();
                    event.as_web_event().stop_propagation();
                },
                ondoubleclick: move |event| {
                    event.stop_propagation();
                    event.as_web_event().stop_propagation();
                    send.call(edit);
                },
                path {
                    class: "plot-axis",
                    d: if vertical { "M{self.line} 30v310" } else { "M78 {self.line}h740" },
                }
                for tick in &self.labels.ticks {
                    {self.tick(tick, &number_style)}
                }
                text {
                    "data-axis-title": self.key.key(),
                    dominant_baseline: "central",
                    text_anchor: "middle",
                    style: axis_font.style(None),
                    transform,
                    "textLength": length,
                    "lengthAdjust": length.map(|_| "spacingAndGlyphs"),
                    "{self.labels.title}"
                }
            }
        }
    }

    fn tick(&self, tick: &Tick, style: &str) -> Element {
        let font = &self.labels.axis.number_font;
        let (x, y, anchor, width) = if self.key == Direction::Y {
            (
                self.side.mul_add(6.0, self.line),
                tick.fraction.mul_add(-310.0, 340.0),
                if self.side < 0.0 { "end" } else { "start" },
                self.tick_width,
            )
        } else {
            (
                tick.fraction.mul_add(740.0, 78.0),
                self.side.mul_add(6.0 + font.pixels() / 2.0, self.line),
                tick.anchor(),
                if tick.anchor() == "middle" {
                    self.tick_width * 2.0
                } else {
                    self.tick_width
                },
            )
        };
        let length = font.fit(&tick.label, width);
        rsx! {
            text {
                "data-axis-tick": self.key.key(),
                x,
                y,
                text_anchor: anchor,
                dominant_baseline: "central",
                style: "{style}",
                "textLength": length,
                "lengthAdjust": length.map(|_| "spacingAndGlyphs"),
                "{tick.label}"
            }
        }
    }
}
