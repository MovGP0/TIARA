//! Digital result diagrams. The shared archive table and editable SVG overlays
//! remain owned by their existing hosts.
use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt::Write as _;

crate::instrument_view!(DigitalResults, Snapshot, DigitalCommand, render);

#[derive(Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum DigitalCommand {
    Axis,
    Lane { index: usize },
    Activate { kind: Cursor },
    Place { time: f64 },
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Cursor {
    A,
    B,
}

impl Cursor {
    const fn title(self) -> &'static str {
        match self {
            Self::A => "A",
            Self::B => "B",
        }
    }
}

#[derive(Deserialize)]
struct Positions {
    active: Cursor,
    a: Option<f64>,
    b: Option<f64>,
}

impl Positions {
    const fn time(&self, cursor: Cursor) -> Option<f64> {
        match cursor {
            Cursor::A => self.a,
            Cursor::B => self.b,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Independent font decorations"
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
    // Default black ink follows the screen theme. Custom inks stay unchanged.
    fn themed(&self) -> Option<&'static str> {
        (self.color.as_deref() == Some("#000000")).then_some("true")
    }

    fn css(&self) -> String {
        let decoration = match (self.underline, self.strikeout) {
            (true, true) => "underline line-through",
            (true, false) => "underline",
            (false, true) => "line-through",
            (false, false) => "none",
        };
        let mut style = format!(
            "font-family:{};font-size:{}pt;font-weight:{};font-style:{};text-decoration:{decoration}",
            self.family.replace([';', '{', '}'], ""),
            self.size_points,
            if self.bold { "bold" } else { "normal" },
            if self.italic { "italic" } else { "normal" }
        );
        if let Some(color) = &self.color {
            let _ = write!(style, ";fill:{color}");
        }
        style
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TimeScale {
    title: String,
    scale: String,
    number_font: Font,
    axis_font: Font,
}

impl TimeScale {
    fn title(&self) -> &str {
        if self.title.is_empty() {
            "Time"
        } else {
            &self.title
        }
    }
}

#[derive(Deserialize)]
struct Tick {
    fraction: f64,
    width: f64,
    label: String,
}

#[derive(Deserialize)]
struct Transition {
    time: f64,
    value: String,
}

#[derive(Deserialize)]
struct DisplayValue {
    value: String,
    readout: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Pen {
    title: String,
    color: Option<String>,
    line_style: String,
    line_width: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Lane {
    events: Vec<Transition>,
    members: Vec<String>,
    values: HashMap<String, DisplayValue>,
    style: Pen,
    dash: Option<String>,
    caption: Option<Font>,
    state_font: Option<Font>,
    y_axis: Option<usize>,
    editable: bool,
    visible: bool,
    selected: bool,
}

impl Lane {
    fn readout(&self, time: f64) -> &str {
        self.events
            .partition_point(|event| event.time <= time)
            .checked_sub(1)
            .and_then(|i| self.events.get(i))
            .filter(|event| !event.value.is_empty())
            .and_then(|event| self.values.get(&event.value))
            .map_or("—", |v| v.readout.as_str())
    }

    fn label(&self) -> String {
        if self.members.is_empty() {
            self.style.title.clone()
        } else {
            format!("{} ({})", self.style.title, self.members.join(", "))
        }
    }

    fn caption(&self) -> String {
        let title = &self.style.title;
        if title.chars().count() > 18 {
            format!("{}…", title.chars().take(17).collect::<String>())
        } else {
            title.clone()
        }
    }
}

#[derive(Deserialize)]
struct Bounds {
    left: f64,
    right: f64,
    top: f64,
    bottom: f64,
    width: f64,
    height: f64,
}

impl Bounds {
    fn x(&self, fraction: f64) -> f64 {
        fraction.mul_add(self.right - self.left, self.left)
    }

    fn center(&self, tick: &Tick) -> f64 {
        self.x(tick.fraction)
            .min(self.width - tick.width / 2.0 - 3.0)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Independent diagram display switches"
)]
struct Snapshot {
    clip: String,
    focusable: bool,
    cursors: bool,
    axes: bool,
    grid: bool,
    positions: Positions,
    ticks: Vec<Tick>,
    axis: TimeScale,
    lanes: Vec<Lane>,
    lower: f64,
    upper: f64,
    first: f64,
    last: f64,
    pixel_ratio: f64,
    bounds: Bounds,
}

impl Snapshot {
    fn x(&self, time: f64) -> f64 {
        let value = if self.axis.scale == "logarithmic" {
            time.log10()
        } else {
            time
        };
        self.bounds
            .x((value - self.first) / (self.last - self.first))
    }

    fn step(&self, key: &Key) -> Option<f64> {
        let current = self.positions.time(self.positions.active);
        let times = self
            .lanes
            .iter()
            .flat_map(|lane| &lane.events)
            .map(|event| event.time)
            .filter(|&time| (self.lower..=self.upper).contains(&time));
        match key {
            Key::Home => Some(self.lower),
            Key::End => Some(self.upper),
            Key::ArrowRight => Some(
                times
                    .filter(|&t| current.is_none_or(|x| t > x))
                    .fold(self.upper, f64::min),
            ),
            Key::ArrowLeft => Some(
                times
                    .filter(|&t| current.is_none_or(|x| t < x))
                    .fold(self.lower, f64::max),
            ),
            _ => None,
        }
    }
}

fn axes(view: &Snapshot, send: Callback<DigitalCommand>) -> Element {
    let b = &view.bounds;
    let font = &view.axis.number_font;
    let title = view.axis.title();
    let title_font = &view.axis.axis_font;
    // Reserve room for the last label without shifting any grid lines.
    let limit = view
        .ticks
        .last()
        .map_or(b.width, |tick| b.center(tick) - tick.width / 2.0);
    let mut end = 0.0;
    let ticks = view.ticks.iter().enumerate().map(|(index, tick)| {
        let center = b.center(tick);
        let half = tick.width / 2.0;
        let fits =
            center - half >= end && (index + 1 == view.ticks.len() || center + half + 4.0 <= limit);
        if fits {
            end = center + half + 4.0;
        }
        (b.x(tick.fraction), center, fits, &tick.label)
    });
    rsx! {
        for (x, center, fits, label) in ticks {
            g {
                if view.grid {
                    line {
                        class: "digital-grid",
                        x1: x,
                        x2: x,
                        y1: b.top,
                        y2: b.bottom,
                    }
                }
                if view.axes && fits {
                    text {
                        "data-axis-tick": "x",
                        x: center,
                        y: b.bottom + 16.0,
                        text_anchor: "middle",
                        "data-timing-default": font.themed(),
                        style: font.css(),
                        "{label}"
                    }
                }
            }
        }
        if view.axes {
            line {
                class: "digital-grid",
                x1: b.left,
                x2: b.right,
                y1: b.bottom,
                y2: b.bottom,
            }
            text {
                "data-axis-title": "x",
                x: b.left.midpoint(b.right),
                y: b.bottom + 34.0,
                text_anchor: "middle",
                "data-timing-default": title_font.themed(),
                style: title_font.css(),
                ondoubleclick: move |_| send.call(DigitalCommand::Axis),
                "{title}"
            }
        }
    }
}

fn level(y: f64, value: &str) -> f64 {
    match value {
        "1" => y - 11.0,
        "0" => y + 11.0,
        _ => y,
    }
}

fn geometry<'a>(view: &Snapshot, lane: &'a Lane, y: f64) -> (String, Vec<(f64, &'a str)>) {
    let mut path = String::new();
    let mut labels = Vec::new();
    let bus = !lane.members.is_empty();
    // Start with the preceding hold and preserve every transition on the left edge.
    let start = lane
        .events
        .partition_point(|e| e.time < view.lower)
        .saturating_sub(1);
    for (i, event) in lane.events.iter().enumerate().skip(start) {
        if event.time > view.upper {
            break;
        }
        let next = lane.events.get(i + 1);
        let from = view.x(event.time.max(view.lower));
        let to = view.x(next.map_or(view.upper, |e| e.time.min(view.upper)));
        let value = lane
            .values
            .get(&event.value)
            .map_or(event.value.as_str(), |v| v.value.as_str());
        if !path.is_empty() {
            path.push(' ');
        }
        if bus {
            let tip = 4.0_f64.min((to - from) / 2.0);
            let left = from + tip;
            let right = to - tip;
            let _ = write!(
                path,
                "M{from},{y} L{left},{} H{right} L{to},{y} L{right},{} H{left} Z",
                y - 11.0,
                y + 11.0
            );
        } else {
            let _ = write!(path, "M{from},{} H{to}", level(y, value));
            if let Some(next) = next.filter(|e| e.time <= view.upper) {
                let _ = write!(path, " V{}", level(y, &next.value));
            }
        }
        let length = u32::try_from(value.encode_utf16().count()).unwrap_or(u32::MAX);
        if (bus || !matches!(value, "0" | "1")) && to - from > f64::from(length).mul_add(7.0, 4.0) {
            labels.push((from.midpoint(to), value));
        }
    }
    (path, labels)
}

fn waveform(view: &Snapshot, lane: &Lane, y: f64) -> Element {
    let (path, labels) = geometry(view, lane, y);
    let pen = &lane.style;
    let hairline = pen.line_width == 0.0;
    let width = if hairline {
        view.pixel_ratio.recip()
    } else {
        pen.line_width
    };
    let clear = pen.line_style == "clear";
    let themed = pen
        .color
        .as_ref()
        .is_some_and(|c| c.eq_ignore_ascii_case("#0048a0"));
    let font = lane.state_font.as_ref();
    let label_y = if lane.members.is_empty() {
        y - 4.0
    } else {
        y + 4.0
    };
    rsx! {
        g {
            class: "digital-waveform",
            "data-timing-default": themed.then_some("true"),
            "aria-label": lane.label(),
            style: pen.color.as_ref().map(|color| format!("color:{color}")),
            path {
                d: "{path}",
                fill: "none",
                stroke: if clear { "none" } else { "currentColor" },
                stroke_width: width,
                stroke_dasharray: lane.dash.as_deref(),
                vector_effect: hairline.then_some("non-scaling-stroke"),
            }
            if lane.selected && !clear {
                path {
                    d: "{path}",
                    class: "result-selection",
                    stroke_width: width + 2.0,
                }
            }
            for (position, value) in labels {
                text {
                    x: position,
                    y: label_y,
                    text_anchor: "middle",
                    "data-timing-default": font.and_then(Font::themed),
                    style: font.map(Font::css),
                    "{value}"
                }
            }
        }
    }
}

fn lane_row(view: &Snapshot, index: usize, lane: &Lane, send: Callback<DigitalCommand>) -> Element {
    let editable = lane.editable;
    let caption = lane.caption.as_ref();
    let number = u32::try_from(index).unwrap_or_default();
    let count = u32::try_from(view.lanes.len()).unwrap_or(1);
    let spacing = (view.bounds.bottom - view.bounds.top) / f64::from(count);
    let y = (f64::from(number) + 0.5).mul_add(spacing, view.bounds.top);
    let title = &lane.style.title;
    rsx! {
        g {
            class: "color-{index % 8}",
            text {
                x: view.bounds.left - 8.0,
                y: y + 4.0,
                text_anchor: "end",
                "data-timing-default": caption.and_then(Font::themed),
                style: caption.map(Font::css),
                "data-lane-axis": lane.y_axis.map(|id| id.to_string()),
                role: editable.then_some("button"),
                "tabindex": editable.then_some("0"),
                "aria-label": editable.then(|| format!("Axis properties for lane {}, {title}", index + 1)),
                ondoubleclick: move |_| {
                    if editable {
                        send.call(DigitalCommand::Lane { index });
                    }
                },
                onkeydown: move |event| {
                    let key = event.key();
                    if editable && (key == Key::Enter || key == Key::Character(" ".into())) {
                        event.prevent_default();
                        event.stop_propagation();
                        send.call(DigitalCommand::Lane { index });
                    }
                },
                title { "{title}" }
                {lane.caption()}
            }
            if lane.visible {
                g {
                    clip_path: "url(#{view.clip})",
                    {waveform(view, lane, y)}
                }
            }
        }
    }
}

fn readout(view: &Snapshot, kind: Cursor, send: Callback<DigitalCommand>) -> Element {
    let name = kind.title();
    let title = view.axis.title();
    rsx! {
        section {
            class: "result-readout",
            aria_label: "Cursor {name} readout",
            button {
                aria_pressed: (view.positions.active == kind).to_string(),
                onclick: move |_| send.call(DigitalCommand::Activate { kind }),
                "Cursor {name}"
            }
            if let Some(time) = view.positions.time(kind) {
                dl {
                    dt { "{title}" }
                    dd { "{time}" }
                    for lane in &view.lanes {
                        div {
                            dt { "{lane.style.title}" }
                            dd { {lane.readout(time)} }
                        }
                    }
                }
            } else {
                p { "Click the waveform or use the arrow keys to place the cursor." }
            }
        }
    }
}

fn difference(a: f64, b: f64) -> String {
    format!("{:.9e}", b - a)
        .parse::<f64>()
        .unwrap_or(b - a)
        .to_string()
}

fn render(view: &Snapshot, send: Callback<DigitalCommand>) -> Element {
    let b = &view.bounds;
    let current = use_context::<Signal<Snapshot>>();
    rsx! {
        svg {
            "aria-label": "Digital waveforms",
            role: "img",
            view_box: "0 0 {b.width} {b.height}",
            "data-result-canvas": view.focusable.then_some("true"),
            "tabindex": view.focusable.then_some("0"),
            onkeydown: move |event| {
                let snapshot = current.peek();
                if snapshot.cursors && !event.as_web_event().default_prevented()
                    && let Some(time) = snapshot.step(&event.key())
                {
                    event.prevent_default();
                    send.call(DigitalCommand::Place { time });
                }
            },
            defs {
                clipPath {
                    id: "{view.clip}",
                    rect {
                        x: b.left,
                        y: b.top,
                        width: b.right - b.left,
                        height: b.bottom - b.top,
                    }
                }
            }
            {axes(view, send)}
            for (index, lane) in view.lanes.iter().enumerate() {
                {lane_row(view, index, lane, send)}
            }
            g { "data-rsx-slot": "markers" }
            g { "data-rsx-slot": "figures" }
            g { "data-rsx-slot": "text" }
        }
        if view.cursors {
            div {
                class: "result-cursors",
                aria_label: "Cursor controls",
                {readout(view, Cursor::A, send)}
                {readout(view, Cursor::B, send)}
                if let (Some(a), Some(b)) = (view.positions.a, view.positions.b) {
                    section {
                        class: "result-readout",
                        aria_label: "Cursor differences",
                        strong { "B − A" }
                        dl {
                            dt { "Δt [s]" }
                            dd { {difference(a, b)} }
                        }
                    }
                }
            }
        }
    }
}
