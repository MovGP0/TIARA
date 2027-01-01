//! Three-output supply. Acquisition and preference writes stay in the shared DC bench.
#![allow(
    clippy::enum_variant_names,
    reason = "The serialized bridge variants use explicit Command suffixes"
)]
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

use super::units::reading;

#[derive(Deserialize)]
struct Reading {
    state: String,
    trip: Option<String>,
    volts: f64,
    amperes: f64,
    watts: f64,
}

impl Reading {
    fn values(&self) -> [String; 3] {
        [
            reading(self.volts, "V"),
            reading(self.amperes, "A"),
            reading(self.watts, "W"),
        ]
    }
}

struct Output {
    state: String,
    trip: bool,
    readings: Vec<String>,
    enabled: bool,
    disabled: bool,
}

#[derive(Deserialize)]
struct Snapshot {
    selected: usize,
    enabled: Option<Vec<bool>>,
    readings: Option<Vec<Reading>>,
    connected: Vec<bool>,
    tracking: Option<setup::Tracking>,
}

#[derive(Serialize, Clone, Copy)]
#[serde(tag = "type")]
enum Command {
    SelectChannelCommand { index: usize },
    SwitchOutputCommand { channel: usize, enabled: bool },
    SwitchAllCommand { enabled: bool },
    ResetTripsCommand,
}

crate::instrument_view!(PowerSupply, Snapshot, Command, render);

fn render(view: &Snapshot, send: Callback<Command>) -> Element {
    let selected = view.selected;
    let ready = view.enabled.is_some();
    let connected = view.connected.contains(&true);
    let outputs = view
        .connected
        .iter()
        .enumerate()
        .map(|(index, wired)| {
            let enabled = view.enabled.as_ref().is_some_and(|v| v[index]);
            let linked = view.tracking.is_some_and(|t| t.output && t.follows(index));
            let sample = view.readings.as_ref().and_then(|v| v.get(index));
            let trip = sample.and_then(|r| r.trip.as_deref());
            Output {
                enabled,
                disabled: !ready || linked || (!enabled && !wired),
                state: trip.map_or_else(
                    || sample.map_or_else(String::new, |r| r.state.to_uppercase()),
                    |name| format!("{} trip", name.to_uppercase()),
                ),
                trip: trip.is_some(),
                readings: sample.map_or_else(Vec::new, |r| {
                    if matches!(r.state.as_str(), "off" | "waiting" | "open") {
                        vec!["— V".into(), "— A".into(), "— W".into()]
                    } else {
                        r.values().into()
                    }
                }),
            }
        })
        .collect::<Vec<_>>();
    rsx! {
        div { class: "power-monitor vi-summary",
            for (index, output) in outputs.iter().enumerate() {
                button {
                    class: "vi-key", r#type: "button", "data-channel": "ch{index+1}",
                    aria_pressed: "{selected == index}",
                    onclick: move |_| send.call(Command::SelectChannelCommand { index }),
                    span { class: "vi-lamp", aria_hidden: "true" }
                    "CH{index+1} "
                    if output.readings.is_empty() { small { "—" } } else {
                        b { "data-trip": "{output.trip}", "{output.state}" }
                        for value in &output.readings { strong { "{value}" } }
                    }
                }
            }
        }
        div { "data-rsx-slot": "alerts" }
        div { "data-rsx-slot": "clock" }
        div { "data-rsx-slot": "error" }
        div { "data-rsx-slot": "setup" }
        div { class: "power-leads", div { "data-rsx-slot": "leads" } }
        div { class: "power-keys",
            for (index, output) in outputs.iter().enumerate() {
                {
                    let channel = index + 1;
                    let enabled = output.enabled;
                    rsx! {
                        button { class: "vi-key", r#type: "button", "data-channel": "ch{channel}",
                            aria_pressed: "{enabled}", disabled: output.disabled,
                            onclick: move |_| send.call(Command::SwitchOutputCommand { channel, enabled: !enabled }),
                            span { class: "vi-lamp", aria_hidden: "true" }
                            "Out {channel}"
                        }
                    }
                }
            }
            button { class: "vi-key", r#type: "button", disabled: !ready || !connected,
                onclick: move |_| send.call(Command::SwitchAllCommand { enabled: true }), "All on" }
            button { class: "vi-key", r#type: "button", disabled: !ready,
                onclick: move |_| send.call(Command::SwitchAllCommand { enabled: false }), "All off" }
            button { class: "vi-key", r#type: "button", disabled: !ready,
                onclick: move |_| send.call(Command::ResetTripsCommand), "Reset trips" }
        }
    }
}
mod monitor;
mod recorder;
mod schedule;
mod setup;
mod trigger;
