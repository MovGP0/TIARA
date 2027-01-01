use super::super::{EquationCommand, SendCommand};
use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use wasm_bindgen::prelude::*;
use web_sys::HtmlElement;

fn viewport() -> Option<(f64, f64)> {
    let window = web_sys::window()?;
    Some((
        window.inner_width().ok()?.as_f64()?,
        window.inner_height().ok()?.as_f64()?,
    ))
}

fn place(frame: &HtmlElement, x: f64, y: f64) {
    let Some((width, height)) = viewport() else {
        return;
    };
    let bounds = frame.get_bounding_client_rect();
    let left = x.min(width - bounds.width()).max(0.0);
    let top = y.min(height - bounds.height()).max(0.0);
    let _ = frame.style().set_property("left", &format!("{left}px"));
    let _ = frame.style().set_property("top", &format!("{top}px"));
}

#[wasm_bindgen]
pub fn fit_equation_window(frame: &HtmlElement) {
    let bounds = frame.get_bounding_client_rect();
    if bounds.width() <= 0.0 {
        return;
    }
    if frame
        .style()
        .get_property_value("left")
        .is_ok_and(|value| value.is_empty())
    {
        if let Some((width, _)) = viewport() {
            place(frame, (width - 800.0).max(12.0), 80.0);
        }
    } else {
        place(frame, bounds.left(), bounds.top());
    }
}

fn window_of(header: &HtmlElement) -> Option<HtmlElement> {
    header.closest(".equation-window").ok()??.dyn_into().ok()
}

struct Drag {
    frame: HtmlElement,
    start_x: f64,
    start_y: f64,
    pointer: i32,
}

impl Drag {
    fn start(event: &PointerEvent) -> Option<Self> {
        let pointer = event.as_web_event();
        let target = pointer.target()?.dyn_into::<HtmlElement>().ok()?;
        if !pointer.is_primary()
            || pointer.button() != 0
            || target.closest("button").ok()?.is_some()
        {
            return None;
        }
        let header = target
            .closest(".equation-window-heading")
            .ok()??
            .dyn_into::<HtmlElement>()
            .ok()?;
        let frame = window_of(&header)?;
        event.prevent_default();
        let _ = header.focus();
        header.set_pointer_capture(pointer.pointer_id()).ok()?;
        let bounds = frame.get_bounding_client_rect();
        Some(Self {
            frame,
            start_x: bounds.left() - f64::from(pointer.client_x()),
            start_y: bounds.top() - f64::from(pointer.client_y()),
            pointer: pointer.pointer_id(),
        })
    }

    fn update(&self, event: &PointerEvent) {
        let pointer = event.as_web_event();
        if pointer.pointer_id() == self.pointer {
            place(
                &self.frame,
                self.start_x + f64::from(pointer.client_x()),
                self.start_y + f64::from(pointer.client_y()),
            );
        }
    }
}

fn nudge(event: &KeyboardEvent) -> Option<()> {
    let header = event
        .as_web_event()
        .target()?
        .dyn_into::<HtmlElement>()
        .ok()?;
    if !header.matches(".equation-window-heading").ok()? {
        return None;
    }
    let frame = window_of(&header)?;
    let (dx, dy) = match event.key() {
        Key::ArrowUp => (0.0, -10.0),
        Key::ArrowDown => (0.0, 10.0),
        Key::ArrowLeft => (-10.0, 0.0),
        Key::ArrowRight => (10.0, 0.0),
        _ => return None,
    };
    event.prevent_default();
    let bounds = frame.get_bounding_client_rect();
    place(&frame, bounds.left() + dx, bounds.top() + dy);
    Some(())
}

pub(in super::super) fn heading(title: &str, busy: bool, send: SendCommand) -> Element {
    let mut drag = use_signal(|| None::<Drag>);
    rsx! {
        header {
            class: "equation-window-heading",
            tabindex: "0",
            aria_label: "Move Equation Editor",
            onpointerdown: move |event| {
                if let Some(next) = Drag::start(&event) {
                    drag.set(Some(next));
                }
            },
            onpointermove: move |event| {
                if let Some(active) = drag.peek().as_ref() {
                    active.update(&event);
                }
            },
            onpointerup: move |event| {
                if drag.peek().as_ref().is_some_and(|active| active.pointer == event.as_web_event().pointer_id()) {
                    drag.set(None);
                }
            },
            onpointercancel: move |_| drag.set(None),
            onlostpointercapture: move |_| drag.set(None),
            onkeydown: move |event| { let _ = nudge(&event); },
            h2 { id: title, "Equation Editor" }
            button {
                r#type: "button",
                aria_label: "Close Equation Editor",
                disabled: busy,
                onclick: move |_| send.call(EquationCommand::Close),
                "×"
            }
        }
    }
}
