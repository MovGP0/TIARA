//! Oscilloscope front panel. Captures and instrument sessions stay in the bench.
use crate::instruments::controls::{key, slot};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(Oscilloscope, Panel, Action, render);
crate::instrument_view!(ScopeChannels, Channels, Action, channels);

#[derive(Deserialize)]
struct Channel {
    label: Option<String>,
    #[serde(rename = "voltsPerDiv")]
    scale: f64,
    unit: Option<String>,
    enabled: bool,
    probe: Option<String>,
}
#[derive(Deserialize)]
struct Channels {
    selected: usize,
    channels: Vec<Channel>,
}

#[allow(
    clippy::struct_excessive_bools,
    reason = "Independent acquisition flags"
)]
#[derive(Deserialize)]
struct Panel {
    left: bool,
    error: String,
    retry: bool,
    mode: Option<Mode>,
    connected: bool,
    triggered: bool,
    auto: bool,
    roll: bool,
    segments: bool,
    replay: bool,
    capture: Option<Capture>,
    stored: bool,
}

#[derive(Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
enum Mode {
    Stop,
    Run,
    Single,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Capture {
    #[serde(default)]
    forced: bool,
    trigger_seconds: Option<f64>,
}

#[derive(Clone, Copy, PartialEq, Deserialize, Serialize, Debug)]
enum Tool {
    Channels,
    Acquire,
    Trigger,
    Math,
    Analyze,
    Display,
    Files,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
enum Operation {
    Run,
    Stop,
    Single,
    AutoSetup,
    Store,
    ClearStorage,
    Reset,
}

#[allow(
    clippy::enum_variant_names,
    reason = "Explicit message suffixes across the bridge"
)]
#[derive(Clone, Serialize)]
#[serde(tag = "type")]
enum Action {
    RetryCommand,
    MoveCommand,
    ScopeCommand { operation: Operation },
    SelectChannelCommand { index: usize },
    ScrollCommand,
}

fn channels(view: &Channels, send: Callback<Action>) -> Element {
    rsx! {
        div { class:"scope-channels",
            for (index, channel) in view.channels.iter().enumerate() {
                button { r#type:"button", class:"vi-key", "data-channel":"ch{index+1}",
                    aria_pressed:"{index == view.selected}",
                    onclick: move |_| send.call(Action::SelectChannelCommand { index }),
                    span { class:"vi-lamp", aria_hidden:"true" }
                    if let Some(label) = channel.label.as_deref().filter(|label| !label.is_empty()) {
                        "{label}"
                    } else {
                        "CH{index+1}"
                    }
                    strong {
                        {crate::instruments::units::reading(channel.scale, channel.unit.as_deref().unwrap_or("V"))}
                        "/div"
                    }
                    small {
                        if channel.enabled {
                            {channel.probe.as_deref().filter(|label| !label.is_empty()).unwrap_or("Disconnected")}
                        } else {
                            "Off"
                        }
                    }
                }
            }
        }
    }
}

fn render(p: &Panel, send: Callback<Action>) -> Element {
    use self::Action::{MoveCommand, RetryCommand, ScopeCommand};
    use Tool::{Acquire, Analyze, Channels, Display, Files, Math, Trigger};
    let mut selected = use_signal(|| Tool::Channels);
    let active = selected();
    let missing = p.mode.is_none();
    let running = !missing && p.mode != Some(Mode::Stop);
    let single = p.mode == Some(Mode::Single);
    let no_trigger = !p.roll && !p.triggered;
    let (state, detail) = if missing {
        ("connecting", "")
    } else if !p.connected {
        ("disconnected", "Choose a probe and enable its channel.")
    } else if no_trigger && (!p.auto || single) {
        ("disconnected", "Trigger source")
    } else {
        let detail = match &p.capture {
            _ if p.replay => "Replay",
            _ if single => "Armed",
            Some(c) if c.forced => "Forced",
            Some(c) if c.trigger_seconds.is_none() => "Free run",
            Some(_) => "Triggered",
            None if running => "Waiting for trigger",
            None => "",
        };
        (if running { "live" } else { "stopped" }, detail)
    };
    let run_disabled =
        missing || p.replay || (!running && (!p.connected || (no_trigger && !p.auto)));
    let (label, operation) = if running {
        ("Stop", Operation::Stop)
    } else {
        ("Run", Operation::Run)
    };
    let captured = |label, operation| {
        key(
            label,
            None,
            p.capture.is_none(),
            send,
            ScopeCommand { operation },
        )
    };
    rsx! {
        div { class:"scope-actions vi-summary",
            if p.retry { {key("Retry",None,false,send,RetryCommand)} }
            else {
                div { role:"status", class:"vi-status", "data-state":state,
                    strong { "{state}" }
                    if !detail.is_empty() { span { "{detail}" } }
                }
            }
            {key(label,Some(running),run_disabled,send,ScopeCommand{operation})}
            {key("Single",Some(single),missing || p.replay || p.roll || p.segments || !p.triggered,send,ScopeCommand{operation:Operation::Single})}
            {captured("Auto setup",Operation::AutoSetup)}
            {captured("Store",Operation::Store)}
            if p.stored { {key("Clear stored",None,false,send,ScopeCommand{operation:Operation::ClearStorage})} }
            {captured("Clear",Operation::Reset)}
            {key(if p.left {"Move right"} else {"Move left"},None,false,send,MoveCommand)}
        }
        if !p.error.is_empty() { span { role:"alert", "{p.error}" } }
        if !missing && p.connected && no_trigger { small { "Connect the trigger source for Single and Normal." } }
        div { class:"scope-body",
            {slot("monitor")}
            div { class:"scope-controls",
                nav { class:"scope-tabs", aria_label:"Scope tools",
                    for tool in [Channels,Acquire,Trigger,Math,Analyze,Display,Files] {
                        button { r#type:"button", disabled:tool == Trigger && p.roll, aria_pressed:"{tool == active}",
                            onclick:move |_| {send.call(Action::ScrollCommand); selected.set(tool);}, "{tool:?}"
                        }
                    }
                }
                if active == Trigger && !p.roll { div { class:"scope-tool", {slot("trigger")} } }
                div { class:"scope-tool", hidden:active != Analyze, {slot("analysis")} }
                div { class:"scope-tool", hidden:active != Acquire, {slot("acquire")} }
                if active == Channels {
                    div { class:"scope-pair", {slot("leads")} }
                    {slot("controls")}
                }
                div { class:"scope-tool", hidden:active != Math, {slot("math")} }
                div { class:"scope-tool", hidden:active != Files, {slot("files")} }
                if active == Display { div { class:"scope-tool", {slot("display")} } }
            }
        }
    }
}
mod acquisition;
mod analysis;
mod bus;
mod channels;
mod controller;
mod display;
mod fields;
mod files;
mod math;
mod projection;
mod screen;
mod spectrum;
mod trigger;

fn merge_patch(value: &mut serde_json::Value, patch: impl Serialize) {
    if let (Some(target), Ok(serde_json::Value::Object(fields))) =
        (value.as_object_mut(), serde_json::to_value(patch))
    {
        target.extend(fields);
    }
}
