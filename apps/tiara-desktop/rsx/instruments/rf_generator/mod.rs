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

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "The snapshot reports independent switch and terminal states."
)]
struct Snapshot {
    disabled: bool,
    rf_wired: bool,
    lf_wired: bool,
    enabled: bool,
    lf_enabled: bool,
    legacy: bool,
    square: bool,
    carrier: Option<String>,
    nominal: String,
    rms: String,
    modulation: Modulation,
    modulation_enabled: bool,
    corrected: bool,
    sweep: bool,
    point: Option<u32>,
    error: String,
    retry: bool,
}

#[derive(Clone, Copy, Serialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
enum Command {
    Output,
    Restart,
    Reset,
    Retry,
    ToggleModulation,
    Modulation(Modulation),
    LfOutput,
    Square(bool),
}

crate::instrument_view!(RfGenerator, Snapshot, Command, render);

fn render(view: &Snapshot, send: Callback<Command>) -> Element {
    let v = view;
    let status = if !v.rf_wired && !v.lf_wired {
        "disconnected"
    } else if v.enabled || v.lf_enabled {
        "live"
    } else {
        "stopped"
    };
    let carrier = v.carrier.as_deref().unwrap_or("Frequency unavailable");
    let rf = if v.enabled { "RF on" } else { "RF off" };
    let modulation = if v.modulation_enabled {
        v.modulation.label()
    } else {
        "Unmodulated"
    };
    rsx! {
        div { class: "bench-keys vi-summary",
            div { class: "vi-status", role: "status", "data-state": status, strong { "{status}" } span { "50 Ω" } }
            {key("RF output", v.disabled || !v.rf_wired && !v.enabled, Some(v.enabled), send, Command::Output)}
            {key("Restart", v.disabled, None, send, Command::Restart)}
            {key("Reset", v.disabled, None, send, Command::Reset)}
        }
        div { class: "vi-screen",
            output { "{carrier}" }
            b { "{v.nominal} · {v.rms} RMS" }
            span {
                "{rf} · {modulation}"
                if v.corrected { " · UF" }
                if v.sweep {
                    " · Sweep"
                    if let Some(point) = v.point.filter(|_| v.enabled) { " · Point {point}" }
                }
            }
            small { "Carrier setpoint into a matched 50 Ω load" }
        }
        if !v.error.is_empty() { span { role: "alert", "{v.error}" } }
        if v.retry { {key("Retry", false, None, send, Command::Retry)} }
        div { class: "bench-fields", {slot("carrier")} {slot("level")} }
        div { class: "bench-keys",
            {key("Modulation", v.disabled, Some(v.modulation_enabled), send, Command::ToggleModulation)}
            for kind in [Modulation::Am, Modulation::Fm, Modulation::Pm, Modulation::Pulse] {
                {key(kind.label(), v.disabled, Some(kind == v.modulation), send, Command::Modulation(kind))}
            }
        }
        {slot("modulation")}
        {slot("sweep")}
        {slot("port")}
        if v.legacy {
            small { "Place a new RF generator for LF terminals." }
        } else {
            section { class: "rf-group", aria_label: "Low frequency output",
                div { class: "bench-keys",
                    {key("LF output", v.disabled || !v.lf_wired && !v.lf_enabled, Some(v.lf_enabled), send, Command::LfOutput)}
                    {key("LF sine", v.disabled, Some(!v.square), send, Command::Square(false))}
                    {key("LF square", v.disabled, Some(v.square), send, Command::Square(true))}
                }
                div { class: "bench-fields", {slot("lfFrequency")} {slot("lfLevel")} }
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
