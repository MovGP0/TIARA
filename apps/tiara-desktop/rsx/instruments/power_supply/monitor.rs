use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::{Deserialize, Serialize};
use wasm_bindgen::JsCast;

#[derive(Deserialize)]
struct Term {
    key: String,
    title: String,
    comparison: String,
    join: Option<String>,
    linked: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Response {
    warning: bool,
    beeper: bool,
    output_off: bool,
}

#[derive(Deserialize)]
struct Snapshot {
    channel: u8,
    enabled: bool,
    disabled: bool,
    ready: bool,
    rows: Vec<Term>,
    summary: String,
    response: Response,
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum Command {
    ToggleMonitorCommand,
    CompareCommand { index: usize, comparison: String },
    JoinCommand { index: usize, join: String },
    ResponseCommand { key: &'static str, enabled: bool },
}

crate::instrument_view!(SupplyMonitor, Snapshot, Command, render);

fn render(view: &Snapshot, send: Callback<Command>) -> Element {
    let enabled = view.enabled;
    let channel = view.channel;
    let state = if enabled { "Monitoring" } else { "Off" };
    let response = &view.response;
    let choices = [
        ("warning", "Warning", response.warning),
        ("beeper", "Beeper", response.beeper),
        ("outputOff", "Output off", response.output_off),
    ];
    rsx! {
        section { class: "supply-monitor", aria_label: "CH{channel} monitor",
            div { class: "power-keys",
                button { class:"vi-key", r#type:"button", aria_pressed: "{enabled}", disabled: view.disabled || !view.ready,
                    onclick: move |event| {
                        if !enabled && let Some(input) = event.as_web_event().target()
                            .and_then(|el|el.dyn_into::<web_sys::Element>().ok())
                            .and_then(|el|el.closest(".supply-monitor").ok().flatten())
                            .and_then(|form|form.query_selector("input[aria-invalid=true]").ok().flatten())
                            .and_then(|el|el.dyn_into::<web_sys::HtmlInputElement>().ok()) {
                                let _ = input.focus();
                                return;
                        }
                        send.call(Command::ToggleMonitorCommand);
                    },
                    span { class: "vi-lamp", aria_hidden: "true" } "Monitor on"
                }
                strong { "CH{channel} · {state}" }
                small { if enabled { "Switch off to edit" } else { "Uses measured outputs" } }
            }
            fieldset { disabled: view.disabled || enabled,
                for (index,row) in view.rows.iter().enumerate() {
                    div { class: "monitor-term",
                        label { "{row.title}"
                            select { aria_label: "{row.title} comparison", value: "{row.comparison}",
                                onchange: move |e| send.call(Command::CompareCommand { index, comparison: e.value() }),
                                option { value: "off", "Off" }
                                option { value: "above", "> Above" }
                                option { value: "below", "< Below" }
                            }
                        }
                        fieldset { disabled: row.comparison == "off", div { "data-rsx-slot": "{row.key}" } }
                        if let Some(join) = &row.join {
                            label { "Join"
                                select { disabled: !row.linked, aria_label: "After {row.key}", value: "{join}",
                                    onchange: move |e| send.call(Command::JoinCommand { index, join: e.value() }),
                                    option { value: "and", "AND" } option { value: "or", "OR" }
                                }
                            }
                        }
                    }
                }
                div { class: "monitor-rule", if view.summary.is_empty() { "Select at least one comparison." } else { "{view.summary}" } }
                div { class: "monitor-response",
                    for (key,name,checked) in choices {
                        label { input { r#type: "checkbox", checked,
                            onchange: move |e| send.call(Command::ResponseCommand { key, enabled: e.checked() })
                        } "{name}" }
                    }
                }
                if !view.summary.is_empty() && !view.ready { small { role: "alert", "Select at least one response." } }
            }
        }
    }
}

#[derive(Deserialize)]
struct Alert {
    warning: bool,
    channel: u8,
    event: String,
    values: Vec<String>,
    unavailable: bool,
}

crate::instrument_view!(SupplyAlert, Alert, (), alert);

fn alert(view: &Alert, _: Callback<()>) -> Element {
    rsx! {
        div { class: "monitor-alert", role: if view.warning {"alert"} else {"status"},
            b { "CH{view.channel} monitor · {view.event}" }
            span { {view.values.join(" · ")} }
            if view.unavailable { small { "Monitor sound unavailable" } }
        }
    }
}
