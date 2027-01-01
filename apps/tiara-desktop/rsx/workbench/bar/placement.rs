use dioxus::prelude::*;
use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{Element, HtmlElement};

pub(super) fn focus(frame: &Element, path: &[usize]) {
    let selector = format!("[data-anchor='{}']", super::key(path));
    if let Ok(Some(menu)) = frame.query_selector(&selector) {
        let node = menu
            .query_selector(":scope > button:not(:disabled)")
            .ok()
            .flatten()
            .unwrap_or(menu);
        if let Ok(target) = node.dyn_into::<HtmlElement>() {
            let _ = target.focus();
        }
    }
}

fn position(frame: &Element, popup: &HtmlElement, width: f64, height: f64) -> Option<()> {
    let path = popup.get_attribute("data-anchor")?;
    let nested = path.contains('-');
    let anchor = frame
        .query_selector(&format!("[data-menu-path='{path}']"))
        .ok()??;
    let footer = !nested && anchor.closest("dialog footer").ok()?.is_some();
    let button = anchor.get_bounding_client_rect();
    let rect = popup.get_bounding_client_rect();
    let left = if nested {
        let preferred = button.right() - 3.0;
        if preferred + rect.width() > width - 8.0 {
            button.left() - rect.width() + 3.0
        } else {
            preferred
        }
    } else if footer {
        button.right() - rect.width()
    } else {
        button.left()
    };
    let top = if footer {
        button.top() - 5.0 - rect.height()
    } else if nested {
        button.top() - 5.0
    } else {
        button.bottom() + 5.0
    };
    let left = left.min(width - rect.width() - 8.0).max(8.0);
    let top = top.min(height - rect.height() - 8.0).max(8.0);
    popup
        .style()
        .set_property("left", &format!("{left}px"))
        .ok()?;
    popup.style().set_property("top", &format!("{top}px")).ok()
}

pub(super) fn place(frame: &Element) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(width) = window.inner_width().ok().and_then(|value| value.as_f64()) else {
        return;
    };
    let Some(height) = window.inner_height().ok().and_then(|value| value.as_f64()) else {
        return;
    };
    if let Ok(nodes) = frame.query_selector_all(":scope > .menu-popup") {
        for index in 0..nodes.length() {
            if let Some(node) = nodes
                .item(index)
                .and_then(|node| node.dyn_into::<HtmlElement>().ok())
            {
                position(frame, &node, width, height);
            }
        }
    }
}

pub(super) struct Listeners(Closure<dyn Fn()>);
impl Listeners {
    pub(super) fn new(frame: Signal<Option<Element>>) -> Self {
        let listener = Self(Closure::new(move || {
            if let Some(frame) = frame.peek().as_ref() {
                place(frame);
            }
        }));
        if let Some(window) = web_sys::window() {
            let callback = listener.0.as_ref().unchecked_ref();
            let _ = window.add_event_listener_with_callback("resize", callback);
            let _ = window.add_event_listener_with_callback_and_bool("scroll", callback, true);
        }
        listener
    }
}
impl Drop for Listeners {
    fn drop(&mut self) {
        if let Some(window) = web_sys::window() {
            let callback = self.0.as_ref().unchecked_ref();
            let _ = window.remove_event_listener_with_callback("resize", callback);
            let _ = window.remove_event_listener_with_callback_and_bool("scroll", callback, true);
        }
    }
}
