//! Native window movement and keyboard bindings. Do not intercept the browser's
//! own clipboard shortcuts while the editor or output has focus.
use super::{Action, InterpreterCommand};
use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use wasm_bindgen::{JsCast, prelude::wasm_bindgen};
use web_sys::{HtmlElement, HtmlTextAreaElement};

fn move_to(panel: &HtmlElement, x: f64, y: f64) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let bounds = panel.get_bounding_client_rect();
    let width = window
        .inner_width()
        .ok()
        .and_then(|v| v.as_f64())
        .unwrap_or_default();
    let height = window
        .inner_height()
        .ok()
        .and_then(|v| v.as_f64())
        .unwrap_or_default();
    for (name, value) in [
        ("left", x.min(width - bounds.width()).max(0.0)),
        ("top", y.min(height - bounds.height()).max(0.0)),
    ] {
        let _ = panel.style().set_property(name, &format!("{value}px"));
    }
}

#[wasm_bindgen]
pub fn fit_interpreter(panel: &HtmlElement) {
    if panel.hidden() {
        return;
    }
    if panel
        .style()
        .get_property_value("left")
        .unwrap_or_default()
        .is_empty()
    {
        let height = web_sys::window()
            .and_then(|w| w.inner_height().ok())
            .and_then(|h| h.as_f64())
            .unwrap_or_default();
        move_to(panel, 32.0, (height - 530.0).max(12.0));
    } else {
        let bounds = panel.get_bounding_client_rect();
        move_to(panel, bounds.left(), bounds.top());
    }
}

fn header(target: &web_sys::Element) -> Option<(HtmlElement, HtmlElement)> {
    let head = target
        .closest(".interpreter-window > header")
        .ok()??
        .dyn_into::<HtmlElement>()
        .ok()?;
    let panel = head.parent_element()?.dyn_into::<HtmlElement>().ok()?;
    Some((head, panel))
}

pub(super) fn down(event: &PointerEvent, mut drag: Signal<[i32; 2]>) {
    let pointer = event.as_web_event();
    if pointer.button() != 0 || !pointer.is_primary() {
        return;
    }
    let Some(target) = pointer
        .target()
        .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
    else {
        return;
    };
    if target.closest("button").ok().flatten().is_some() {
        return;
    }
    let Some((head, panel)) = header(&target) else {
        return;
    };
    event.prevent_default();
    let _ = head.focus();
    drag.set([
        pointer.client_x() - panel.offset_left(),
        pointer.client_y() - panel.offset_top(),
    ]);
    let _ = head.set_pointer_capture(pointer.pointer_id());
}

pub(super) fn moved(event: &PointerEvent, drag: Signal<[i32; 2]>) {
    let pointer = event.as_web_event();
    let Some(target) = pointer
        .target()
        .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
    else {
        return;
    };
    let Some((head, panel)) = header(&target) else {
        return;
    };
    if head.has_pointer_capture(pointer.pointer_id()) {
        let [x, y] = *drag.peek();
        move_to(
            &panel,
            f64::from(pointer.client_x() - x),
            f64::from(pointer.client_y() - y),
        );
    }
}

fn nudge(target: &web_sys::Element, key: &str) -> bool {
    let (dx, dy) = match key {
        "ArrowLeft" => (-10, 0),
        "ArrowRight" => (10, 0),
        "ArrowUp" => (0, -10),
        "ArrowDown" => (0, 10),
        _ => return false,
    };
    let Some((_, panel)) = header(target) else {
        return false;
    };
    move_to(
        &panel,
        f64::from(panel.offset_left() + dx),
        f64::from(panel.offset_top() + dy),
    );
    true
}

fn control(key: &str, shift: bool) -> Option<Action> {
    Some(match key {
        "n" => Action::New,
        "o" => Action::Open,
        "s" if shift => Action::SaveAs,
        "s" => Action::Save,
        "a" => Action::SelectAll,
        "z" if shift => Action::Redo,
        "z" => Action::Undo,
        "y" => Action::Redo,
        "x" => Action::Cut,
        "c" => Action::Copy,
        "v" => Action::Paste,
        "delete" => Action::Delete,
        "f" => Action::Find,
        "r" => Action::Replace,
        _ => return None,
    })
}

pub(super) fn shortcut(
    event: &KeyboardEvent,
    busy: bool,
    help: bool,
    send: Callback<InterpreterCommand>,
) {
    let keyboard = event.as_web_event();
    keyboard.stop_propagation();
    if keyboard.default_prevented() || keyboard.is_composing() || keyboard.alt_key() {
        return;
    }
    let Some(target) = keyboard
        .target()
        .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
    else {
        return;
    };
    if target.matches("header").unwrap_or(false) && nudge(&target, &keyboard.key()) {
        event.prevent_default();
        return;
    }
    let key = keyboard.key().to_ascii_lowercase();
    let action = if keyboard.ctrl_key() || keyboard.meta_key() {
        if matches!(key.as_str(), "x" | "c" | "v")
            && (target.is_instance_of::<HtmlTextAreaElement>()
                || target.matches(".interpreter-output pre").unwrap_or(false))
        {
            return;
        }
        control(&key, keyboard.shift_key())
    } else {
        match key.as_str() {
            "f1" if !keyboard.shift_key() => {
                event.prevent_default();
                (help && !keyboard.repeat()).then_some(Action::Help)
            }
            "f9" => Some(Action::RunMenu),
            "f3" => Some(Action::Again),
            "escape" if busy => Some(Action::Stop),
            "escape" => Some(Action::Close),
            _ => None,
        }
    };
    if let Some(action) = action {
        event.prevent_default();
        if !busy || matches!(action, Action::Stop) {
            send.call(InterpreterCommand::ActionCommand { action });
        }
    }
}
