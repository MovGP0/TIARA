//! Shared instrument controls. Keep the lamp separate from the accessible name.
use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use wasm_bindgen::JsCast;

pub(super) fn key<C: Clone + 'static>(
    label: &str,
    pressed: Option<bool>,
    disabled: bool,
    send: Callback<C>,
    action: C,
) -> Element {
    rsx! {
        button { class: "vi-key", r#type: "button", disabled,
            aria_pressed: pressed.map(|v| v.to_string()),
            onclick: move |_| send.call(action.clone()),
            if pressed.is_some() { span { class: "vi-lamp", aria_hidden: "true" } }
            "{label}"
        }
    }
}

pub(super) fn status(state: &str) -> Element {
    rsx! { div { class: "vi-status", role: "status", "data-state": state, strong { "{state}" } } }
}

pub(super) fn slot(name: &str) -> Element {
    rsx! { div { "data-rsx-slot": name } }
}

pub(super) fn commit_on_enter(event: &KeyboardEvent) {
    if event.key() == Key::Enter {
        event.prevent_default();
        if let Some(input) = event
            .as_web_event()
            .target()
            .and_then(|node| node.dyn_into::<web_sys::HtmlElement>().ok())
        {
            let _ = input.blur();
        }
    }
}

pub(super) fn input_element(event: &FocusEvent) -> Option<web_sys::HtmlInputElement> {
    event.as_web_event().target()?.dyn_into().ok()
}
pub(super) mod file;
pub(super) mod inputs;
mod leads;
mod panel;
