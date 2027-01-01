use super::controls::{key, slot, status};
use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::{Deserialize, Serialize};
use wasm_bindgen::JsCast;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "The snapshot reports independent instrument controls"
)]
struct Settings {
    frequency: Option<String>,
    invalid: bool,
    supports_dc: bool,
    dc: bool,
    held: bool,
    stopped: bool,
    original: String,
    unchanged: bool,
    saving: bool,
}

#[derive(Clone, Serialize)]
enum SettingsCommand {
    Dc,
    Toggle,
    Reset,
    Restore,
    Frequency,
    Draft(String),
    Commit,
    Revert,
}

crate::instrument_view!(ImpedanceMeter, Settings, SettingsCommand, controls);

fn controls(view: &Settings, send: Callback<SettingsCommand>) -> Element {
    use SettingsCommand::{Commit, Dc, Draft, Frequency, Reset, Restore, Revert, Toggle};
    let held = view.held;
    rsx! {
        {slot("reading")}
        if let Some(value) = &view.frequency {
            div { class: "quick-frequency",
                label { "Test frequency"
                    input { value: "{value}", aria_invalid: view.invalid.to_string(), disabled: held,
                        oninput: move |event| send.call(Draft(event.value())),
                        onblur: move |_| send.call(Commit),
                        onfocus: move |event| {
                            if let Some(field) = event.as_web_event().target().and_then(|v| v.dyn_into::<web_sys::HtmlInputElement>().ok()) {
                                field.select();
                            }
                        },
                        onkeydown: move |event| {
                            let action = match event.key() {
                                Key::Enter => Commit,
                                Key::Escape => Revert,
                                _ => return,
                            };
                            event.prevent_default();
                            event.stop_propagation();
                            send.call(action);
                        }
                    }
                }
                {key("Freq", None, held, send, Frequency)}
            }
            if view.invalid { small { role: "alert", "Enter a positive frequency, such as 120 Hz or 1 kHz." } }
        }
        div { class: "quick-keys",
            if view.supports_dc { {key("DC Ω", Some(view.dc), held, send, Dc)} }
            {key(if view.stopped { "Run" } else { "Stop" }, None, false, send, Toggle)}
            {key("Reset", None, held, send, Reset)}
        }
        button { class: "quick-origin", disabled: held || view.unchanged,
            onclick: move |_| send.call(Restore), "Use schematic ({view.original})" }
        if view.saving { small { "Saving settings…" } }
    }
}

#[derive(Deserialize)]
struct Reading {
    state: String,
    primary: String,
    phase: Option<String>,
    dc: bool,
    waiting: bool,
    error: Option<String>,
}

#[derive(Clone, Serialize)]
enum ReadingCommand {
    Hold,
    Next,
}

crate::instrument_view!(ImpedanceReading, Reading, ReadingCommand, screen);

fn screen(view: &Reading, send: Callback<ReadingCommand>) -> Element {
    let held = view.state == "held";
    let phase = view.phase.as_deref().unwrap_or("—");
    rsx! {
        div { class: "vi-screen",
            {status(&view.state)}
            if held || view.state == "live" {
                div { class: "quick-keys",
                    if held { {key("Next", None, view.waiting, send, ReadingCommand::Next)} }
                    {key(if held { "Release" } else { "Hold" }, None, false, send, ReadingCommand::Hold)}
                }
            }
            output { "{view.primary}" }
            span { if view.dc { "DC resistance" } else { "Phase {phase}" } }
            if view.waiting { small { role: "status", class: "quick-pending", "Waiting for a stable reading…" } }
            if let Some(error) = &view.error {
                if !error.is_empty() { small { role: "alert", class: "quick-pending", "{error}" } }
            }
        }
    }
}
