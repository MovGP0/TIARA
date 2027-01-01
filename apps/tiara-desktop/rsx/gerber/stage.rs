use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use tiara_artwork::Point;
use wasm_bindgen::JsCast;
use web_sys::HtmlElement;

use super::{Command, Snapshot};

const PAN_STEP: f64 = 48.0;
const WHEEL_NOTCH: f64 = 100.0;

fn stage(event: &web_sys::MouseEvent) -> Option<HtmlElement> {
    event
        .target()?
        .dyn_into::<web_sys::Element>()
        .ok()?
        .closest("[data-gerber-stage]")
        .ok()??
        .dyn_into()
        .ok()
}

fn client(event: &web_sys::MouseEvent) -> Point {
    Point {
        x: f64::from(event.client_x()),
        y: f64::from(event.client_y()),
    }
}

fn local(element: &HtmlElement, at: Point) -> Point {
    let rect = element.get_bounding_client_rect();
    Point {
        x: at.x - rect.left(),
        y: at.y - rect.top(),
    }
}

fn press(event: &PointerEvent, send: Callback<Command>) {
    let pointer = event.as_web_event();
    if !matches!(pointer.button(), 0 | 1) {
        return;
    }
    let Some(node) = stage(&pointer) else { return };
    event.prevent_default();
    let _ = node.focus();
    let id = pointer.pointer_id();
    if node.set_pointer_capture(id).is_ok() {
        send.call(Command::Press {
            id,
            client: client(&pointer),
        });
    }
}

fn track(event: &PointerEvent, send: Callback<Command>) {
    let pointer = event.as_web_event();
    let Some(node) = stage(&pointer) else { return };
    let client = client(&pointer);
    send.call(Command::Track {
        id: pointer.pointer_id(),
        client,
        local: local(&node, client),
    });
}

fn release(event: &PointerEvent, send: Callback<Command>) {
    let pointer = event.as_web_event();
    let id = pointer.pointer_id();
    if let Some(node) = stage(&pointer)
        && node.has_pointer_capture(id)
    {
        let _ = node.release_pointer_capture(id);
    }
    send.call(Command::Release(id));
}

fn wheel(event: &WheelEvent, send: Callback<Command>) {
    let native = event.as_web_event();
    let Some(node) = stage(&native) else { return };
    event.prevent_default();
    let steps = if native.delta_mode() == web_sys::WheelEvent::DOM_DELTA_PIXEL {
        -native.delta_y() / WHEEL_NOTCH
    } else {
        -js_sys::Math::sign(native.delta_y())
    };
    send.call(Command::Wheel {
        steps,
        at: local(&node, client(&native)),
    });
}

fn keyboard(event: &KeyboardEvent, send: Callback<Command>) {
    let native = event.as_web_event();
    if native.is_composing() || native.ctrl_key() || native.meta_key() || native.alt_key() {
        return;
    }
    let command = match event.key() {
        Key::ArrowLeft => Command::Pan(Point {
            x: PAN_STEP,
            y: 0.0,
        }),
        Key::ArrowRight => Command::Pan(Point {
            x: -PAN_STEP,
            y: 0.0,
        }),
        Key::ArrowUp => Command::Pan(Point {
            x: 0.0,
            y: PAN_STEP,
        }),
        Key::ArrowDown => Command::Pan(Point {
            x: 0.0,
            y: -PAN_STEP,
        }),
        Key::Character(key) => match key.as_str() {
            "+" | "=" => Command::ZoomIn,
            "-" => Command::ZoomOut,
            "0" => Command::Fit,
            _ => return,
        },
        _ => return,
    };
    event.prevent_default();
    send.call(command);
}

pub(super) fn render(view: &Snapshot, send: Callback<Command>) -> Element {
    let shown = view.panel.visible.iter().filter(|&&value| value).count();
    let total = view.layers.len();
    let mapping = view.navigation.mapping;
    let scale = mapping.map(|v| v.scale.to_string());
    let offset_x = mapping.map(|v| v.offset_x.to_string());
    let offset_y = mapping.map(|v| v.offset_y.to_string());
    rsx! {
        div {
            class: "gerber-stage",
            "data-gerber-stage": "true",
            tabindex: "0",
            aria_label: "Gerber artwork view",
            "aria-keyshortcuts": "ArrowLeft ArrowRight ArrowUp ArrowDown + - 0",
            onmounted: move |_| send.call(Command::StageReady),
            onpointerdown: move |event| if mapping.is_some() { press(&event, send); },
            onpointermove: move |event| track(&event, send),
            onpointerup: move |event| release(&event, send),
            onpointercancel: move |event| release(&event, send),
            onlostpointercapture: move |event| send.call(Command::Release(event.as_web_event().pointer_id())),
            onpointerleave: move |_| send.call(Command::Leave),
            onwheel: move |event| wheel(&event, send),
            onkeydown: move |event| keyboard(&event, send),
            canvas {
                role: "img",
                aria_label: "Gerber artwork, {shown} of {total} layers visible",
                "data-scale": scale,
                "data-offset-x": offset_x,
                "data-offset-y": offset_y,
            }
            if view.extent.is_none() {
                p {
                    class: "gerber-empty",
                    role: "status",
                    "The opened Gerber files contain no drawable artwork."
                }
            }
        }
    }
}
