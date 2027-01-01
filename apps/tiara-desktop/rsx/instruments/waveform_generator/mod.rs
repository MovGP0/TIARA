//! Dual-channel waveform generator view. Acquisition and edit queues stay with the host.
#![allow(
    clippy::struct_excessive_bools,
    reason = "The snapshots mirror independent switches and terminal states."
)]
use super::controls::{key, slot, status};
use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::{Deserialize, Serialize};
use wasm_bindgen::JsCast;

fn choice<C: 'static>(
    label: &str,
    value: &str,
    options: &'static [(&'static str, &'static str)],
    disabled: bool,
    send: Callback<C>,
    action: fn(String) -> C,
) -> Element {
    rsx! { label { "{label}"
        select { value, disabled, onchange: move |event| send.call(action(event.value())),
            for &(id, title) in options {
                option { value: id, selected: value == id, "{title}" }
            }
        }
    } }
}

#[derive(Deserialize)]
struct Snapshot {
    tracking: bool,
    inverted: bool,
    selected: usize,
    shapes: [String; 2],
    enabled: [bool; 2],
    wired: [bool; 2],
    connected: bool,
    failed: bool,
    error: String,
    preview: Option<preview::Trace>,
    tracked: Option<preview::Trace>,
}

mod preview;
#[derive(Serialize, Deserialize, Clone, Copy)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
enum Command {
    Select(usize),
    Retry,
    Output(usize),
    Sync,
    Reset,
}

crate::instrument_view!(WaveformGenerator, Snapshot, Command, render);

fn tab(v: &Snapshot, send: Callback<Command>, i: usize) -> Element {
    let tracking = v.tracking;
    let selected = v.selected == i;
    let state = if v.enabled[i] { "On" } else { "Off" };
    let shape = &v.shapes[i];
    rsx! {
        button { class:"vi-key", r#type:"button", role:"tab", "data-channel": "ch{i+1}",
            aria_selected:selected.to_string(), aria_label:"CH{i+1}", tabindex:if selected { "0" } else { "-1" },
            onclick:move |_| send.call(Command::Select(i)),
            onkeydown:move |event| {
                let next = match event.key() {
                    Key::Home => 0,
                    Key::End => usize::from(!tracking),
                    Key::ArrowLeft | Key::ArrowRight => if tracking { 0 } else { 1-i },
                    _ => return,
                };
                event.prevent_default();
                send.call(Command::Select(next));
                if next != i && let Some(target) = event.as_web_event().target().and_then(|el| el.dyn_into::<web_sys::Element>().ok())
                    && let Some(parent) = target.parent_element()
                    && let Ok(Some(el)) = parent.query_selector(&format!("[role=tab][data-channel=ch{}]",next+1))
                    && let Ok(button) = el.dyn_into::<web_sys::HtmlElement>() {
                    let _ = button.focus();
                }
            },
            "CH{i+1} · {shape}" small { "{state}" }
        }
    }
}

fn display(trace: &preview::Trace, tracked: Option<&preview::Trace>, selected: usize) -> Element {
    let view = trace.plot(tracked);
    rsx! {
        div { class:"gen-preview",
            div {
                small { "Preview · {view.time}" }
                if view.clipped { strong { role:"status", "Clipped" } }
                span { "{view.range}" }
            }
            svg { view_box:"0 0 400 112", preserve_aspect_ratio:"none", role:"img", "aria-label":"CH{selected+1} waveform preview",
                path { d:"M0 56h400M200 0v112", stroke:"#718491" }
                polyline { class:"vi-trace", "data-channel":"ch{selected+1}", fill:"none", points:"{view.points}" }
                if let Some(tracked) = &view.tracked {
                    polyline { class:"vi-trace", "data-channel":"ch2", fill:"none", stroke_dasharray:"5 5", points:"{tracked}" }
                }
            }
        }
    }
}

fn render(v: &Snapshot, send: Callback<Command>) -> Element {
    let follower = if v.inverted { "Inverted" } else { "Tracking" };
    let second = if v.enabled[1] { "On" } else { "Off" };
    rsx! {
        div { class:"gen-tabs vi-summary", role:"tablist", aria_label:"Generator channels",
            {tab(v,send,0)}
            if v.tracking {
                span { class:"gen-follower", role:"presentation", "CH2 · {follower}" small { "{second}" } }
            } else { {tab(v,send,1)} }
        }
        {slot("links")} {slot("counter")} {slot("sync")}
        if v.failed { {key("Retry",None,false,send,Command::Retry)} }
        else if !v.connected { {status("connecting")} }
        else if let Some(preview) = &v.preview { {display(preview,v.tracked.as_ref(),v.selected)} }
        if !v.error.is_empty() { span { role:"alert", "{v.error}" } }
        {slot("controls")}
        for i in [0,1] {
            if v.tracking || v.selected == i {
                div { class:"gen-leads", "data-tracked":v.tracking.to_string(),
                    if v.tracking { strong { "CH{i+1}" } }
                    {slot(if i == 0 { "first" } else { "second" })}
                }
            }
        }
        div { class:"gen-row",
            for i in [0,1] {
                button { class:"vi-key", r#type:"button", disabled:!v.connected || !v.wired[i],
                    aria_pressed:v.enabled[i].to_string(), "data-channel":"ch{i+1}",
                    onclick: move |_| send.call(Command::Output(i)),
                    span { class:"vi-lamp", aria_hidden:"true" } "Output {i+1}"
                }
            }
            {key("Sync phase",None,!v.connected,send,Command::Sync)}
            {key("Reset",None,!v.connected,send,Command::Reset)}
        }
    }
}
mod controls;
mod counter;
mod entry;
mod links;
mod modulation;
mod orders;
mod relations;
mod sync;
mod timing;

#[cfg(target_arch = "wasm32")]
#[path = "../generator_math/mod.rs"]
mod generator_math;
