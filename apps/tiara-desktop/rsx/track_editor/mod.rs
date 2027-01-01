use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::{Deserialize, Serialize};
use wasm_bindgen::JsCast;

type Point = [f64; 2];
const EPSILON: f64 = 1e-8;

#[derive(Deserialize)]
struct Track {
    net: String,
    layer: Option<String>,
    points: Vec<Point>,
    width: f64,
}

#[derive(Clone, Copy, PartialEq, Deserialize)]
struct Request {
    sequence: usize,
    reset: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    id: String,
    track: Track,
    busy: bool,
    error: String,
    request: Request,
    width: f64,
    height: f64,
    grid: f64,
    clearance: f64,
    grid_label: String,
    width_label: String,
    margin_label: String,
}

#[derive(Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct Status {
    disabled: bool,
    reset_disabled: bool,
    error: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
enum EditorCommand {
    Status(Status),
    Apply(Vec<Point>),
}

crate::instrument_view!(TrackEditor, Snapshot, EditorCommand, render);

#[derive(Clone, Copy)]
struct Camera {
    x: f64,
    y: f64,
    span: f64,
}

impl Camera {
    fn fit(points: &[Point], width: f64) -> Self {
        let [mut left, mut top] = points[0];
        let [mut right, mut bottom] = points[0];
        for &[x, y] in points {
            left = left.min(x);
            right = right.max(x);
            top = top.min(y);
            bottom = bottom.max(y);
        }
        Self {
            x: left.midpoint(right),
            y: top.midpoint(bottom),
            span: (right - left)
                .max((bottom - top) * 1.5)
                .max(width * 8.0)
                .max(1.0)
                * 1.45,
        }
    }

    fn view_box(self) -> String {
        format!(
            "{} {} {} {}",
            self.x - self.span / 2.0,
            self.y - self.span / 3.0,
            self.span,
            self.span * 2.0 / 3.0
        )
    }
}

// SVG's default xMidYMid meet centers the drawing in the shorter viewport dimension.
#[derive(Clone, Copy)]
struct Viewport {
    center: Point,
    scale: f64,
}

impl Viewport {
    fn new(svg: &web_sys::Element, camera: Camera) -> Self {
        let rect = svg.get_bounding_client_rect();
        Self {
            center: [
                rect.left().midpoint(rect.right()),
                rect.top().midpoint(rect.bottom()),
            ],
            scale: rect.width().min(rect.height() * 1.5) / camera.span,
        }
    }

    fn project(self, camera: Camera, [x, y]: Point) -> Point {
        [
            camera.x + (x - self.center[0]) / self.scale,
            camera.y + (y - self.center[1]) / self.scale,
        ]
    }
}

struct Drag {
    id: i32,
    start: Point,
    origin: Camera,
    viewport: Viewport,
    previous: Vec<Point>,
    selection: usize,
    bend: Option<usize>,
    submitted: bool,
}

struct Draft {
    points: Vec<Point>,
    camera: Camera,
    bend: usize,
    segment: usize,
    snapping: bool,
    grid: f64,
    fields: [String; 2],
    drag: Option<Drag>,
    submitted: bool,
}

fn distance(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

impl Draft {
    fn new(view: &Snapshot) -> Self {
        let mut draft = Self {
            points: view.track.points.clone(),
            camera: Camera::fit(&view.track.points, view.track.width),
            bend: 0,
            segment: 0,
            snapping: true,
            grid: view.grid,
            fields: [String::new(), String::new()],
            drag: None,
            submitted: false,
        };
        draft.select(usize::from(draft.points.len() > 2));
        draft.segment = 0;
        draft
    }

    fn select(&mut self, index: usize) {
        self.bend = index;
        self.segment = index;
        self.fields = if index == 0 {
            [String::new(), String::new()]
        } else {
            self.points[index].map(|v| v.to_string())
        };
    }

    fn coordinates(&self) -> Option<Point> {
        let [x, y] = self
            .fields
            .each_ref()
            .map(|s| s.parse::<f64>().ok().filter(|v| v.is_finite()));
        Some([x?, y?])
    }

    fn status(&self, view: &Snapshot) -> Status {
        let dirty = self.points != view.track.points;
        let incomplete = self.bend != 0 && self.coordinates().is_none();
        let margin = view.clearance + view.track.width / 2.0 - EPSILON;
        let invalid = if incomplete {
            "Enter both bend coordinates.".to_owned()
        } else if self.points[1..self.points.len() - 1].iter().any(|&[x, y]| {
            x < margin || y < margin || x > view.width - margin || y > view.height - margin
        }) {
            format!(
                "Keep bends at least {} mm from the board edge.",
                view.margin_label
            )
        } else if self
            .points
            .windows(2)
            .any(|p| distance(p[0], p[1]) < EPSILON)
        {
            "Adjacent points must be distinct.".to_owned()
        } else {
            String::new()
        };
        Status {
            disabled: !dirty || !invalid.is_empty(),
            reset_disabled: !dirty && !incomplete,
            error: if invalid.is_empty() && self.submitted {
                view.error.clone()
            } else {
                invalid
            },
        }
    }

    fn quantize(&self, value: f64) -> f64 {
        let value = if self.snapping {
            (value / self.grid + 0.5).floor() * self.grid
        } else {
            value
        };
        format!("{value:.11e}").parse().unwrap_or(value)
    }

    fn add(&mut self, segment: usize, at: Option<Point>) {
        let a = self.points[segment];
        let b = self.points[segment + 1];
        let middle = [a[0].midpoint(b[0]), a[1].midpoint(b[1])];
        let target = at.unwrap_or_else(|| middle.map(|v| self.quantize(v)));
        let position = if distance(target, a) < EPSILON || distance(target, b) < EPSILON {
            middle
        } else {
            target
        };
        self.points.insert(segment + 1, position);
        self.submitted = false;
        self.select(segment + 1);
    }

    fn remove(&mut self, index: usize) {
        if index > 0 && index + 1 < self.points.len() && self.drag.is_none() {
            self.points.remove(index);
            self.submitted = false;
            self.select(index.min(self.points.len() - 2));
        }
    }

    fn change(&mut self, axis: usize, value: String) {
        self.fields[axis] = value;
        if let Some(at) = self.coordinates() {
            self.points[self.bend] = at;
            self.submitted = false;
            self.segment = self.bend;
        }
    }

    fn zoom(&mut self, factor: f64, center: Option<Point>) {
        if self.drag.is_some() {
            return;
        }
        let camera = self.camera;
        let [x, y] = center.unwrap_or([camera.x, camera.y]);
        let span = (camera.span * factor).clamp(0.01, 5000.0);
        self.camera = Camera {
            x: (camera.x - x).mul_add(span / camera.span, x),
            y: (camera.y - y).mul_add(span / camera.span, y),
            span,
        };
    }
}

fn svg_target(target: Option<web_sys::EventTarget>) -> Option<web_sys::Element> {
    target?
        .dyn_into::<web_sys::Element>()
        .ok()?
        .closest("svg")
        .ok()?
}

fn client(event: &web_sys::MouseEvent) -> Point {
    [f64::from(event.client_x()), f64::from(event.client_y())]
}

impl Draft {
    fn start(&mut self, event: &PointerEvent) {
        let pointer = event.as_web_event();
        if pointer.button() != 0 || self.drag.is_some() {
            return;
        }
        let Some(svg) = svg_target(pointer.target()) else {
            return;
        };
        let Some(target) = pointer
            .target()
            .and_then(|el| el.dyn_into::<web_sys::Element>().ok())
        else {
            return;
        };
        if svg.set_pointer_capture(pointer.pointer_id()).is_err() {
            return;
        }
        let viewport = Viewport::new(&svg, self.camera);
        let start = client(&pointer);
        let attribute = |name| target.get_attribute(name)?.parse::<usize>().ok();
        let segment = attribute("data-segment");
        let bend = attribute("data-bend").or(segment);
        self.drag = Some(Drag {
            id: pointer.pointer_id(),
            start,
            origin: self.camera,
            viewport,
            previous: self.points.clone(),
            selection: self.bend,
            bend,
            submitted: self.submitted,
        });
        if let Some(index) = segment {
            let at = viewport
                .project(self.camera, start)
                .map(|v| self.quantize(v));
            self.add(index - 1, Some(at));
        } else if let Some(index) = bend {
            self.select(index);
        }
    }

    fn motion(&mut self, event: &PointerEvent) {
        let pointer = event.as_web_event();
        let Some(drag) = self
            .drag
            .as_ref()
            .filter(|drag| drag.id == pointer.pointer_id())
        else {
            return;
        };
        let at = client(&pointer);
        if let Some(index) = drag.bend {
            self.points[index] = drag
                .viewport
                .project(drag.origin, at)
                .map(|v| self.quantize(v));
            self.submitted = false;
            self.select(index);
        } else {
            self.camera.x = drag.origin.x - (at[0] - drag.start[0]) / drag.viewport.scale;
            self.camera.y = drag.origin.y - (at[1] - drag.start[1]) / drag.viewport.scale;
        }
    }

    fn finish(&mut self, event: &PointerEvent, cancel: bool) {
        let id = event.as_web_event().pointer_id();
        if self.drag.as_ref().is_some_and(|drag| drag.id == id)
            && let Some(drag) = self.drag.take()
            && cancel
        {
            self.points = drag.previous;
            self.camera = drag.origin;
            self.submitted = drag.submitted;
            self.select(drag.selection);
        }
    }

    fn keyboard(&mut self, event: &KeyboardEvent) {
        if self.bend == 0 || self.drag.is_some() {
            return;
        }
        let step = if self.snapping { self.grid } else { 0.01 };
        let (axis, delta) = match event.key() {
            Key::Delete => {
                event.prevent_default();
                self.remove(self.bend);
                return;
            }
            Key::ArrowLeft => (0, -step),
            Key::ArrowRight => (0, step),
            Key::ArrowUp => (1, -step),
            Key::ArrowDown => (1, step),
            _ => return,
        };
        event.prevent_default();
        self.points[self.bend][axis] = self.quantize(self.points[self.bend][axis] + delta);
        self.submitted = false;
        self.select(self.bend);
    }

    fn wheel(&mut self, event: &WheelEvent) {
        let wheel = event.as_web_event();
        if let Some(svg) = svg_target(wheel.target()) {
            let center = Viewport::new(&svg, self.camera).project(self.camera, client(&wheel));
            self.zoom(if wheel.delta_y() < 0.0 { 0.8 } else { 1.25 }, Some(center));
        }
    }
}

fn render(view: &Snapshot, send: Callback<EditorCommand>) -> Element {
    let mut draft = use_signal(|| Draft::new(view));
    let snapshot = use_context::<Signal<Snapshot>>();
    let status = draft.read().status(view);
    use_effect(use_reactive((&status,), move |(status,)| {
        send.call(EditorCommand::Status(status));
    }));
    use_effect(use_reactive((&view.request,), move |(request,)| {
        if request.sequence == 0 {
            return;
        }
        let model = snapshot.peek();
        let mut state = draft.write();
        if model.busy || state.drag.is_some() {
            return;
        }
        if request.reset {
            state.points.clone_from(&model.track.points);
            state.submitted = false;
            state.select(usize::from(model.track.points.len() > 2));
        } else if !state.status(&model).disabled {
            state.submitted = true;
            send.call(EditorCommand::Apply(state.points.clone()));
        }
    }));
    let side = if view.track.layer.as_deref() == Some("back") {
        "Back"
    } else {
        "Front"
    };
    let length: f64 = draft
        .read()
        .points
        .windows(2)
        .map(|p| distance(p[0], p[1]))
        .sum();
    let width = view.track.width;
    rsx! {
        div { class: "bend-heading",
            strong { "{view.track.net}" }
            span { "{side} · {view.width_label} mm wide" }
            span { "{length:.3} mm long" }
        }
        div { class: "bend-workspace",
            div { class: "bend-preview",
                {preview(view, draft)}
                div { class: "pcb-zoom",
                    button {
                        r#type: "button",
                        aria_label: "Zoom out",
                        onclick: move |_| draft.write().zoom(1.25, None),
                        "−"
                    }
                    button {
                        r#type: "button",
                        aria_label: "Zoom in",
                        onclick: move |_| draft.write().zoom(0.8, None),
                        "+"
                    }
                    button {
                        r#type: "button",
                        onclick: move |_| {
                            let mut state = draft.write();
                            state.camera = Camera::fit(&state.points, width);
                        },
                        "Fit track"
                    }
                }
            }
            {tools(view, draft)}
        }
        small { id: "{view.id}-help",
            "Click a segment to add a bend. Drag a bend or use arrow keys to move it. Right-click a bend to delete it. Drag empty space to pan."
        }
    }
}

fn preview(view: &Snapshot, mut draft: Signal<Draft>) -> Element {
    let busy = view.busy;
    let state = draft.read();
    let unit = state.camera.span / 630.0;
    let spacing = view.grid * (unit * 9.0 / view.grid).ceil().max(1.0);
    rsx! {
        svg {
            "tabindex": "0",
            role: "application",
            "aria-label": "Track preview",
            "aria-describedby": "{view.id}-help",
            view_box: "{state.camera.view_box()}",
            onkeydown: move |event| if !busy { draft.write().keyboard(&event); },
            onpointerdown: move |event| if !busy { draft.write().start(&event); },
            onpointermove: move |event| if !busy && draft.peek().drag.is_some() { draft.write().motion(&event); },
            onpointerup: move |event| draft.write().finish(&event, false),
            onpointercancel: move |event| draft.write().finish(&event, true),
            onlostpointercapture: move |event| draft.write().finish(&event, true),
            onwheel: move |event| draft.write().wheel(&event),
            defs {
                pattern {
                    id: "{view.id}",
                    width: spacing,
                    height: spacing,
                    "patternUnits": "userSpaceOnUse",
                    x: -spacing / 2.0,
                    y: -spacing / 2.0,
                    circle {
                        cx: spacing / 2.0,
                        cy: spacing / 2.0,
                        r: unit * 0.85,
                        fill: "#b9eedc66",
                    }
                }
            }
            rect {
                width: view.width,
                height: view.height,
                fill: "#123d38",
                stroke: "#80ccb0",
                stroke_width: unit,
            }
            rect {
                width: view.width,
                height: view.height,
                fill: "url(#{view.id})",
            }
            g { "data-rsx-slot": "surroundings" }
            if state.points != view.track.points {
                polyline {
                    points: "{polyline_points(&view.track.points)}",
                    stroke: "#f1faf9aa",
                    stroke_dasharray: "5 4",
                    stroke_width: "2",
                    fill: "none",
                    "vector-effect": "non-scaling-stroke",
                    "pointer-events": "none",
                }
            }
            polyline {
                points: "{polyline_points(&state.points)}",
                fill: "none",
                stroke: "#59f5e3",
                stroke_width: view.track.width,
                stroke_linejoin: "round",
                stroke_linecap: "round",
            }
            {handles(draft, unit, view.track.width, busy)}
        }
    }
}

fn polyline_points(points: &[Point]) -> String {
    use std::fmt::Write;
    let mut text = String::new();
    for [x, y] in points {
        let _ = write!(text, "{x},{y} ");
    }
    text
}

fn handles(mut draft: Signal<Draft>, unit: f64, width: f64, busy: bool) -> Element {
    let state = draft.read();
    let count = state.points.len();
    rsx! {
        for (index, pair) in state.points.windows(2).enumerate() {
            line {
                "data-segment": "{index + 1}",
                x1: pair[0][0],
                y1: pair[0][1],
                x2: pair[1][0],
                y2: pair[1][1],
                stroke_width: width.max(unit * 16.0),
                stroke: "transparent",
                title { "Add bend to segment {index + 1}" }
            }
        }
        for (index, &[x, y]) in state.points.iter().enumerate() {
            if index > 0 && index < count - 1 {
                circle {
                    "data-bend": "{index}",
                    cx: x,
                    cy: y,
                    r: unit * if index == state.bend { 7.0 } else { 6.0 },
                    stroke: "#10191f",
                    stroke_width: unit * 2.0,
                    oncontextmenu: move |event| {
                        event.prevent_default();
                        if !busy { draft.write().remove(index); }
                    },
                    fill: if index == state.bend { "#ffed80" } else { "#f0ffff" },
                    title { "Bend {index} · {x:.3}, {y:.3} mm · Right-click to delete" }
                }
            } else {
                rect {
                    x: unit.mul_add(-4.0, x),
                    y: unit.mul_add(-4.0, y),
                    width: unit * 8.0,
                    height: unit * 8.0,
                    fill: "#10191f",
                    stroke: "#59f5e3",
                    stroke_width: unit * 2.0,
                    title { "Fixed endpoint · {x:.3}, {y:.3} mm" }
                }
            }
        }
    }
}

fn tools(view: &Snapshot, mut draft: Signal<Draft>) -> Element {
    let state = draft.read();
    let bend = state.bend;
    let segment = state.segment;
    let segments = state.points.len() - 1;
    let bends = segments - 1;
    rsx! {
        div { class: "bend-tools",
            label {
                "Segment"
                select {
                    value: "{segment}",
                    onchange: move |event| if let Ok(i) = event.value().parse() { draft.write().segment = i; },
                    for index in 0..segments {
                        option {
                            value: "{index}",
                            selected: index == segment,
                            "Segment {index + 1} of {segments}"
                        }
                    }
                }
            }
            button {
                r#type: "button",
                onclick: move |_| draft.write().add(segment, None),
                "Add bend"
            }
            hr {}
            label {
                "Bend"
                select {
                    value: "{bend}",
                    disabled: bend == 0,
                    onchange: move |event| if let Ok(i) = event.value().parse() { draft.write().select(i); },
                    if bend == 0 { option { value: "0", "No bends" } }
                    for index in 1..=bends {
                        option {
                            value: "{index}",
                            selected: index == bend,
                            "Bend {index} of {bends}"
                        }
                    }
                }
            }
            div {
                for (axis, name) in ["X", "Y"].into_iter().enumerate() {
                    label {
                        "{name} (mm)"
                        input {
                            r#type: "number",
                            step: "any",
                            disabled: bend == 0,
                            value: "{state.fields[axis]}",
                            oninput: move |event| draft.write().change(axis, event.value()),
                        }
                    }
                }
            }
            button {
                r#type: "button",
                disabled: bend == 0,
                onclick: move |_| draft.write().remove(bend),
                "Delete bend"
            }
            hr {}
            label {
                input {
                    r#type: "checkbox",
                    checked: state.snapping,
                    onchange: move |event| draft.write().snapping = event.checked(),
                }
                "Snap to grid · {view.grid_label} mm"
            }
            small { "Typed coordinates are exact. Both endpoints stay fixed." }
        }
    }
}
