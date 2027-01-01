//! Shared instrument controls. Keep the lamp separate from the accessible name.
use dioxus::prelude::*;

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
