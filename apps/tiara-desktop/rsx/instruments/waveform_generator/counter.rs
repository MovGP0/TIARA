use super::{choice, key, slot};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    region: String,
    open: bool,
    active: bool,
    connected: bool,
    legacy: bool,
    disabled: bool,
    state: String,
    reading: Option<String>,
    title: String,
    gate: String,
    preset: String,
    presets: Vec<(String, String)>,
    measure: String,
    coupling: String,
    hf_suppression: bool,
    statistics: bool,
    display: String,
    stats: Option<Vec<(String, String)>>,
    curve: bool,
    trend: Option<Trend>,
}

#[derive(Deserialize)]
struct Trend {
    label: String,
    points: String,
    single: bool,
}

#[derive(Clone, Serialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
enum Command {
    Toggle,
    Counter(&'static str),
    Measure(String),
    Gate(String),
    Coupling(String),
    Suppress(bool),
    Statistics(bool),
    Display(String),
}

crate::instrument_view!(WaveformCounter, Snapshot, Command, render);

fn stats(v: &Snapshot, rows: &[(String, String)]) -> Element {
    rsx! {
        div { class:"gen-counter-stats",
            for (name,value) in rows {
                div { small { "{name}" } output { aria_live:"off", aria_label:"{name}", "{value}" } }
            }
            if v.curve {
                if let Some(trend) = &v.trend {
                    div { class:"gen-counter-curve",
                        small { "{trend.label}" }
                        svg { role:"img", "aria-label":"Counter trend", view_box:"0 0 360 72", preserve_aspect_ratio:"none",
                            title { "{v.title} · oldest to newest" }
                            if trend.single { circle { cx:"180",cy:"36",r:"3" } } else { polyline { points:"{trend.points}" } }
                        }
                    }
                } else { small { "Waiting for a reading to plot." } }
            }
        }
    }
}

fn settings(v: &Snapshot, send: Callback<Command>) -> Element {
    let measures = &[
        ("frequency", "Frequency"),
        ("period", "Period"),
        ("duty", "Duty cycle"),
        ("positiveWidth", "Positive width"),
        ("negativeWidth", "Negative width"),
    ];
    rsx! {
        fieldset { class:"gen-two gen-compact", disabled:v.disabled,
            {choice("Counter measure",&v.measure,measures,false,send,Command::Measure)}
            label { "Gate time"
                select { value:"{v.preset}", onchange:move |event| send.call(Command::Gate(event.value())),
                    for (id,label) in &v.presets {
                        option { value:"{id}", selected:*id==v.preset, "{label}" }
                    }
                }
            }
            if v.preset=="custom" { {slot("custom")} small { class:"gen-note", "Enter 1 ms to 100 s." } }
            {choice("Counter coupling",&v.coupling,&[("ac","AC"),("dc","DC")],false,send,Command::Coupling)}
            label { class:"gen-suppress", title:"Filter high-frequency interference on signals below 250 kHz",
                input { r#type:"checkbox", checked:v.hf_suppression, onchange:move |event| send.call(Command::Suppress(event.checked())) }
                "HF suppression"
            }
            {slot("level")} {slot("sensitivity")}
            label { class:"gen-suppress",
                input { r#type:"checkbox", checked:v.statistics, onchange:move |event| send.call(Command::Statistics(event.checked())) }
                "Statistics"
            }
            {choice("Statistics display",&v.display,&[("digital","Digital"),("curve","Curve")],!v.statistics,send,Command::Display)}
        }
    }
}

fn render(v: &Snapshot, send: Callback<Command>) -> Element {
    let reading = v.reading.as_deref().unwrap_or("—");
    rsx! {
        section { class:"gen-counter", aria_label:"Input counter",
            div { class:"gen-counter-head",
                button { r#type:"button",class:"vi-key",aria_pressed:v.active.to_string(),aria_expanded:v.open.to_string(),
                    aria_controls:"{v.region}",onclick:move |_| send.call(Command::Toggle),
                    span { class:"vi-lamp",aria_hidden:"true" } "Counter"
                }
                output { aria_label:"Counter state", "data-active":v.active.to_string(), "{v.state}" }
                output { aria_label:"Counter input", if v.connected { "Connected" } else { "Disconnected" } }
            }
            if v.open {
                div { id:"{v.region}",class:"gen-counter-body",
                    if v.legacy { small { "This generator has no counter terminals. Place a new generator for CNT+ and CNT−." } }
                    else { div { class:"gen-two", {slot("leads")} } }
                    if !v.connected && !v.legacy { small { "Connect both counter leads to distinct nodes, then select Run or Single." } }
                    div { class:"gen-counter-screen",
                        div { small { "{v.title}" } output { aria_live:"off",aria_label:"Counter reading", "{reading}" } }
                        div { small { "Gate" } output { aria_live:"off",aria_label:"Counter gate", "{v.gate}" } }
                        if v.connected && v.active && v.reading.is_none() {
                            small { if v.state=="Stop" { "No complete measurement" } else { "Waiting for a complete cycle" } }
                        }
                        if let Some(rows)=&v.stats { {stats(v,rows)} }
                    }
                    div { class:"gen-row",
                        for (action, label) in [("run","Run"),("single","Single"),("stop","Stop")] {
                            {key(label,Some(v.state==label),!v.connected || v.state==label || (action=="stop" && !v.active),send,Command::Counter(action))}
                        }
                        {key("Clear",None,!v.connected || !v.statistics,send,Command::Counter("clear"))}
                    }
                    {settings(v,send)}
                }
            }
        }
    }
}
