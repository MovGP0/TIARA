//! Shared controls for the sixteen-channel digital instruments.
use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use wasm_bindgen::JsCast;

pub fn commit_on_enter(event: &KeyboardEvent) {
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

pub fn input_element(event: &FocusEvent) -> Option<web_sys::HtmlInputElement> {
    event.as_web_event().target()?.dyn_into().ok()
}

#[component]
pub fn NumberField(
    label: &'static str,
    value: f64,
    #[props(default)] min: f64,
    max: f64,
    #[props(default)] fraction: bool,
    oncommit: Callback<f64>,
) -> Element {
    let mut invalid = use_signal(|| false);
    // Bench refreshes can arrive between typing and blur.
    let mut draft = use_signal(|| None::<String>);
    let text = draft().unwrap_or_else(|| value.to_string());
    let step = if fraction { "any" } else { "1" };
    let kind = if fraction { "a value" } else { "an integer" };
    rsx! {
        label { "{label}"
            input { r#type: "number", value: "{text}", oninput: move |event| draft.set(Some(event.value())), min: "{min}", max: "{max}", step,
                aria_invalid: "{invalid}", onkeydown: move |event| commit_on_enter(&event),
                onblur: move |event| {
                    let Some(input) = input_element(&event) else { return };
                    let next = input.value_as_number();
                    draft.set(None);
                    let valid = (min..=max).contains(&next) && (fraction || next.fract() == 0.0);
                    invalid.set(!valid);
                    if !valid { input.set_value(&value.to_string()); }
                    else if next.to_bits() != value.to_bits() { oncommit.call(next); }
                }
            }
            if invalid() { small { role: "alert", "Enter {kind} from {min} to {max}." } }
        }
    }
}

#[component]
pub fn Integer(
    label: &'static str,
    value: u32,
    #[props(default)] min: u32,
    max: u32,
    oncommit: Callback<u32>,
) -> Element {
    rsx! {
        NumberField { label, value: f64::from(value), min: f64::from(min), max: f64::from(max),
            oncommit: move |number: f64| {
                // NumberField has checked both the integer and range constraints.
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                oncommit.call(number as u32);
            }
        }
    }
}

#[component]
pub fn DigitalKey(
    label: String,
    #[props(default)] disabled: bool,
    pressed: Option<bool>,
    onpress: Callback<()>,
) -> Element {
    rsx! {
        button { class: "vi-key", r#type: "button", disabled, aria_pressed: pressed.map(|v| v.to_string()),
            onclick: move |_| onpress.call(()),
            if pressed.is_some() { span { class: "vi-lamp", aria_hidden: "true" } }
            "{label}"
        }
    }
}

#[component]
pub fn LogicWord(
    label: &'static str,
    bits: String,
    length: usize,
    #[props(default)] wildcard: bool,
    #[props(default)] allow_empty: bool,
    oncommit: Callback<String>,
) -> Element {
    let mut draft = use_signal(|| None::<String>);
    let text = draft().unwrap_or(bits);
    let all_wild = wildcard && !allow_empty && !text.is_empty() && text.bytes().all(|c| c == b'-');
    let valid = !all_wild
        && text.len() == length
        && text
            .bytes()
            .all(|c| matches!(c, b'0' | b'1' | b'X' | b'Z') || wildcard && c == b'-');
    let mut commit = move || {
        if valid && let Some(value) = draft.write().take() {
            oncommit.call(value);
        }
    };
    rsx! {
        label { class: "logic-word", "{label}"
            input { value: "{text}", spellcheck: "false", aria_invalid: (!valid).to_string(),
                oninput: move |event| draft.set(Some(event.value().to_ascii_uppercase())),
                onblur: move |_| commit(),
                onkeydown: move |event| match event.key() {
                    Key::Escape => draft.set(None),
                    Key::Enter => commit(),
                    _ => {}
                }
            }
            if all_wild { span { role: "alert", "Set at least one lane to 0, 1, X or Z." } }
            else if !valid { span { role: "alert", "Enter {length} symbols from 0, 1, X, Z" if wildcard { " or -" } "." } }
        }
    }
}

#[component]
pub fn LaneSelect(
    label: &'static str,
    lane: usize,
    #[props(default)] used: Vec<usize>,
    onchoose: Callback<usize>,
) -> Element {
    rsx! {
        label { "{label}"
            select { value: "{lane}", onchange: move |event| {
                if let Ok(value) = event.value().parse() { onchoose.call(value); }
            },
                for i in 0..16 { option { value: "{i}", selected: i == lane, disabled: used.contains(&i), "D{i}" } }
            }
        }
    }
}
