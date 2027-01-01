use super::Pin;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    pins: Vec<Pin>,
    shared: Vec<bool>,
    disabled: Option<bool>,
    focus: Option<String>,
    can_focus: bool,
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum PinEvent {
    Select { index: usize, choice: usize },
    Focus { index: Option<usize> },
}

crate::instrument_view!(PinFunctions, Snapshot, PinEvent, render);

fn render(view: &Snapshot, send: Callback<PinEvent>) -> Element {
    let mut query = use_signal(String::new);
    let search = query.read().trim().to_lowercase();
    let pins: Vec<_> = view
        .pins
        .iter()
        .enumerate()
        .filter(|(_, pin)| !pin.hidden && !pin.roles().is_empty())
        .collect();
    let count = pins.len();
    if count == 0 {
        return rsx! {};
    }
    let matches: Vec<_> = pins
        .into_iter()
        .filter(|(_, pin)| {
            search.is_empty()
                || pin.number.to_lowercase().contains(&search)
                || pin
                    .roles()
                    .iter()
                    .any(|role| role.name.to_lowercase().contains(&search))
        })
        .collect();
    rsx! {
        fieldset {
            class: "pin-functions",
            disabled: view.disabled.unwrap_or_default(),
            legend { "Pin functions ({count})" }
            if count > 6 {
                input {
                    r#type: "search",
                    aria_label: "Filter pin functions",
                    placeholder: "Find a pin or function",
                    value: "{query}",
                    oninput: move |event| query.set(event.value()),
                }
            }
            div {
                if matches.is_empty() { small { "No matching pin functions" } }
                for (index, pin) in matches {
                    {choice(view, index, pin, send)}
                }
            }
        }
    }
}

fn choice(view: &Snapshot, index: usize, pin: &Pin, send: Callback<PinEvent>) -> Element {
    let active = view.focus.as_ref() == Some(&pin.number);
    let zoom = format!("Zoom to pin {}", pin.number);
    let selected = pin.function.unwrap_or_default();
    let shared = view.shared.get(index).copied().unwrap_or_default();
    rsx! {
        div {
            class: "pin-choice",
            if view.can_focus {
                button {
                    r#type: "button",
                    aria_pressed: "{active}",
                    aria_label: "{zoom}",
                    title: if active { "Show whole symbol" } else { zoom.as_str() },
                    onclick: move |_| send.call(PinEvent::Focus { index: (!active).then_some(index) }),
                    "{pin.number}"
                }
            } else {
                span { "{pin.number}" }
            }
            select {
                aria_label: "Pin {pin.number} function",
                value: "{selected}",
                onchange: move |event| {
                    if let Ok(choice) = event.value().parse() {
                        send.call(PinEvent::Select { index, choice });
                    }
                },
                for (i, role) in pin.roles().iter().enumerate() {
                    option {
                        value: "{i}",
                        selected: selected == i,
                        disabled: shared && (role.electrical == "no_connect" || role.name.trim().is_empty() || role.name == "~"),
                        if role.name.is_empty() { "Unnamed" } else { "{role.name}" }
                        " · {role.electrical} · {role.shape}"
                        if i == 0 { " (default)" }
                    }
                }
            }
        }
    }
}
