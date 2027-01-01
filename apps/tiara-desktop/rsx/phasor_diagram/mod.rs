//! Complex-plane result vectors, movable origins and screen-sized angle arcs.
use std::{collections::BTreeMap, f64::consts::TAU};

use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::{Deserialize, Serialize};
use wasm_bindgen::{JsCast, JsValue};

type Point = [f64; 2];
type Styles = BTreeMap<usize, Style>;
const WIDTH: f64 = 680.0;
const HEIGHT: f64 = 432.0;
const ORIGIN: Point = [0.0; 2];

#[derive(Deserialize)]
struct Diagram {
    frequency: f64,
    basis: String,
    vectors: Vec<Vector>,
}

#[derive(Deserialize)]
struct Vector {
    name: String,
    unit: String,
    real: f64,
    imaginary: f64,
    amplitude: f64,
    phase: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Style {
    name: String,
    head: String,
    color: Option<String>,
    #[serde(rename = "lineStyle")]
    pattern: String,
    line_width: f64,
    arc: Angle,
}

#[derive(Deserialize)]
pub struct Angle {
    target: Option<usize>,
    sweep: String,
    radius: f64,
}

#[derive(Deserialize)]
struct Table {
    diagram: Diagram,
    styles: Styles,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Drawing {
    Line,
    Circle,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct View {
    diagram: Diagram,
    styles: Styles,
    offsets: BTreeMap<usize, Point>,
    labels: BTreeMap<usize, String>,
    show_axes: bool,
    marker: String,
    pen_width: f64,
    pixels: f64,
    drawing: Option<Drawing>,
    auto_label: bool,
    canvas_tools: bool,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum DiagramCommand {
    Projection {
        width: f64,
        height: f64,
        scale: f64,
    },
    Offset {
        index: usize,
        offset: Point,
    },
    Edit {
        index: usize,
    },
    Focus {
        index: usize,
    },
    Label {
        index: usize,
    },
    Menu {
        index: Option<usize>,
        position: Option<Point>,
    },
}

crate::instrument_view!(PhasorDiagram, View, DiagramCommand, render);
crate::instrument_view!(PhasorTable, Table, (), table);

thread_local! {
    static FORMAT: js_sys::Function = {
        let options = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&options, &"maximumSignificantDigits".into(), &7.into());
        js_sys::Intl::NumberFormat::new(&js_sys::Array::new(), &options).format()
    };
}

fn number(value: f64) -> String {
    FORMAT.with(|format| {
        format
            .call1(&JsValue::UNDEFINED, &value.into())
            .ok()
            .and_then(|result| result.as_string())
            .unwrap_or_else(|| value.to_string())
    })
}

fn phase(value: Option<f64>) -> String {
    value.map_or_else(|| "—".into(), |v| format!("{}°", number(v)))
}

fn name<'a>(styles: &'a Styles, index: usize, vector: &'a Vector) -> &'a str {
    styles.get(&index).map_or(&vector.name, |style| &style.name)
}

fn table(view: &Table, _: Callback<()>) -> Element {
    rsx! {
        div {
            class: "run-results",
            table {
                aria_label: "Phasor values",
                thead {
                    tr {
                        for heading in ["Vector", "Real part", "Imaginary part", "Amplitude", "Phase", "Unit"] {
                            th { scope: "col", "{heading}" }
                        }
                    }
                }
                tbody {
                    for (index, vector) in view.diagram.vectors.iter().enumerate() {
                        tr {
                            th {
                                scope: "row",
                                {name(&view.styles, index, vector)}
                            }
                            for value in [vector.real, vector.imaginary, vector.amplitude] {
                                td {
                                    title: "{value}",
                                    {number(value)}
                                }
                            }
                            td {
                                title: vector.phase.map(|v| v.to_string()),
                                {phase(vector.phase)}
                            }
                            td { "{vector.unit}" }
                        }
                    }
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Drag {
    pointer: i32,
    index: usize,
    cursor: Point,
    original: Point,
    offset: Point,
    scale: f64,
}

#[derive(Clone, Copy)]
struct Segment {
    start: Point,
    end: Point,
    direction: Point,
}

struct Plot {
    normalization: f64,
    segments: Vec<Segment>,
    scale: f64,
}

impl Plot {
    fn new(view: &View, drag: Option<Drag>) -> Self {
        let maximum = view
            .diagram
            .vectors
            .iter()
            .map(|v| v.amplitude)
            .fold(0.0, f64::max);
        let normalization = if maximum > 0.0 { maximum } else { 1.0 };
        let mut spans = [1.0_f64; 2];
        let segments = view
            .diagram
            .vectors
            .iter()
            .enumerate()
            .map(|(index, v)| {
                let start = drag.filter(|d| d.index == index).map_or_else(
                    || view.offsets.get(&index).copied().unwrap_or(ORIGIN),
                    |d| d.offset,
                );
                let direction = [v.real / normalization, v.imaginary / normalization];
                let end = [start[0] + direction[0], start[1] + direction[1]];
                for axis in 0..2 {
                    spans[axis] = spans[axis].max(start[axis].abs()).max(end[axis].abs());
                }
                Segment {
                    start,
                    end,
                    direction,
                }
            })
            .collect();
        Self {
            normalization,
            segments,
            scale: drag.map_or_else(|| (290.0 / spans[0]).min(172.0 / spans[1]), |d| d.scale),
        }
    }

    fn project(&self, [x, y]: Point) -> Point {
        [
            x.mul_add(self.scale, WIDTH / 2.0),
            y.mul_add(-self.scale, HEIGHT / 2.0),
        ]
    }

    fn ends(&self, index: usize) -> [Point; 2] {
        let segment = self.segments[index];
        [self.project(segment.start), self.project(segment.end)]
    }

    fn moved(&self, drag: Drag, cursor: Point, pixels: f64) -> Point {
        let [dx, dy] = difference(cursor, drag.cursor);
        if dx.hypot(dy) < 3.0 {
            return drag.original;
        }
        let offset = [
            drag.original[0] + dx / pixels / drag.scale,
            drag.original[1] - dy / pixels / drag.scale,
        ];
        let direction = self.segments[drag.index].direction;
        let targets = self
            .segments
            .iter()
            .enumerate()
            .filter(|(index, _)| *index != drag.index)
            .flat_map(|(_, segment)| [segment.start, segment.end]);
        snap(
            offset,
            direction,
            std::iter::once(ORIGIN).chain(targets),
            12.0 / drag.scale,
        )
    }
}

pub fn snap(
    offset: Point,
    direction: Point,
    targets: impl Iterator<Item = Point>,
    mut distance: f64,
) -> Point {
    let mut nearest = offset;
    for target in targets {
        for start in [target, difference(target, direction)] {
            let [x, y] = difference(start, offset);
            let gap = x.hypot(y);
            if gap < distance {
                nearest = start;
                distance = gap;
            }
        }
    }
    nearest
}

pub const fn difference([x, y]: Point, [a, b]: Point) -> Point {
    [x - a, y - b]
}

#[derive(Serialize)]
pub struct ArcGeometry {
    path: String,
    label: Point,
    degrees: f64,
}

pub fn angle_arc(
    [start, end]: [Point; 2],
    [a, b]: [Point; 2],
    pixels: f64,
    arc: &Angle,
) -> Option<ArcGeometry> {
    let [center, tip, other, other_tip] = [
        [start, end, a, b],
        [end, start, a, b],
        [end, start, b, a],
        [start, end, b, a],
    ]
    .into_iter()
    .find(|[c, _, d, _]| {
        difference(*c, *d)
            .iter()
            .all(|gap| (gap * pixels).abs() < 4.0)
    })?;
    let [dx, dy] = difference(tip, center);
    let [ex, ey] = difference(other_tip, other);
    if (dx == 0.0 && dy == 0.0) || (ex == 0.0 && ey == 0.0) {
        return None;
    }
    let first = dy.atan2(dx);
    let turn = ey.atan2(ex) - first;
    let shortest = turn.sin().atan2(turn.cos());
    let angle = if arc.sweep == "bigger" {
        shortest + if shortest > 0.0 { -TAU } else { TAU }
    } else {
        shortest
    };
    let radius = arc.radius / pixels;
    let point = |angle: f64, length: f64| {
        [
            angle.cos().mul_add(length, center[0]),
            angle.sin().mul_add(length, center[1]),
        ]
    };
    // Two half-arcs also draw the full circle when the rays coincide.
    let middle = first + angle / 2.0;
    let [x, y] = point(first, radius);
    let [mx, my] = point(middle, radius);
    let [tx, ty] = point(first + angle, radius);
    let flag = u8::from(angle > 0.0);
    let part = format!("A{radius},{radius} 0 0 {flag}");
    Some(ArcGeometry {
        path: format!("M{x},{y} {part} {mx},{my} {part} {tx},{ty}"),
        label: point(middle, radius + 12.0 / pixels),
        degrees: angle.abs().to_degrees(),
    })
}

type SendCommand = Callback<DiagramCommand>;

fn readout(view: &View, inspected: Option<usize>) -> String {
    match view.drawing {
        Some(Drawing::Line) => {
            "Click to place vertices. Right-click or press Escape to finish.".into()
        }
        Some(Drawing::Circle) => "Drag between opposite corners.".into(),
        None if view.auto_label => "Select a vector to label.".into(),
        None => inspected
            .filter(|&i| i < view.diagram.vectors.len())
            .map_or_else(
                || {
                    let basis = if view.diagram.basis == "sine" {
                        "Sine"
                    } else {
                        "Cosine"
                    };
                    format!("{} Hz · {basis} basis", number(view.diagram.frequency))
                },
                |index| description(view, index),
            ),
    }
}

fn render(view: &View, send: SendCommand) -> Element {
    let drag = use_signal(|| None);
    let inspected = use_signal(|| None);
    let plot = Plot::new(view, drag());
    let scale = plot.scale;
    use_effect(use_reactive((&scale,), move |(scale,)| {
        send.call(DiagramCommand::Projection {
            width: WIDTH,
            height: HEIGHT,
            scale,
        });
    }));
    let canvas = view.canvas_tools && view.drawing.is_none() && !view.auto_label;
    let readout = readout(view, inspected());
    let actions = Actions {
        send,
        drag,
        inspected,
        snapshot: use_context(),
    };
    rsx! {
        figure {
            class: "phasor-figure",
            aria_label: "Phasor Diagram",
            svg {
                class: "phasor-diagram result-canvas",
                class: if view.auto_label { "is-auto-labelling" },
                view_box: "0 0 {WIDTH} {HEIGHT}",
                "aria-label": "Complex phasor vectors",
                "tabindex": "0",
                "data-result-canvas": "true",
                oncontextmenu: move |event| {
                    let native = event.as_web_event();
                    if canvas && !in_layer(native.target()) {
                        event.prevent_default();
                        send.call(DiagramCommand::Menu {
                            index: None,
                            position: Some([f64::from(native.client_x()), f64::from(native.client_y())]),
                        });
                    }
                },
                onkeydown: move |event| {
                    let target = event.as_web_event().target().and_then(|el| el.dyn_into::<web_sys::Element>().ok());
                    if canvas && target.is_some_and(|el| el.has_attribute("data-result-canvas")) && menu_key(&event) {
                        event.prevent_default();
                        send.call(DiagramCommand::Menu { index: None, position: None });
                    }
                },
                defs {
                    for head in ["open", "closed"] {
                        marker {
                            id: "{view.marker}-{head}",
                            view_box: "-1 -1 12 12",
                            "refX": "10",
                            "refY": "5",
                            "markerWidth": "12",
                            "markerHeight": "12",
                            orient: "auto",
                            "markerUnits": "userSpaceOnUse",
                            path {
                                d: if head == "closed" { "M0 2 L10 5 0 8 Z" } else { "M0 2 L10 5 0 8" },
                                fill: "none",
                                stroke: "context-stroke",
                            }
                        }
                    }
                }
                if view.show_axes { {axes(&plot)} }
                for index in 0..plot.segments.len() {
                    {arc(view, &plot, index)}
                }
                for index in 0..plot.segments.len() {
                    {vector(view, &plot, index, actions)}
                }
                g { "data-rsx-slot": "layers" }
            }
            figcaption {
                class: "phasor-readout",
                role: "status",
                "{readout}"
            }
            div { "data-rsx-slot": "dialogs" }
        }
    }
}

fn in_layer(target: Option<web_sys::EventTarget>) -> bool {
    target
        .and_then(|el| el.dyn_into::<web_sys::Element>().ok())
        .is_some_and(|el| {
            el.closest("[data-rsx-slot='layers']")
                .ok()
                .flatten()
                .is_some()
        })
}

fn axes(plot: &Plot) -> Element {
    rsx! {
        g {
            "aria-label": "Complex axes",
            class: "phasor-axes",
            line { x1: "20", y1: "216", x2: "660", y2: "216" }
            line { x1: "340", y1: "20", x2: "340", y2: "412" }
            text { x: "658", y: "203", text_anchor: "end", "Real part" }
            text { x: "348", y: "25", "Imaginary part" }
            for tick in [-1.0, -0.5, 0.5, 1.0] {
                {
                    let [x, y] = plot.project([tick, tick]);
                    let label = number(tick * plot.normalization);
                    rsx! {
                        g {
                            line { x1: x, y1: "212", x2: x, y2: "220" }
                            text { x, y: "233", text_anchor: "middle", "{label}" }
                            line { x1: "336", y1: y, x2: "344", y2: y }
                            text { x: "331", y: y + 4.0, text_anchor: "end", "{label}" }
                        }
                    }
                }
            }
        }
    }
}

fn arc(view: &View, plot: &Plot, index: usize) -> Element {
    let Some(style) = view.styles.get(&index) else {
        return rsx! {};
    };
    let Some(target) = style.arc.target.filter(|&t| t < plot.segments.len()) else {
        return rsx! {};
    };
    let Some(geometry) = angle_arc(plot.ends(index), plot.ends(target), view.pixels, &style.arc)
    else {
        return rsx! {};
    };
    let other = name(&view.styles, target, &view.diagram.vectors[target]);
    let [x, y] = geometry.label;
    let degrees = format!("{}°", number(geometry.degrees));
    rsx! {
        g {
            "data-vector-arc": "{index}",
            "role": "img",
            "aria-label": "{style.name} to {other}, {degrees}",
            class: "phasor-arc color-{index % 8}",
            style: style.color.as_ref().map(|color| format!("color:{color}")),
            path { d: "{geometry.path}" }
            text {
                text_anchor: "middle",
                dominant_baseline: "middle",
                x,
                y,
                "{degrees}"
            }
        }
    }
}

fn description(view: &View, index: usize) -> String {
    let vector = &view.diagram.vectors[index];
    format!(
        "{} · {} {} · {}",
        name(&view.styles, index, vector),
        number(vector.amplitude),
        vector.unit,
        phase(vector.phase)
    )
}

fn shaft(view: &View, index: usize, [[x1, y1], [x2, y2]]: [Point; 2]) -> Element {
    let vector = &view.diagram.vectors[index];
    let style = view.styles.get(&index);
    let dashes = match style.map(|s| s.pattern.as_str()) {
        Some("clear") => return rsx! {},
        Some("dash") => Some("8 4"),
        Some("dot") => Some("2 3"),
        Some("dashDot") => Some("8 3 2 3"),
        Some("dashDotDot") => Some("8 3 2 3 2 3"),
        _ => None,
    };
    if vector.amplitude == 0.0 {
        return rsx! {
            circle {
                class: "phasor-dot",
                cx: x1,
                cy: y1,
                r: "5",
            }
        };
    }
    let head = match style.map(|s| s.head.as_str()) {
        Some("none") => None,
        Some("current") => Some("closed"),
        None if vector.unit == "A" => Some("closed"),
        _ => Some("open"),
    };
    let width = style.map_or(view.pen_width, |s| s.line_width);
    rsx! {
        line {
            class: "phasor-stroke",
            x1,
            y1,
            x2,
            y2,
            stroke_width: if width == 0.0 { 1.0 } else { width },
            stroke_dasharray: dashes,
            "vector-effect": (width == 0.0).then_some("non-scaling-stroke"),
            "marker-end": head.map(|kind| format!("url(#{}-{kind})", view.marker)),
        }
    }
}

#[derive(Clone, Copy)]
struct Actions {
    send: SendCommand,
    drag: Signal<Option<Drag>>,
    inspected: Signal<Option<usize>>,
    snapshot: Signal<View>,
}

fn menu_key(event: &KeyboardEvent) -> bool {
    event.key() == Key::ContextMenu || (event.as_web_event().shift_key() && event.key() == Key::F10)
}

impl Actions {
    fn start(mut self, event: &PointerEvent, index: usize, original: Point, scale: f64) {
        let native = event.as_web_event();
        if native.button() != 0 || self.drag.peek().is_some() {
            return;
        }
        let Some(group) = native
            .target()
            .and_then(|el| el.dyn_into::<web_sys::Element>().ok())
            .and_then(|el| el.closest("[data-vector-index]").ok().flatten())
        else {
            return;
        };
        self.send.call(DiagramCommand::Focus { index });
        let pointer = native.pointer_id();
        let _ = group.set_pointer_capture(pointer);
        self.drag.set(Some(Drag {
            pointer,
            index,
            cursor: [f64::from(native.client_x()), f64::from(native.client_y())],
            original,
            offset: original,
            scale,
        }));
    }

    fn update(mut self, event: &PointerEvent, finish: bool) {
        let Some(drag) = *self.drag.peek() else {
            return;
        };
        let native = event.as_web_event();
        if drag.pointer != native.pointer_id() {
            return;
        }
        let cursor = [f64::from(native.client_x()), f64::from(native.client_y())];
        let offset = {
            let view = self.snapshot.peek();
            if drag.index >= view.diagram.vectors.len() {
                self.drag.set(None);
                return;
            }
            Plot::new(&view, Some(drag)).moved(drag, cursor, view.pixels)
        };
        if finish {
            self.send.call(DiagramCommand::Offset {
                index: drag.index,
                offset,
            });
            self.drag.set(None);
        } else {
            self.drag.set(Some(Drag { offset, ..drag }));
        }
    }

    fn key(self, event: &KeyboardEvent, index: usize, [x, y]: Point, scale: f64) {
        let step = 8.0 / scale;
        let command = if menu_key(event) {
            DiagramCommand::Menu {
                index: Some(index),
                position: None,
            }
        } else if event.key() == Key::Enter {
            if self.snapshot.peek().auto_label {
                DiagramCommand::Label { index }
            } else {
                DiagramCommand::Edit { index }
            }
        } else {
            let offset = match event.key() {
                Key::Home => ORIGIN,
                Key::ArrowUp => [x, y + step],
                Key::ArrowDown => [x, y - step],
                Key::ArrowLeft => [x - step, y],
                Key::ArrowRight => [x + step, y],
                _ => return,
            };
            DiagramCommand::Offset { index, offset }
        };
        event.prevent_default();
        self.send.call(command);
    }
}

fn vector(view: &View, plot: &Plot, index: usize, mut actions: Actions) -> Element {
    let ends @ [[x1, y1], [x2, y2]] = plot.ends(index);
    let title = description(view, index);
    let name = name(&view.styles, index, &view.diagram.vectors[index]);
    let style = view.styles.get(&index).and_then(|s| s.color.as_ref());
    let start = plot.segments[index].start;
    let scale = plot.scale;
    let drawing = view.drawing.is_some();
    let label = view.auto_label;
    let send = actions.send;
    rsx! {
        g {
            "data-vector-index": "{index}",
            "role": "group",
            "tabindex": "0",
            "aria-label": "{title}",
            class: "phasor-vector color-{index % 8}",
            style: style.map(|color| format!("color:{color}")),
            onpointerenter: move |_| actions.inspected.set(Some(index)),
            onpointerleave: move |_| actions.inspected.set(None),
            onfocus: move |_| actions.inspected.set(Some(index)),
            onblur: move |_| actions.inspected.set(None),
            onpointerdown: move |event| {
                if !label && !drawing {
                    actions.start(&event, index, start, scale);
                }
            },
            onpointermove: move |event| actions.update(&event, false),
            onpointerup: move |event| actions.update(&event, true),
            onlostpointercapture: move |_| actions.drag.set(None),
            onclick: move |event| {
                if label && !event.as_web_event().shift_key() {
                    send.call(DiagramCommand::Label { index });
                }
            },
            ondoubleclick: move |_| {
                if !label {
                    send.call(DiagramCommand::Edit { index });
                }
            },
            oncontextmenu: move |event| {
                event.prevent_default();
                event.stop_propagation();
                let native = event.as_web_event();
                send.call(DiagramCommand::Menu {
                    index: Some(index),
                    position: Some([f64::from(native.client_x()), f64::from(native.client_y())]),
                });
            },
            onkeydown: move |event| {
                if !drawing {
                    actions.key(&event, index, start, scale);
                }
            },
            title { "{title}" }
            line {
                class: "phasor-hit-target",
                x1,
                y1,
                x2,
                y2,
            }
            {shaft(view, index, ends)}
            if let Some(value) = view.labels.get(&index).filter(|s| !s.is_empty()) {
                text {
                    class: "phasor-value-label",
                    x: x1.midpoint(x2) + 8.0,
                    y: y1.midpoint(y2) - 8.0,
                    "{value}"
                }
            } else {
                text {
                    x: x2 + 8.0,
                    y: y2 - 7.0,
                    "{name}"
                }
            }
        }
    }
}
