use std::{collections::BTreeSet, f64::consts::FRAC_PI_2};

use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::{Deserialize, Serialize};
use wasm_bindgen::{JsCast, JsValue};

#[derive(Deserialize)]
struct Viewport {
    label: String,
    triangles: Vec<u32>,
    hidden: Option<BTreeSet<usize>>,
}

impl Viewport {
    fn count(&self) -> String {
        let count: u32 = self
            .triangles
            .iter()
            .enumerate()
            .filter(|(index, _)| {
                self.hidden
                    .as_ref()
                    .is_none_or(|hidden| !hidden.contains(index))
            })
            .map(|(_, triangles)| triangles)
            .sum();
        let format = js_sys::Intl::NumberFormat::new(&js_sys::Array::new(), &js_sys::Object::new());
        format
            .format()
            .call1(&JsValue::UNDEFINED, &count.into())
            .ok()
            .and_then(|value| value.as_string())
            .unwrap_or_else(|| count.to_string())
    }
}

#[derive(Clone, Copy, Serialize)]
struct CameraCommand {
    yaw: f64,
    pitch: f64,
    zoom: f64,
}

const HOME: CameraCommand = CameraCommand {
    yaw: 0.7,
    pitch: 0.6,
    zoom: 1.0,
};

impl CameraCommand {
    fn orbit(&mut self, dx: f64, dy: f64) {
        self.yaw -= dx;
        self.pitch = (self.pitch + dy).clamp(-FRAC_PI_2, FRAC_PI_2);
    }

    fn magnify(&mut self, factor: f64) {
        self.zoom = (self.zoom * factor).clamp(0.25, 8.0);
    }

    const fn face(&mut self, pitch: f64) {
        self.yaw = 0.0;
        self.pitch = pitch;
    }
}

#[derive(Clone, Copy)]
struct Drag {
    pointer: i32,
    x: f64,
    y: f64,
}

fn keyboard(event: &KeyboardEvent, mut camera: Signal<CameraCommand>) {
    match event.key() {
        Key::ArrowLeft => camera.write().orbit(-0.15, 0.0),
        Key::ArrowRight => camera.write().orbit(0.15, 0.0),
        Key::ArrowUp => camera.write().orbit(0.0, -0.15),
        Key::ArrowDown => camera.write().orbit(0.0, 0.15),
        Key::Character(key) if matches!(key.as_str(), "+" | "=") => camera.write().magnify(1.25),
        Key::Character(key) if key == "-" => camera.write().magnify(0.8),
        Key::Home => camera.set(HOME),
        _ => return,
    }
    event.prevent_default();
    event.stop_propagation();
    event.as_web_event().stop_propagation();
}

crate::instrument_view!(ModelViewport, Viewport, CameraCommand, viewport);

fn viewport(view: &Viewport, send: Callback<CameraCommand>) -> Element {
    let mut camera = use_signal(|| HOME);
    let mut drag = use_signal(|| None::<Drag>);
    use_effect(move || send.call(camera()));
    let source = use_context::<Signal<Viewport>>();
    let count = use_memo(move || source.read().count());
    rsx! {
        figure {
            class: "model-preview",
            canvas {
                tabindex: "0",
                role: "img",
                aria_label: "{view.label}",
                onpointerdown: move |event| {
                    let pointer = event.as_web_event();
                    if pointer.button() != 0 || !pointer.is_primary() {
                        return;
                    }
                    if let Some(node) = pointer.target().and_then(|target| target.dyn_into::<web_sys::Element>().ok()) {
                        let _ = node.set_pointer_capture(pointer.pointer_id());
                        drag.set(Some(Drag {
                            pointer: pointer.pointer_id(),
                            x: f64::from(pointer.client_x()),
                            y: f64::from(pointer.client_y()),
                        }));
                    }
                },
                onpointermove: move |event| {
                    let pointer = event.as_web_event();
                    let Some(start) = *drag.peek() else { return };
                    if pointer.pointer_id() != start.pointer {
                        return;
                    }
                    let x = f64::from(pointer.client_x());
                    let y = f64::from(pointer.client_y());
                    camera.write().orbit((x - start.x) / 100.0, (y - start.y) / 100.0);
                    drag.set(Some(Drag { x, y, ..start }));
                },
                onlostpointercapture: move |_| drag.set(None),
                onkeydown: move |event| keyboard(&event, camera),
                onwheel: move |event| {
                    event.prevent_default();
                    let factor = if event.as_web_event().delta_y() < 0.0 { 1.1 } else { 1.0 / 1.1 };
                    camera.write().magnify(factor);
                },
            }
            {controls(camera, view.hidden.is_some())}
            figcaption {
                "{count} triangles · Drag or use arrows to rotate · Scroll or use +/− to zoom"
            }
        }
    }
}

fn controls(mut camera: Signal<CameraCommand>, assembly: bool) -> Element {
    let percent = (camera().zoom * 100.0).round();
    rsx! {
        div {
            class: "model-controls",
            button {
                r#type: "button",
                onclick: move |_| camera.write().face(FRAC_PI_2),
                "Top"
            }
            button {
                r#type: "button",
                onclick: move |_| camera.write().face(0.0),
                "Front"
            }
            if assembly {
                button {
                    r#type: "button",
                    onclick: move |_| camera.write().face(-FRAC_PI_2),
                    "Bottom"
                }
            }
            button {
                r#type: "button",
                onclick: move |_| camera.set(HOME),
                "Reset view"
            }
            button {
                r#type: "button",
                aria_label: "Zoom out",
                onclick: move |_| camera.write().magnify(0.8),
                "−"
            }
            span { "{percent}%" }
            button {
                r#type: "button",
                aria_label: "Zoom in",
                onclick: move |_| camera.write().magnify(1.25),
                "+"
            }
        }
    }
}
