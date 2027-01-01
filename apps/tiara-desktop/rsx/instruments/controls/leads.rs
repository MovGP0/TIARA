use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct Fixed {
    connected: bool,
    positive: String,
    common: String,
    branch: Option<String>,
}
crate::instrument_view!(FixedLeads, Fixed, (), fixed);
fn fixed(s: &Fixed, _send: Callback<()>) -> Element {
    rsx! {
        if let Some(branch) = s.branch.as_ref().filter(|v| !v.is_empty()) {
            small { class: "quick-branch", "Branch {branch} · A → COM" }
        }
        div { class: "vi-leads", aria_label: "Schematic terminals",
            span { "data-channel": "positive", "data-connected": "{s.connected}", "{s.positive}" }
            span { "data-channel": "common", "data-connected": "{s.connected}", "{s.common}" }
        }
    }
}

#[derive(Deserialize)]
struct Model {
    ideal: bool,
    megohms: f64,
    disabled: bool,
}
#[derive(Serialize)]
enum InputCommand {
    Ideal(bool),
}
crate::instrument_view!(VoltageInput, Model, InputCommand, model);
fn model(s: &Model, send: Callback<InputCommand>) -> Element {
    rsx! {
        label {
            "Input model"
            select {
                disabled: s.disabled,
                onchange: move |e| send.call(InputCommand::Ideal(e.value() == "ideal")),
                option { value: "realistic", selected: !s.ideal, "Realistic · {s.megohms} MΩ" }
                option { value: "ideal", selected: s.ideal, "Ideal · ∞ Ω" }
            }
        }
    }
}

#[derive(Deserialize, Serialize, Clone)]
struct Probe {
    positive: String,
    reference: String,
}
#[derive(Deserialize)]
struct Leads {
    nodes: Vec<(String, String)>,
    probes: Vec<Probe>,
    selected: usize,
    label: String,
    reference: String,
    numbered: bool,
    pins: Option<Vec<String>>,
    pair: bool,
}
#[derive(Serialize)]
enum LeadsCommand {
    Connect(Vec<Probe>),
}
crate::instrument_view!(InstrumentLeads, Leads, LeadsCommand, leads);
fn leads(s: &Leads, send: Callback<LeadsCommand>) -> Element {
    let Some(probe) = s.probes.get(s.selected) else {
        return rsx! {};
    };
    let lead = |positive: bool| {
        let index = s.selected;
        let (caption, id) = if positive {
            (&s.label, &probe.positive)
        } else {
            (&s.reference, &probe.reference)
        };
        if let Some(pins) = &s.pins {
            let pin = pins
                .get(2 * index + usize::from(!positive))
                .map_or("", String::as_str);
            return port(&format!("{caption} · {pin}"), !id.is_empty());
        }
        let name = if s.numbered {
            format!("CH{} {}", index + 1, caption.to_lowercase())
        } else {
            caption.clone()
        };
        let probes = s.probes.clone();
        terminal(
            caption,
            &name,
            id,
            &s.nodes,
            "Missing terminal",
            move |value| {
                let mut next = probes.clone();
                if positive {
                    next[index].positive = value;
                } else {
                    next[index].reference = value;
                }
                send.call(LeadsCommand::Connect(next));
            },
        )
    };
    if s.pair {
        rsx! {
            div { class: "bench-pair",
                {lead(true)}
                {lead(false)}
            }
        }
    } else {
        rsx! {
            {lead(true)}
            {lead(false)}
        }
    }
}

fn port(caption: &str, connected: bool) -> Element {
    let state = if connected { "Connected" } else { "Open" };
    rsx! {
        span { class: "vi-port", "{caption} · {state}" }
    }
}
fn terminal(
    caption: &str,
    name: &str,
    current: &str,
    choices: &[(String, String)],
    missing: &str,
    edit: impl Fn(String) + 'static,
) -> Element {
    rsx! {
        label {
            "{caption}"
            select {
                aria_label: name,
                value: current,
                onchange: move |event| edit(event.value()),
                option { value: "", selected: current.is_empty(), "Disconnected" }
                if !current.is_empty() && !choices.iter().any(|(id, _)| id == current) {
                    option { value: current, disabled: true, selected: true, "{missing}" }
                }
                for (id, text) in choices {
                    option {
                        key: "{id}",
                        value: id.as_str(),
                        selected: id == current,
                        "{text}"
                    }
                }
            }
        }
    }
}

#[derive(Deserialize)]
struct Logic {
    index: usize,
    fixed: bool,
    output: bool,
    current: String,
    choices: Vec<(String, String)>,
}
#[derive(Serialize)]
enum LogicCommand {
    Connect(String),
}
crate::instrument_view!(LogicLead, Logic, LogicCommand, logic);
fn logic(s: &Logic, send: Callback<LogicCommand>) -> Element {
    let index = s.index;
    let label = if index < 16 {
        format!("D{index}")
    } else {
        format!("C{}", index - 16)
    };
    if s.fixed {
        return port(&label, !s.current.is_empty());
    }
    let caption = format!("{label} {}", if s.output { "output" } else { "probe" });
    terminal(
        &caption,
        &caption,
        &s.current,
        &s.choices,
        "Unavailable",
        move |id| send.call(LogicCommand::Connect(id)),
    )
}
