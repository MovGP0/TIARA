//! DSG815 controls. The session owns acquisition, file imports and dial edits.
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

use super::controls::slot;

fn key<C: Clone + 'static>(
    label: &'static str,
    disabled: bool,
    pressed: Option<bool>,
    send: Callback<C>,
    action: C,
) -> Element {
    super::controls::key(label, pressed, disabled, send, action)
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Modulation {
    Am,
    Fm,
    Pm,
    Pulse,
}

impl Modulation {
    const fn label(self) -> &'static str {
        match self {
            Self::Am => "AM",
            Self::Fm => "FM",
            Self::Pm => "PM",
            Self::Pulse => "PULSE",
        }
    }
}

mod controller;
use controller::{Channel, LowFrequency, Panel, Settings, Wave, logarithmic};
use serde_json::{Value, json};

#[derive(Deserialize)]
struct Snapshot {
    id: String,
    settings: Settings,
    panel: Option<Panel>,
    channels: Vec<Channel>,
    legacy: bool,
    error: String,
    retry: bool,
}

#[derive(Clone, Serialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
enum Command {
    Change(Value),
    Send(Value),
    Retry,
}

crate::instrument_view!(RfGenerator, Snapshot, Command, render);

fn render(view: &Snapshot, send: Callback<Command>) -> Element {
    let v = &view.settings;
    let fallback = Panel::default();
    let panel = view.panel.as_ref().unwrap_or(&fallback);
    let disabled = view.panel.is_none();
    let rf_wired = view.channels.iter().any(|c| c.number == 1);
    let lf_wired = view.channels.iter().any(|c| c.number == 2);
    let lf = v.lf.unwrap_or_default();
    let square = lf.waveform == Wave::Square;
    let waveform = |waveform| Command::Change(json!({"lf":LowFrequency{waveform,..lf}}));
    let (carrier, nominal, rms) = v.display(panel);
    let corrected = v.level.as_ref().is_some_and(|level| level.enabled);
    let modulation_panel = modulation::render(view, send);
    let status = if !rf_wired && !lf_wired {
        "disconnected"
    } else if panel.enabled || panel.lf_enabled {
        "live"
    } else {
        "stopped"
    };
    let rf = if panel.enabled { "RF on" } else { "RF off" };
    let modulation = if v.modulation_enabled {
        v.modulation.label()
    } else {
        "Unmodulated"
    };
    rsx! {
        div { class: "bench-keys vi-summary",
            div { class: "vi-status", role: "status", "data-state": status, strong { "{status}" } span { "50 Ω" } }
            {key("RF output", disabled || !rf_wired && !panel.enabled, Some(panel.enabled), send, Command::Send(json!({"output":!panel.enabled})))}
            {key("Restart", disabled, None, send, Command::Send(json!("sync")))}
            {key("Reset", disabled, None, send, Command::Send(json!("reset")))}
        }
        div { class: "vi-screen",
            output { "{carrier}" }
            b { "{nominal} · {rms} RMS" }
            span {
                "{rf} · {modulation}"
                if corrected { " · UF" }
                if v.sweep {
                    " · Sweep"
                    if let Some(point) = panel.point.filter(|_| panel.enabled) { " · Point {point}" }
                }
            }
            small { "Carrier setpoint into a matched 50 Ω load" }
        }
        if !view.error.is_empty() { span { role: "alert", "{view.error}" } }
        if view.retry { {key("Retry", false, None, send, Command::Retry)} }
        div { class: "bench-fields", {view.dial("Carrier","Hz",logarithmic(v.frequency_hz,9e3,1.5e9),false,send,|hz|json!({"frequencyHz":hz}))} {slot("level")} }
        div { class: "bench-keys",
            {key("Modulation", disabled, Some(v.modulation_enabled), send, Command::Change(json!({"modulationEnabled":!v.modulation_enabled})))}
            for kind in [Modulation::Am, Modulation::Fm, Modulation::Pm, Modulation::Pulse] {
                {key(kind.label(), disabled, Some(kind == v.modulation), send, Command::Change(json!({"modulation":kind})))}
            }
        }
        {modulation_panel}
        {slot("sweep")}
        {slot("port")}
        if view.legacy {
            small { "Place a new RF generator for LF terminals." }
        } else {
            section { class: "rf-group", aria_label: "Low frequency output",
                div { class: "bench-keys",
                    {key("LF output", disabled || !lf_wired && !panel.lf_enabled, Some(panel.lf_enabled), send, Command::Send(json!({"lfOutput":!panel.lf_enabled})))}
                    {key("LF sine", disabled, Some(!square), send, waveform(Wave::Sine))}
                    {key("LF square", disabled, Some(square), send, waveform(Wave::Square))}
                }
                div { class: "bench-fields", {view.low_frequency(send)} }
                small { "50 Ω load · Sine to 200 kHz · Square to 20 kHz · 0 Hz for signed DC" }
                {slot("lfPort")}
            }
        }
    }
}

fn choice<C: 'static>(
    label: &'static str,
    current: &str,
    values: &'static [(&'static str, &'static str)],
    disabled: bool,
    send: Callback<C>,
    action: fn(String) -> C,
) -> Element {
    rsx! {
        label { "{label}"
            select { disabled, value: current,
                onchange: move |event| send.call(action(event.value())),
                for &(wire, text) in values {
                    option { value: wire, selected: current == wire, "{text}" }
                }
            }
        }
    }
}
mod level;
mod modulation;
mod scan;
mod sweep;
mod train;

use super::controls::file::{self, FileCommand, Picker};

fn file_picker<C: 'static>(
    name: &'static str,
    disabled: bool,
    send: Callback<C>,
    action: fn(FileCommand) -> C,
) -> Element {
    let kind = if name == "list" { "sweep" } else { name };
    file::file_picker(
        Picker {
            name,
            disabled,
            class: "rf-file",
            accept: if name == "list" {
                ".csv,.txt,.lst"
            } else {
                ".csv,.txt"
            },
            max_mib: 8,
            limit_error: format!("Use a {kind} file up to 8 MiB."),
        },
        send,
        action,
    )
}
