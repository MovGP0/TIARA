use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use wasm_bindgen::JsCast;

crate::instrument_view!(FlowDiagram, Snapshot, DiagramCommand, render);

type Point = [f64; 2];
type Paths = Vec<Vec<Point>>;

#[derive(Deserialize)]
struct Block {
    id: u64,
    kind: String,
    x: f64,
    y: f64,
    label: String,
    caption: String,
    description: String,
    paths: Paths,
}

#[derive(Deserialize)]
struct Connection {
    source: u64,
    destination: u64,
    branch: usize,
    paths: Paths,
}

#[derive(Deserialize)]
struct Placement {
    kind: String,
    name: String,
}

#[derive(Deserialize)]
struct Snapshot {
    id: String,
    selected: Option<u64>,
    place: Option<Placement>,
    movable: bool,
    locked: bool,
    blocks: Vec<Block>,
    connections: Vec<Connection>,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum DiagramCommand {
    Select { id: Option<u64> },
    Add { x: f64, y: f64 },
    Move { id: u64, x: f64, y: f64 },
    Delete { id: u64 },
}

type Sender = Callback<DiagramCommand>;

fn snap(value: f64) -> f64 {
    (value / 10.0 + 0.5).floor() * 10.0
}

#[derive(Clone, Copy)]
struct Camera {
    x: f64,
    y: f64,
    scale: f64,
}

impl Camera {
    fn fit(view: &Snapshot, [width, height]: Point) -> Self {
        let mut left = f64::INFINITY;
        let mut top = f64::INFINITY;
        let mut right = f64::NEG_INFINITY;
        let mut bottom = f64::NEG_INFINITY;
        let mut include = |[x, y]: Point| {
            left = left.min(x);
            right = right.max(x);
            top = top.min(y);
            bottom = bottom.max(y);
        };
        for block in &view.blocks {
            include([block.x - 80.0, block.y - 36.0]);
            include([block.x + 80.0, block.y + 36.0]);
        }
        for &point in view
            .blocks
            .iter()
            .map(|b| &b.paths)
            .chain(view.connections.iter().map(|c| &c.paths))
            .flatten()
            .flatten()
        {
            include(point);
        }
        if !left.is_finite() {
            return Self {
                x: 0.0,
                y: 0.0,
                scale: 1.0,
            };
        }
        let scale = ((width - 72.0).max(1.0) / (right - left + 40.0))
            .min((height - 90.0).max(1.0) / (bottom - top + 44.0))
            .min(1.45);
        Self {
            x: left.midpoint(right),
            y: top.midpoint(bottom),
            scale,
        }
    }
}

#[derive(Clone, Copy)]
struct Viewport {
    fit: Camera,
    camera: Camera,
    size: Point,
}

impl Viewport {
    fn origin(self) -> Point {
        let Camera { x, y, scale } = self.camera;
        [
            (-x).mul_add(scale, self.size[0] / 2.0),
            (-y).mul_add(scale, self.size[1] / 2.0),
        ]
    }

    fn zoom(self, factor: f64, [dx, dy]: Point) -> Camera {
        let Camera { x, y, scale } = self.camera;
        let next = (scale * factor).clamp(self.fit.scale / 4.0, 6.0);
        let shift = scale.recip() - next.recip();
        Camera {
            x: dx.mul_add(shift, x),
            y: dy.mul_add(shift, y),
            scale: next,
        }
    }
}

#[derive(Clone, Copy)]
struct Drag {
    pointer: i32,
    start: Point,
    block: Option<(u64, Point)>,
    camera: Camera,
}

impl Drag {
    fn delta(self, pointer: &web_sys::PointerEvent) -> Point {
        let [x, y] = client(pointer);
        [
            (x - self.start[0]) / self.camera.scale,
            (y - self.start[1]) / self.camera.scale,
        ]
    }
}

#[derive(Default)]
struct Interaction {
    drag: Option<Drag>,
    preview: Option<(u64, Point)>,
    camera: Option<Camera>,
}

fn client(event: &web_sys::MouseEvent) -> Point {
    [f64::from(event.client_x()), f64::from(event.client_y())]
}

fn target(event: &web_sys::Event, selector: &str) -> Option<web_sys::Element> {
    event
        .target()?
        .dyn_into::<web_sys::Element>()
        .ok()?
        .closest(selector)
        .ok()?
}

fn block_id(event: &web_sys::Event) -> Option<u64> {
    target(event, "[data-flow-id]")?
        .get_attribute("data-flow-id")?
        .parse()
        .ok()
}

impl Interaction {
    fn start(
        &mut self,
        event: &PointerEvent,
        viewport: Viewport,
        view: &Snapshot,
    ) -> Option<DiagramCommand> {
        let pointer = event.as_web_event();
        if pointer.button() != 0 || !pointer.is_primary() || self.drag.is_some() {
            return None;
        }
        let svg = target(&pointer, "svg")?;
        if pointer.is_trusted()
            && let Ok(method) = js_sys::Reflect::get(&svg, &"focus".into())
            && let Some(focus) = method.dyn_ref::<js_sys::Function>()
        {
            let _ = focus.call0(&svg);
        }
        let [x, y] = client(&pointer);
        if view.place.is_some() && !view.locked {
            let rect = svg.get_bounding_client_rect();
            let [ox, oy] = viewport.origin();
            return Some(DiagramCommand::Add {
                x: snap((x - rect.left() - ox) / viewport.camera.scale),
                y: snap((y - rect.top() - oy) / viewport.camera.scale),
            });
        }
        let block = block_id(&pointer)
            .and_then(|id| view.blocks.iter().find(|b| !view.locked && b.id == id))
            .map(|b| (b.id, [b.x, b.y]));
        self.drag = Some(Drag {
            pointer: pointer.pointer_id(),
            start: [x, y],
            camera: viewport.camera,
            block,
        });
        // A detached view has already captured its forwarded pointer.
        if pointer.is_trusted() {
            let _ = svg.set_pointer_capture(pointer.pointer_id());
        }
        None
    }

    fn motion(&mut self, event: &PointerEvent, movable: bool) {
        let pointer = event.as_web_event();
        let Some(drag) = self
            .drag
            .filter(|drag| drag.pointer == pointer.pointer_id())
        else {
            return;
        };
        let [dx, dy] = drag.delta(&pointer);
        if let Some((id, _)) = drag.block {
            if movable {
                self.preview = Some((id, [snap(dx), snap(dy)]));
            }
        } else {
            self.camera = Some(Camera {
                x: drag.camera.x - dx,
                y: drag.camera.y - dy,
                ..drag.camera
            });
        }
    }

    const fn cancel(&mut self) {
        self.drag = None;
        self.preview = None;
    }

    fn finish(
        &mut self,
        event: &PointerEvent,
        view: &Snapshot,
        accept: bool,
    ) -> Option<DiagramCommand> {
        let pointer = event.as_web_event();
        let drag = self
            .drag
            .filter(|drag| drag.pointer == pointer.pointer_id())?;
        self.cancel();
        if !accept || view.locked {
            return None;
        }
        // Opening the inspector resizes the stage, so defer selection until release.
        let [dx, dy] = drag.delta(&pointer);
        let Some((id, [x, y])) = drag.block else {
            return (dx == 0.0 && dy == 0.0).then_some(DiagramCommand::Select { id: None });
        };
        let [dx, dy] = [snap(dx), snap(dy)];
        if view.movable && (dx != 0.0 || dy != 0.0) {
            self.camera = Some(drag.camera);
            Some(DiagramCommand::Move {
                id,
                x: x + dx,
                y: y + dy,
            })
        } else {
            Some(DiagramCommand::Select { id: Some(id) })
        }
    }

    fn wheel(&mut self, event: &WheelEvent, viewport: Viewport) {
        if self.drag.is_some() {
            return;
        }
        let wheel = event.as_web_event();
        let Some(svg) = target(&wheel, "svg") else {
            return;
        };
        let bounds = svg.get_bounding_client_rect();
        let [x, y] = client(&wheel);
        self.camera = Some(viewport.zoom(
            if wheel.delta_y() < 0.0 {
                1.15
            } else {
                1.0 / 1.15
            },
            [
                x - bounds.left() - viewport.size[0] / 2.0,
                y - bounds.top() - viewport.size[1] / 2.0,
            ],
        ));
    }

    fn key(
        &mut self,
        event: &KeyboardEvent,
        camera: Camera,
        view: &Snapshot,
    ) -> Option<DiagramCommand> {
        let key = event.as_web_event();
        if key.ctrl_key() || key.meta_key() || key.alt_key() {
            return None;
        }
        if event.key() == Key::Escape {
            self.cancel();
        }
        if view.locked {
            return None;
        }
        if view.place.is_some() {
            return (event.key() == Key::Enter).then(|| DiagramCommand::Add {
                x: snap(camera.x),
                y: snap(camera.y),
            });
        }
        let id = view.selected?;
        if !view.movable || self.drag.is_some() || block_id(&key).is_some_and(|target| target != id)
        {
            return None;
        }
        let step = if key.shift_key() { 40.0 } else { 10.0 };
        let [dx, dy] = match event.key() {
            Key::Delete if !key.repeat() => {
                event.prevent_default();
                return Some(DiagramCommand::Delete { id });
            }
            Key::ArrowUp => [0.0, -step],
            Key::ArrowDown => [0.0, step],
            Key::ArrowLeft => [-step, 0.0],
            Key::ArrowRight => [step, 0.0],
            _ => return None,
        };
        let block = view.blocks.iter().find(|block| block.id == id)?;
        event.prevent_default();
        self.camera = Some(camera);
        Some(DiagramCommand::Move {
            id,
            x: block.x + dx,
            y: block.y + dy,
        })
    }
}

fn render(view: &Snapshot, send: Sender) -> Element {
    let source = use_context::<Signal<Snapshot>>();
    let mut size = use_signal(|| [1.0, 1.0]);
    let mut interaction = use_signal(Interaction::default);
    let movable = view.movable;
    let fit = Camera::fit(view, size());
    let camera = interaction.read().camera.unwrap_or(fit);
    let viewport = Viewport {
        fit,
        camera,
        size: size(),
    };
    let preview = interaction.read().preview;
    let dispatch = move |action: Option<DiagramCommand>| {
        if let Some(action) = action {
            send.call(action);
        }
    };
    let mut finish = move |event: PointerEvent, accept| {
        let action = interaction.write().finish(&event, &source.peek(), accept);
        dispatch(action);
    };
    rsx! {
        div {
            class: "fc-stage",
            "data-place": view.place.as_ref().map(|p| p.kind.as_str()),
            "data-drag": preview.is_some().then_some("true"),
            onresize: move |event| {
                if let Ok(rect) = event.get_content_box_size()
                    && rect.width > 0.0 && rect.height > 0.0 {
                    size.set([rect.width, rect.height]);
                }
            },
            svg {
                role: "group",
                "aria-label": "Flowchart canvas",
                "tabindex": "0",
                onpointerdown: move |event| {
                    let action = interaction.write().start(&event, viewport, &source.peek());
                    dispatch(action);
                },
                onpointermove: move |event| if interaction.peek().drag.is_some() {
                    interaction.write().motion(&event, movable);
                },
                onpointerup: move |event| finish(event, true),
                onlostpointercapture: move |event| finish(event, false),
                onpointercancel: move |event| finish(event, false),
                onwheel: move |event| interaction.write().wheel(&event, viewport),
                onkeydown: move |event| {
                    let action = interaction.write().key(&event, camera, &source.peek());
                    dispatch(action);
                },
                {drawing(view, viewport, preview, send)}
            }
            if let Some(place) = &view.place {
                div {
                    class: "fc-placement",
                    "Click to place {place.name} · Esc to cancel"
                }
            }
            div {
                class: "fc-zoom",
                button {
                    r#type: "button",
                    aria_label: "Zoom out",
                    onclick: move |_| interaction.write().camera = Some(viewport.zoom(1.0 / 1.2, [0.0; 2])),
                    "−"
                }
                output {
                    aria_label: "Zoom",
                    "{(camera.scale / fit.scale * 100.0).round()}%"
                }
                button {
                    r#type: "button",
                    aria_label: "Zoom in",
                    onclick: move |_| interaction.write().camera = Some(viewport.zoom(1.2, [0.0; 2])),
                    "+"
                }
                button {
                    r#type: "button",
                    title: "Fit chart",
                    onclick: move |_| interaction.write().camera = None,
                    "Fit"
                }
            }
        }
    }
}

fn drawing(
    view: &Snapshot,
    viewport: Viewport,
    preview: Option<(u64, Point)>,
    send: Sender,
) -> Element {
    let [ox, oy] = viewport.origin();
    let id = &view.id;
    let blocks: HashMap<_, _> = view.blocks.iter().map(|b| (b.id, b)).collect();
    rsx! {
        defs {
            pattern {
                id: "{id}",
                width: "20",
                height: "20",
                "patternUnits": "userSpaceOnUse",
                x: "{ox % 20.0}",
                y: "{oy % 20.0}",
                circle {
                    cx: "1",
                    cy: "1",
                    r: "0.85",
                    fill: "var(--grid)",
                }
            }
            marker {
                id: "{id}-arrow",
                "markerWidth": "7",
                "markerHeight": "7",
                "refX": "6",
                "refY": "3",
                orient: "auto",
                path {
                    d: "M0 0L6 3L0 6Z",
                    fill: "var(--muted)",
                }
            }
        }
        rect {
            width: "100%",
            height: "100%",
            fill: "url(#{id})",
        }
        g {
            transform: "translate({ox} {oy}) scale({viewport.camera.scale})",
            for connection in &view.connections {
                {edge(view, connection, &blocks)}
            }
            for block in &view.blocks {
                {symbol(view, block, preview, send)}
            }
        }
    }
}

fn points(path: &[Point]) -> String {
    path.iter()
        .map(|[x, y]| format!("{x},{y}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn edge(view: &Snapshot, connection: &Connection, blocks: &HashMap<u64, &Block>) -> Element {
    let (Some(source), Some(dest)) = (
        blocks.get(&connection.source),
        blocks.get(&connection.destination),
    ) else {
        return rsx! {};
    };
    let linked = view.selected == Some(source.id) || view.selected == Some(dest.id);
    rsx! {
        g {
            key: "{connection.source}-{connection.branch}",
            class: "fc-edge",
            "data-linked": linked.then_some("true"),
            title { "{source.description} → {dest.description}" }
            if connection.paths.is_empty() {
                line {
                    x1: "{source.x}",
                    y1: "{source.y}",
                    x2: "{dest.x}",
                    y2: "{dest.y - 30.0}",
                    "marker-end": "url(#{view.id}-arrow)",
                }
            } else {
                for path in &connection.paths {
                    polyline { points: points(path) }
                }
            }
        }
    }
}

fn clip(text: &str, limit: usize) -> String {
    if text.encode_utf16().count() > limit {
        let units: Vec<_> = text.encode_utf16().take(limit - 1).collect();
        format!("{}…", String::from_utf16_lossy(&units))
    } else {
        text.to_owned()
    }
}

fn symbol(view: &Snapshot, block: &Block, preview: Option<(u64, Point)>, send: Sender) -> Element {
    let id = block.id;
    let disabled = view.locked || view.place.is_some();
    let transform = preview
        .filter(|(target, _)| *target == id)
        .map(|(_, [x, y])| format!("translate({x} {y})"));
    let caption_y = if block.label.is_empty() {
        block.y
    } else {
        block.y + 8.0
    };
    rsx! {
        g {
            key: "{id}",
            "data-flow-id": "{id}",
            "data-kind": "{block.kind}",
            role: "button",
            "tabindex": if disabled { "-1" } else { "0" },
            "aria-disabled": disabled.to_string(),
            "aria-label": "{block.description}",
            "aria-pressed": (view.selected == Some(id)).to_string(),
            transform: transform,
            onclick: move |event| {
                if !disabled && event.as_web_event().detail() == 0 {
                    send.call(DiagramCommand::Select { id: Some(id) });
                }
            },
            onkeydown: move |event| {
                if !disabled && matches!(event.key().to_string().as_str(), " " | "Enter") {
                    event.prevent_default();
                    send.call(DiagramCommand::Select { id: Some(id) });
                }
            },
            title { "{block.description}" }
            if let Some(outline) = block.paths.first().filter(|path| !path.is_empty()) {
                polygon { points: points(outline) }
            } else {
                rect {
                    x: "{block.x - 80.0}",
                    y: "{block.y - 30.0}",
                    width: "160",
                    height: "60",
                    rx: "8",
                }
            }
            for path in block.paths.iter().skip(1) {
                polyline { points: points(path) }
            }
            text {
                x: "{block.x}",
                y: "{caption_y}",
                {clip(&block.caption, 21)}
            }
            if !block.label.is_empty() {
                text {
                    class: "fc-label",
                    x: "{block.x}",
                    y: "{block.y - 9.0}",
                    {clip(&block.label, 24)}
                }
            }
            if matches!(block.kind.as_str(), "testBit" | "compare") {
                text {
                    class: "fc-label",
                    x: "{block.x + 89.0}",
                    y: "{block.y - 10.0}",
                    "Yes"
                }
                text {
                    class: "fc-label",
                    x: "{block.x + 17.0}",
                    y: "{block.y + 40.0}",
                    "No"
                }
            }
        }
    }
}
