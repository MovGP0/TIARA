//! Interactive footprint viewport. The entire drawing is measured as one SVG group.
use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::{Deserialize, Serialize};
use wasm_bindgen::JsCast;

type Point = [f64; 2];
type SendCommand = Callback<FootprintCommand>;

crate::instrument_view!(FootprintPreview, Snapshot, FootprintCommand, render);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
enum FootprintCommand {
    Layer(String),
    Inspect(i32),
    Move(Point),
    Numbers,
    Labels,
    Board,
    Measure,
}

#[derive(Deserialize)]
struct Snapshot {
    id: String,
    revision: usize,
    drawing: crate::footprint_layers::Scene,
    transform: Option<String>,
    bounds: Option<Bounds>,
    size: Point,
    layer: String,
    numbers: bool,
    labels: bool,
    board: bool,
    selected: i32,
    faces: Vec<Face>,
    uncertain: usize,
    layers: Vec<String>,
    origin: Option<Origin>,
    pads: Vec<Pad>,
    hint: Option<String>,
    geometry: Option<Geometry>,
}

#[derive(Deserialize)]
struct Face {
    name: String,
    color: String,
}

#[derive(Deserialize)]
struct Pad {
    number: String,
    position: [String; 2],
    layers: Vec<String>,
    shape: String,
    unresolved: bool,
}

#[derive(Deserialize)]
struct Geometry {
    translate: [String; 2],
    rotate: String,
    scale: [String; 2],
    texts: usize,
    zones: usize,
    warnings: Vec<String>,
    groups: Vec<Group>,
}

#[derive(Deserialize)]
struct Group {
    name: String,
    members: usize,
}

#[derive(Deserialize, Clone, Copy)]
struct Origin {
    point: Point,
    base: Point,
    disabled: bool,
}

#[derive(Deserialize, Clone, Copy, PartialEq)]
struct Bounds {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    // Refit when a replacement drawing happens to have the same extents.
    #[serde(rename = "revision")]
    _revision: usize,
}

#[derive(Clone, Copy)]
struct Camera {
    center: Point,
    span: Point,
    factor: f64,
}

impl Camera {
    fn fit(bounds: Option<Bounds>, origin: bool) -> Self {
        let Some(b) = bounds else {
            return Self {
                center: [0.0; 2],
                span: [10.0; 2],
                factor: 1.0,
            };
        };
        let (mut x, mut y, mut right, mut bottom) = (b.x, b.y, b.x + b.width, b.y + b.height);
        if origin {
            x = x.min(0.0);
            y = y.min(0.0);
            right = right.max(0.0);
            bottom = bottom.max(0.0);
        }
        let width = right - x;
        let height = bottom - y;
        let margin = width.max(height).max(1.0) * 0.2;
        Self {
            center: [x.midpoint(right), y.midpoint(bottom)],
            span: [width + margin, height + margin],
            factor: 1.0,
        }
    }

    fn view_box(self) -> String {
        let [w, h] = self.span;
        let x = w.mul_add(-0.5, self.center[0]);
        let y = h.mul_add(-0.5, self.center[1]);
        format!("{x} {y} {w} {h}")
    }

    fn units(self, [width, height]: Point) -> f64 {
        if width <= 0.0 || height <= 0.0 {
            return 1.0;
        }
        (self.span[0] / width).max(self.span[1] / height)
    }

    fn zoom(&mut self, step: f64, focus: Option<Point>) {
        let next = (self.factor * step).clamp(0.25, 128.0);
        let ratio = self.factor / next;
        self.factor = next;
        for (i, anchor) in focus.unwrap_or(self.center).into_iter().enumerate() {
            self.center[i] = (self.center[i] - anchor).mul_add(ratio, anchor);
            self.span[i] *= ratio;
        }
    }

    fn key(&mut self, event: &KeyboardEvent, initial: Self) {
        let native = event.as_web_event();
        match native.key().as_str() {
            "ArrowLeft" => self.center[0] = self.span[0].mul_add(-0.1, self.center[0]),
            "ArrowRight" => self.center[0] = self.span[0].mul_add(0.1, self.center[0]),
            "ArrowUp" => self.center[1] = self.span[1].mul_add(-0.1, self.center[1]),
            "ArrowDown" => self.center[1] = self.span[1].mul_add(0.1, self.center[1]),
            "Home" => *self = initial,
            "+" | "=" => self.zoom(2.0, None),
            "-" => self.zoom(0.5, None),
            _ => return,
        }
        event.prevent_default();
        event.stop_propagation();
        native.stop_propagation();
    }

    fn local(self, event: &web_sys::MouseEvent) -> Option<Point> {
        let target = event.target()?.dyn_into::<web_sys::Element>().ok()?;
        let rect = target.closest("svg").ok()??.get_bounding_client_rect();
        let scale = self.units([rect.width(), rect.height()]);
        let [x, y] = client(event);
        Some([
            (x - rect.left().midpoint(rect.right())).mul_add(scale, self.center[0]),
            (y - rect.top().midpoint(rect.bottom())).mul_add(scale, self.center[1]),
        ])
    }
}

fn client(event: &web_sys::MouseEvent) -> Point {
    [f64::from(event.client_x()), f64::from(event.client_y())]
}

#[derive(Clone, Copy)]
enum Drag {
    Pan(Point),
    Origin {
        id: i32,
        start: Point,
        point: Point,
        units: f64,
    },
}

#[derive(Default)]
struct Interaction {
    drag: Option<Drag>,
    moving: Option<Point>,
    cursor: Option<Point>,
}

impl Interaction {
    fn start(&mut self, event: &PointerEvent, origin: Option<Origin>, camera: Camera, units: f64) {
        let pointer = event.as_web_event();
        if pointer.button() != 0 {
            return;
        }
        let Some(target) = pointer
            .target()
            .and_then(|el| el.dyn_into::<web_sys::Element>().ok())
        else {
            return;
        };
        let id = pointer.pointer_id();
        if let Some(origin) = origin.filter(|o| !o.disabled && pointer.is_primary())
            && let Ok(Some(marker)) = target.closest(".fp-origin")
        {
            event.prevent_default();
            if marker.set_pointer_capture(id).is_ok() {
                self.drag = Some(Drag::Origin {
                    id,
                    start: client(&pointer),
                    point: origin.point,
                    units,
                });
            }
        } else if target.set_pointer_capture(id).is_ok() {
            // Capture on the pad itself so clicks still select individual pads.
            self.drag = camera.local(&pointer).map(Drag::Pan);
        }
    }

    fn motion(&mut self, event: &PointerEvent, camera: &mut Camera) {
        let pointer = event.as_web_event();
        if let Some(Drag::Origin {
            id,
            start,
            point,
            units,
        }) = self.drag
        {
            if pointer.pointer_id() == id {
                let current = client(&pointer);
                // Keep the pointer-down scale across asynchronous preview refits.
                self.moving = Some(std::array::from_fn(|i| {
                    let value = (current[i] - start[i]).mul_add(units, point[i]);
                    js_sys::Math::round(value * 1e6) / 1e6
                }));
            }
            return;
        }
        if let Some([x, y]) = camera.local(&pointer) {
            if let Some(Drag::Pan([sx, sy])) = self.drag {
                camera.center[0] += sx - x;
                camera.center[1] += sy - y;
            }
            self.cursor = Some([x, y]);
        }
    }

    const fn cancel(&mut self) {
        if matches!(self.drag, Some(Drag::Origin { .. })) {
            self.cursor = None;
        }
        self.moving = None;
        self.drag = None;
    }

    fn finish(
        &mut self,
        event: &PointerEvent,
        camera: &mut Camera,
        origin: Option<Origin>,
        send: SendCommand,
    ) {
        if let Some(Drag::Origin { id, point, .. }) = self.drag {
            if event.as_web_event().pointer_id() != id {
                return;
            }
            self.motion(event, camera);
            if let Some(next) = self.moving
                && origin.is_some_and(|o| !o.disabled)
                && next
                    .into_iter()
                    .zip(point)
                    .any(|(a, b)| (a - b).abs() > 0.0)
            {
                send.call(FootprintCommand::Move(next));
            }
        }
        self.cancel();
    }

    fn readout(&self) -> String {
        if let Some([x, y]) = self.moving {
            format!("Origin X {x}  Y {y} mm")
        } else if let Some([x, y]) = self.cursor {
            format!("X {}  Y {} mm", number(x), number(y))
        } else {
            "Drag to pan · Ctrl + wheel to zoom".into()
        }
    }
}

fn number(value: f64) -> String {
    let n = (value * 1e5).round() / 1e5;
    if n == 0.0 { "0".into() } else { n.to_string() }
}

fn render(view: &Snapshot, send: SendCommand) -> Element {
    let origin = view.origin;
    let initial = Camera::fit(view.bounds, origin.is_some());
    let mut camera = use_signal(|| initial);
    let mut interaction = use_signal(Interaction::default);
    use_effect(use_reactive((&view.bounds,), move |_| camera.set(initial)));
    use_effect(use_reactive((&view.revision,), move |_| {
        send.call(FootprintCommand::Measure);
    }));
    let inspect = use_callback(move |index| send.call(FootprintCommand::Inspect(index)));
    let current = *camera.read();
    let units = current.units(view.size);
    let moving = interaction.read().moving;
    let readout = interaction.read().readout();
    rsx! {
        figure {
            class: "fp-view",
            {toolbar(view, send, camera, initial)}
            svg {
                id: "{view.id}",
                role: "img",
                "aria-label": "Pad locations",
                "tabindex": "0",
                view_box: current.view_box(),
                onkeydown: move |event| camera.write().key(&event, initial),
                onpointerdown: move |event| interaction.write().start(&event, origin, current, units),
                onpointermove: move |event| interaction.write().motion(&event, &mut camera.write()),
                onpointerup: move |event| interaction.write().finish(&event, &mut camera.write(), origin, send),
                onpointercancel: move |_| interaction.write().cancel(),
                onlostpointercapture: move |_| interaction.write().cancel(),
                onwheel: move |event| {
                    let native = event.as_web_event();
                    if native.ctrl_key() {
                        event.prevent_default();
                        let step = if native.delta_y() < 0.0 { 1.25 } else { 0.8 };
                        camera.write().zoom(step, current.local(&native));
                    }
                },
                title { "Click a pad for dimensions. Drag to pan, Ctrl + wheel to zoom. Arrow keys pan and Home fits." }
                if let Some(origin) = origin {
                    g {
                        "data-origin-scene": "",
                        {view.drawing.render(inspect)}
                    }
                    {marker(origin, moving, units)}
                } else if let Some(transform) = &view.transform {
                    g {
                        transform: "{transform}",
                        {view.drawing.render(inspect)}
                    }
                } else {
                    {view.drawing.render(inspect)}
                }
            }
            {caption(view, current.factor, &readout)}
        }
    }
}

fn marker(origin: Origin, moving: Option<Point>, units: f64) -> Element {
    let point = moving.unwrap_or(origin.point);
    let x = point[0] - origin.base[0];
    let y = point[1] - origin.base[1];
    rsx! {
        g {
            class: "fp-origin",
            transform: "translate({x} {y}) scale({units})",
            title { "Drag to set the local origin" }
            circle {
                r: "12",
                fill: "transparent",
            }
            for (stroke, width) in [("#0c1722", 4), ("#ff8098", 2)] {
                g {
                    stroke: stroke,
                    stroke_width: "{width}",
                    fill: "none",
                    circle { r: "7" }
                    path { d: "M-14 0 H-3 M3 0 H14 M0 -14 V-3 M0 3 V14" }
                }
            }
        }
    }
}

fn toolbar(
    view: &Snapshot,
    send: SendCommand,
    mut camera: Signal<Camera>,
    initial: Camera,
) -> Element {
    let factor = camera.read().factor;
    let mut layers: Vec<&str> = view.layers.iter().map(String::as_str).collect();
    for layer in view.faces.iter().map(|face| &face.name).chain(
        view.pads
            .iter()
            .flat_map(|pad| pad.layers.iter().filter(|name| !name.contains(['*', '&']))),
    ) {
        if !layers.contains(&layer.as_str()) {
            layers.push(layer);
        }
    }
    let pad = if view.hint.is_some() {
        view.selected
    } else {
        -1
    };
    rsx! {
        div {
            class: "fp-tools",
            select {
                aria_label: "Footprint layer",
                value: "{view.layer}",
                onchange: move |event| send.call(FootprintCommand::Layer(event.value())),
                option { value: "all", "Layout" }
                for name in layers {
                    option {
                        key: "{name}",
                        value: "{name}",
                        "{name}"
                    }
                }
                option { value: "holes", "Drills" }
                if view.geometry.as_ref().is_some_and(|g| g.zones > 0) {
                    option { value: "zones", "Zones" }
                }
            }
            if !view.faces.is_empty() {
                select {
                    aria_label: "Inspect pad",
                    value: "{pad}",
                    onchange: move |event| if let Ok(index) = event.value().parse() {
                        send.call(FootprintCommand::Inspect(index));
                    },
                    option { value: "-1", "Inspect pad" }
                    for (i, item) in view.pads.iter().enumerate() {
                        option {
                            key: "{i}",
                            value: "{i}",
                            "Pad "
                            if item.number.is_empty() { "—" } else { "{item.number}" }
                            " · X {item.position[0]} Y {item.position[1]}"
                        }
                    }
                }
            }
            button {
                r#type: "button",
                aria_label: "Zoom out footprint",
                disabled: factor <= 0.25,
                onclick: move |_| camera.write().zoom(0.5, None),
                "−"
            }
            button {
                r#type: "button",
                aria_label: "Fit footprint",
                onclick: move |_| camera.set(initial),
                "Fit"
            }
            button {
                r#type: "button",
                aria_label: "Zoom in footprint",
                disabled: factor >= 128.0,
                onclick: move |_| camera.write().zoom(2.0, None),
                "+"
            }
            button {
                r#type: "button",
                aria_pressed: "{view.numbers}",
                onclick: move |_| send.call(FootprintCommand::Numbers),
                "Numbers"
            }
            if view.geometry.as_ref().is_some_and(|g| g.texts > 0) {
                button {
                    r#type: "button",
                    aria_pressed: "{view.labels}",
                    onclick: move |_| send.call(FootprintCommand::Labels),
                    "Text"
                }
            }
            if view.geometry.is_some() && view.origin.is_none() {
                button {
                    r#type: "button",
                    aria_pressed: "{view.board}",
                    onclick: move |_| send.call(FootprintCommand::Board),
                    "Board"
                }
            }
        }
    }
}

fn caption(view: &Snapshot, factor: f64, readout: &str) -> Element {
    let mode = if view.board { "Board" } else { "Local" };
    let zoom = number(factor);
    let paste = view.layer.ends_with(".Paste");
    let mask = view.layer.ends_with(".Mask");
    let missing = paste || (mask && view.pads.iter().any(|pad| pad.unresolved));
    let approximate = (paste || mask)
        && view
            .pads
            .iter()
            .any(|pad| matches!(pad.shape.as_str(), "custom" | "trapezoid"));
    rsx! {
        figcaption {
            div {
                class: "fp-readout",
                span { "{mode} · {zoom}×" }
                span { "{readout}" }
            }
            if let Some(g) = view.geometry.as_ref().filter(|_| view.board) {
                div { "Origin {g.translate[0]}, {g.translate[1]} mm · {g.rotate}° · Scale {g.scale[0]} × {g.scale[1]}" }
            }
            if !view.faces.is_empty() && view.layer == "all" {
                div {
                    class: "fp-faces",
                    for face in &view.faces {
                        span {
                            key: "{face.name}",
                            color: "{face.color}",
                            "{face.name}"
                        }
                    }
                    span { "Choose a layer to isolate its copper." }
                }
            }
            if !view.faces.is_empty() && missing {
                div {
                    class: "pad-outline-note",
                    "Per-layer copper does not specify mask or paste apertures. These pads are omitted."
                }
            }
            if let Some(hint) = &view.hint {
                div {
                    class: "fp-measure",
                    role: "status",
                    "{hint}"
                }
            }
            if let Some(g) = view.geometry.as_ref().filter(|g| !g.groups.is_empty()) {
                details {
                    summary { "Groups ({g.groups.len()})" }
                    for group in &g.groups {
                        div {
                            if group.name.is_empty() { "Unnamed" } else { "{group.name}" }
                            " · {group.members} members"
                        }
                    }
                }
            }
            if view.uncertain > 0 {
                div {
                    class: "pad-outline-note",
                    if !view.faces.is_empty() {
                        "Dashed boxes show only the bounds of copper faces with unverified outlines."
                    } else if view.uncertain == 1 {
                        "The dashed box marks a pad with an unverified outline."
                    } else {
                        "Dashed boxes mark {view.uncertain} pads with unverified outlines."
                    }
                }
            }
            if let Some(g) = &view.geometry {
                for warning in &g.warnings {
                    div {
                        class: "pad-outline-note",
                        "{warning}"
                    }
                }
            }
            if approximate {
                div {
                    class: "pad-outline-note",
                    "Custom and trapezoid aperture edges are approximate. Select a pad for its margins in mm."
                }
            }
            if view.labels && view.geometry.as_ref().is_some_and(|g| g.texts > 0) {
                div { "Text uses preview fonts." }
            }
        }
    }
}
