use super::{choice, key, slot};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    state: String,
    label: String,
    frequency: Option<String>,
    high: bool,
    blocked: bool,
    trigger: String,
    internal: bool,
    falling: bool,
    sweep: Option<Sweep>,
    burst: Option<Burst>,
}
#[derive(Deserialize)]
struct Sweep {
    kind: String,
    marked: bool,
    start: String,
    stop: String,
    hint: String,
    times: Vec<(String, String)>,
}
#[derive(Deserialize)]
struct Burst {
    kind: String,
    noise: bool,
    idle: String,
    available: bool,
}

#[derive(Clone, Serialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
enum Command {
    Fire,
    Trigger(String),
    Edge(String),
    Gate(String),
    Sweep(String),
    Mark(bool),
    Burst(String),
    Idle(String),
}

crate::instrument_view!(WaveformTiming, Snapshot, Command, render);

fn trigger(v: &Snapshot, send: Callback<Command>, gated: bool) -> Element {
    rsx! {
        label { "Trigger source"
            select { value:"{v.trigger}",disabled:gated,onchange:move |event| send.call(Command::Trigger(event.value())),
                option { value:"internal", disabled:!v.internal, selected:v.trigger=="internal", "Internal" }
                option { value:"manual", disabled:gated, selected:v.trigger=="manual", "Manual" }
                option { value:"external", selected:v.trigger=="external", "External" }
            }
        }
        if v.trigger=="external" {
            if gated {
                {choice("Gate polarity",if v.falling {"low"} else {"high"},&[("high","Active high"),("low","Active low")],false,send,Command::Gate)}
            } else {
                {choice("Trigger edge",if v.falling {"falling"} else {"rising"},&[("rising","Rising"),("falling","Falling")],false,send,Command::Edge)}
            }
        }
    }
}

fn sweep_fields(v: &Snapshot, s: &Sweep, send: Callback<Command>) -> Element {
    rsx! {
        div { class:"gen-compact gen-three",
            {choice("Sweep type",&s.kind,&[("linear","Linear"),("log","Log"),("step","Step")],false,send,Command::Sweep)}
            {trigger(v,send,false)}
            if v.trigger!="external" { {slot("points")} }
            {slot("start")} {slot("stop")} {slot("return")}
            if v.trigger=="external" { {slot("points")} }
            {slot("marker")}
            label { class:"gen-suppress",
                input { r#type:"checkbox", checked:s.marked, onchange:move |event| send.call(Command::Mark(event.checked())) }
                "Marker"
            }
        }
        small { "Sweep from {s.start} to {s.stop}. {s.hint}" }
        div { class:"gen-times",
            for (name,value) in &s.times {
                div { small { "{name}" } output { aria_label:"{name}",aria_live:"off", "{value}" } }
            }
        }
    }
}

fn burst_fields(v: &Snapshot, b: &Burst, send: Callback<Command>) -> Element {
    let gated = b.kind == "gated";
    rsx! {
        div { class:"gen-compact gen-three",
            label { "Burst type"
                select { value:"{b.kind}",disabled:b.noise,onchange:move |event| send.call(Command::Burst(event.value())),
                    option { value:"finite", disabled:b.noise, selected:b.kind=="finite", "N cycles" }
                    option { value:"infinite", disabled:b.noise, selected:b.kind=="infinite", "Infinite" }
                    option { value:"gated", selected:gated, "Gated" }
                }
            }
            {trigger(v,send,gated)}
            if b.kind=="finite" {
                {slot("cycles")}
                if v.trigger=="internal" { {slot("period")} }
            }
            if !gated { {slot("delay")} }
            {choice("Idle level",&b.idle,&[("center","Center"),("first","First point"),("top","Top"),("bottom","Bottom"),("point","Point")],false,send,Command::Idle)}
            if b.idle=="point" { {slot("idle")} }
        }
        if gated {
            small { if b.noise { "Noise stops as soon as the gate closes." } else { "When the gate closes, the current cycle finishes before idle." } }
        } else if b.kind=="finite" && !b.available {
            small { "Internal triggering needs at most 500,000 cycles within 500 s." }
        }
    }
}

fn render(v: &Snapshot, send: Callback<Command>) -> Element {
    rsx! {
        section { class:"gen-section gen-source gen-timing",aria_label:"Generator timing",
            div { class:"gen-clock",
                strong { "data-state":"{v.state}", "{v.label}" }
                if let Some(value) = &v.frequency {
                    div { small { "Frequency now" } output { aria_label:"Frequency now",aria_live:"off", "{value}" } }
                }
                if v.trigger=="external" {
                    button { class:"vi-key",r#type:"button",aria_pressed:v.high.to_string(),disabled:v.blocked,onclick:move |_| send.call(Command::Fire),
                        span { class:"vi-lamp",aria_hidden:"true" } "External TTL"
                        span { aria_hidden:"true", if v.high { " · High" } else { " · Low" } }
                    }
                } else if v.trigger=="manual" {
                    {key("Trigger",None,v.blocked || v.state!="waiting",send,Command::Fire)}
                }
            }
            if let Some(s)=&v.sweep { {sweep_fields(v,s,send)} }
            if let Some(b)=&v.burst { {burst_fields(v,b,send)} }
        }
    }
}
