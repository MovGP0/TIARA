use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::{Deserialize, Serialize};
use wasm_bindgen::JsCast;

crate::instrument_view!(BoardViewer, Snapshot, ViewerCommand, render);

type Point = [f64; 2];

#[derive(Deserialize)]
struct Snapshot {
    name: String,
    width: f64,
    height: f64,
    size: String,
    parts: Vec<Part>,
    tracks: Vec<String>,
}

#[derive(Deserialize)]
struct Part {
    reference: String,
    footprint: String,
    value: String,
    rotation: i32,
    at: Option<Point>,
    pads: Vec<Pad>,
}

#[derive(Deserialize)]
struct Pad {
    number: String,
    at: Point,
    net: Option<String>,
}

impl Part {
    fn position(&self, pad: &Pad) -> String {
        let Some([x, y]) = self.at else {
            return "—".into();
        };
        let [a, b] = pad.at;
        let [dx, dy] = match self.rotation.rem_euclid(360) {
            90 => [-b, a],
            180 => [-a, -b],
            270 => [b, -a],
            _ => [a, b],
        };
        format!("{:.3}, {:.3} mm", x + dx, y + dy)
    }
}

#[derive(Clone, Copy, Serialize)]
struct Camera {
    spin: i32,
    tilt: i32,
    zoom: f64,
    x: f64,
    y: f64,
}

const fn angle(value: i32) -> i32 {
    (value + 180).rem_euclid(360) - 180
}

impl Camera {
    const fn new(spin: i32, tilt: i32) -> Self {
        Self {
            spin,
            tilt,
            zoom: 1.0,
            x: 0.0,
            y: 0.0,
        }
    }

    const fn back(self) -> bool {
        self.tilt.abs() > 90
    }

    fn zoom(&mut self, factor: f64) {
        self.zoom = (self.zoom * factor).clamp(0.25, 32.0);
    }

    const fn fit(&mut self) {
        *self = Self::new(self.spin, self.tilt);
    }

    fn keyboard(&mut self, event: &KeyboardEvent) {
        match event.key().to_string().as_str() {
            "ArrowUp" => self.tilt = angle(self.tilt + 5),
            "ArrowDown" => self.tilt = angle(self.tilt - 5),
            "ArrowLeft" => self.spin = angle(self.spin - 5),
            "ArrowRight" => self.spin = angle(self.spin + 5),
            "+" | "=" => self.zoom(1.25),
            "-" => self.zoom(0.8),
            "Home" => self.fit(),
            _ => return,
        }
        event.prevent_default();
    }
}

const PRESETS: [(&str, Camera); 3] = [
    ("Front", Camera::new(0, 0)),
    ("Angled", Camera::new(-22, 42)),
    ("Back", Camera::new(180, 180)),
];

const MASKS: [(&str, &str); 4] = [
    ("Green", "#14634e"),
    ("Blue", "#184a79"),
    ("Red", "#8d3439"),
    ("Black", "#292f38"),
];

enum Motion {
    Spin,
    Zoom,
    Pan,
}

struct Drag {
    id: i32,
    x: i32,
    y: i32,
    start: Camera,
    motion: Motion,
    viewport: web_sys::HtmlElement,
}

impl Drag {
    fn begin(event: &PointerEvent, start: Camera) -> Option<Self> {
        let pointer = event.as_web_event();
        if !pointer.is_primary() || pointer.button() > 2 {
            return None;
        }
        let viewport = pointer
            .target()?
            .dyn_into::<web_sys::Element>()
            .ok()?
            .closest(".pcb-orbit")
            .ok()??
            .dyn_into::<web_sys::HtmlElement>()
            .ok()?;
        let _ = viewport.focus();
        viewport.set_pointer_capture(pointer.pointer_id()).ok()?;
        let motion = match pointer.button() {
            2 => Motion::Zoom,
            1 => Motion::Pan,
            _ if pointer.shift_key() => Motion::Pan,
            _ => Motion::Spin,
        };
        Some(Self {
            id: pointer.pointer_id(),
            x: pointer.client_x(),
            y: pointer.client_y(),
            start,
            motion,
            viewport,
        })
    }

    fn update(&self, event: &PointerEvent, span: f64) -> Option<Camera> {
        let pointer = event.as_web_event();
        if pointer.pointer_id() != self.id {
            return None;
        }
        let dx = pointer.client_x() - self.x;
        let dy = pointer.client_y() - self.y;
        let mut next = self.start;
        match self.motion {
            Motion::Spin => {
                // Round half-degree steps toward positive infinity, including negative deltas.
                next.spin = angle(next.spin + (dx + 1).div_euclid(2));
                next.tilt = angle(next.tilt + (1 - dy).div_euclid(2));
            }
            Motion::Zoom => next.zoom((-f64::from(dy) / 160.0).exp()),
            Motion::Pan => {
                let pixels = self
                    .viewport
                    .client_width()
                    .min(self.viewport.client_height())
                    .max(1);
                let units = span / (f64::from(pixels) * next.zoom);
                next.x = f64::from(dx).mul_add(units, next.x);
                next.y = f64::from(dy).mul_add(units, next.y);
            }
        }
        Some(next)
    }
}

#[derive(Clone, Copy, Serialize)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Each PCB artwork layer can be toggled independently"
)]
struct Layers {
    copper: bool,
    holes: bool,
    silk: bool,
    assembly: bool,
    outline: bool,
    mirror: bool,
}

impl Default for Layers {
    fn default() -> Self {
        Self {
            copper: true,
            holes: true,
            silk: true,
            assembly: true,
            outline: false,
            mirror: false,
        }
    }
}

struct Viewer {
    camera: Camera,
    mask: String,
    thickness: f64,
    layers: [Layers; 2],
    reference: String,
}

impl Default for Viewer {
    fn default() -> Self {
        Self {
            camera: PRESETS[1].1,
            mask: MASKS[0].1.into(),
            thickness: 1.6,
            layers: [Layers::default(); 2],
            reference: String::new(),
        }
    }
}

#[derive(Serialize)]
#[serde(untagged)]
enum ViewerCommand {
    Close(&'static str),
    Projection {
        camera: Camera,
        mask: String,
        layers: Layers,
        thickness: f64,
        reference: String,
    },
}

fn render(snapshot: &Snapshot, send: Callback<ViewerCommand>) -> Element {
    let mut state = use_signal(Viewer::default);
    let mut drag = use_signal(|| None::<Drag>);
    use_effect(move || {
        let view = state.read();
        send.call(ViewerCommand::Projection {
            camera: view.camera,
            mask: view.mask.clone(),
            layers: view.layers[usize::from(view.camera.back())],
            thickness: view.thickness,
            reference: view.reference.clone(),
        });
    });
    let view = state.read();
    let placed = snapshot
        .parts
        .iter()
        .filter(|part| part.at.is_some())
        .count();
    let span = snapshot.width.hypot(snapshot.height).hypot(view.thickness) * 1.08;
    rsx! {
        header {
            h2 { "PCB Viewer " span { "{snapshot.name}" } }
            button {
                aria_label: "Close PCB Viewer",
                onclick: move |_| send.call(ViewerCommand::Close("close")),
                "×"
            }
        }
        div { class: "pcb-view-content",
            section {
                {tools(state)}
                div {
                    class: "pcb-orbit",
                    "data-rsx-slot": "projection",
                    display: "block",
                    tabindex: "0",
                    role: "group",
                    aria_label: "Rotate board",
                    onmounted: move |event| async move { let _ = event.set_focus(true).await; },
                    onkeydown: move |event| state.write().camera.keyboard(&event),
                    onpointerdown: move |event| {
                        if let Some(active) = Drag::begin(&event, state.peek().camera) {
                            drag.set(Some(active));
                        }
                    },
                    onpointermove: move |event| {
                        if let Some(next) = drag.peek().as_ref().and_then(|active| active.update(&event, span)) {
                            state.write().camera = next;
                        }
                    },
                    onlostpointercapture: move |_| drag.set(None),
                    oncontextmenu: move |event| event.prevent_default(),
                    onwheel: move |event| state.write().camera.zoom((-event.as_web_event().delta_y() * 0.002).exp()),
                }
                div { class: "pcb-view-stats",
                    span { "{snapshot.size} mm · {placed} of {snapshot.parts.len()} placed" }
                    span { "Spin {view.camera.spin}° · Tilt {view.camera.tilt}°" }
                }
            }
            aside {
                {appearance(snapshot, state)}
                {inspect(snapshot, state)}
            }
        }
        footer { "Drag or use arrows to rotate · Wheel or right-drag to zoom · Shift-drag to pan · Home to fit" }
    }
}

fn tools(mut state: Signal<Viewer>) -> Element {
    let camera = state.read().camera;
    let percent = (camera.zoom * 100.0).round();
    rsx! {
        div { class: "pcb-view-tools",
            for (label, preset) in PRESETS {
                button {
                    onclick: move |_| state.write().camera = preset,
                    aria_pressed: "{angle(preset.spin) == angle(camera.spin) && angle(preset.tilt) == angle(camera.tilt)}",
                    "{label}"
                }
            }
            span {}
            button {
                aria_label: "Zoom out",
                disabled: camera.zoom <= 0.25,
                onclick: move |_| state.write().camera.zoom(0.8),
                "−"
            }
            output { "{percent}%" }
            button {
                aria_label: "Zoom in",
                disabled: camera.zoom >= 32.0,
                onclick: move |_| state.write().camera.zoom(1.25),
                "+"
            }
            button {
                onclick: move |_| state.write().camera.fit(),
                "Fit"
            }
        }
    }
}

#[derive(Clone, Copy)]
enum Artwork {
    Copper,
    Holes,
    Silk,
    Assembly,
}

fn appearance(snapshot: &Snapshot, mut state: Signal<Viewer>) -> Element {
    let view = state.read();
    let back = view.camera.back();
    let edge = view.camera.tilt.abs() == 90;
    let index = usize::from(back);
    let layers = view.layers[index];
    let side = if back { "back" } else { "front" };
    let count = snapshot
        .tracks
        .iter()
        .filter(|layer| *layer == side)
        .count();
    let controls = [
        (Artwork::Copper, "Copper", layers.copper),
        (Artwork::Holes, "Drill holes", layers.holes),
        (Artwork::Silk, "Silkscreen", layers.silk),
        (Artwork::Assembly, "Assembly", layers.assembly),
    ];
    rsx! {
        section {
            h3 {
                if edge { "Edge view" }
                else if back { "Back layers" }
                else { "Front layers" }
            }
            for (layer, label, checked) in controls {
                label {
                    input {
                        r#type: "checkbox",
                        checked,
                        disabled: edge,
                        onchange: move |event| {
                            let active = &mut state.write().layers[index];
                            let flag = match layer {
                                Artwork::Copper => &mut active.copper,
                                Artwork::Holes => &mut active.holes,
                                Artwork::Silk => &mut active.silk,
                                Artwork::Assembly => &mut active.assembly,
                            };
                            *flag = event.checked();
                        },
                    }
                    "{label}"
                    if matches!(layer, Artwork::Copper) { small { "{count} tracks" } }
                }
            }
        }
        section {
            h3 { "Appearance" }
            label {
                "Mask"
                select {
                    value: "{view.mask}",
                    onchange: move |event| state.write().mask = event.value(),
                    for (label, color) in MASKS {
                        option {
                            value: "{color}",
                            selected: view.mask == color,
                            "{label}"
                        }
                    }
                }
            }
            label {
                "Thickness "
                small { "{view.thickness} mm" }
                input {
                    r#type: "range",
                    min: "0.2",
                    max: "4",
                    step: "0.1",
                    value: "{view.thickness}",
                    oninput: move |event| if let Ok(value) = event.value().parse() {
                        state.write().thickness = value;
                    },
                }
            }
            small { "Preview only. Thickness and color do not change the board." }
        }
    }
}

fn inspect(snapshot: &Snapshot, mut state: Signal<Viewer>) -> Element {
    let view = state.read();
    let selected = snapshot
        .parts
        .iter()
        .find(|part| part.reference == view.reference);
    rsx! {
        section {
            h3 { "Inspect footprint" }
            select {
                aria_label: "Inspect footprint",
                value: "{view.reference}",
                onchange: move |event| state.write().reference = event.value(),
                option {
                    value: "",
                    selected: view.reference.is_empty(),
                    "All components"
                }
                for part in &snapshot.parts {
                    option {
                        value: "{part.reference}",
                        selected: part.reference == view.reference,
                        "{part.reference} · {part.value}"
                        if part.at.is_none() { " (unplaced)" }
                    }
                }
            }
            if let Some(part) = selected {
                strong { "{part.footprint}" }
                small {
                    if let Some([x, y]) = part.at { "{x:.3}, {y:.3} mm · {part.rotation}°" }
                    else { "Unplaced" }
                }
                table {
                    thead {
                        tr { th { "Pin" } th { "Net" } th { "Board position" } }
                    }
                    tbody {
                        for pad in &part.pads {
                            tr {
                                td { if pad.number.is_empty() { "—" } else { "{pad.number}" } }
                                td { {pad.net.as_deref().unwrap_or("—")} }
                                td { "{part.position(pad)}" }
                            }
                        }
                    }
                }
            }
        }
    }
}
