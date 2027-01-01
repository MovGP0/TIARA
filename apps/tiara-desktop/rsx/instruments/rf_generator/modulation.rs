use super::{choice, key, slot};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

const SOURCES: &[(&str, &str)] = &[("internal", "Internal"), ("external", "External")];
const WAVES: &[(&str, &str)] = &[("sine", "Sine"), ("square", "Square")];

#[derive(Deserialize)]
struct Analog {
    disabled: bool,
    waveform: String,
    external: Option<External>,
}

#[derive(Deserialize)]
struct External {
    waveform: String,
    coupling: String,
}

#[derive(Clone, Serialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
enum AnalogCommand {
    Source(String),
    Wave(String),
    Input(String),
    Coupling(String),
}

crate::instrument_view!(RfAnalog, Analog, AnalogCommand, analog);

fn analog(v: &Analog, send: Callback<AnalogCommand>) -> Element {
    let source = if v.external.is_some() {
        "external"
    } else {
        "internal"
    };
    rsx! {
        section { class: "rf-group", aria_label: "Analog modulation",
            div { class: "bench-keys",
                {choice("Modulation source", source, SOURCES, v.disabled, send, AnalogCommand::Source)}
                {choice("Internal wave", &v.waveform, WAVES, v.disabled || v.external.is_some(), send, AnalogCommand::Wave)}
            }
            div { class: "bench-fields", {slot("rate")} {slot("deviation")} }
            if let Some(external) = &v.external {
                div { class: "bench-keys",
                    strong { "Simulated EXT MOD" }
                    {choice("Input wave", &external.waveform, WAVES, v.disabled, send, AnalogCommand::Input)}
                    {choice("Coupling", &external.coupling, &[("ac", "AC"), ("dc", "DC")], v.disabled, send, AnalogCommand::Coupling)}
                }
                div { class: "bench-fields",
                    {slot("inputRate")} {slot("inputLevel")} {slot("inputBias")}
                    small { "1 Vpp for full scale. Keep the input within ±0.5 V. AC coupling removes bias." }
                }
            }
        }
    }
}

#[derive(Deserialize)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "The snapshot reports independent switch and terminal states."
)]
struct Pulse {
    disabled: bool,
    external: bool,
    trigger: Trigger,
    inverse: bool,
    output: bool,
    inactive: bool,
    status: Option<Status>,
    duty: Option<f64>,
}

#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Trigger {
    Auto,
    External,
    Gate,
    Key,
    Bus,
}

impl Trigger {
    const fn value(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::External => "external",
            Self::Gate => "gate",
            Self::Key => "key",
            Self::Bus => "bus",
        }
    }
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Status {
    trigger_in: bool,
    pulse_in: bool,
    gate: bool,
    output: Option<bool>,
}

#[derive(Clone, Serialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
enum PulseCommand {
    Source(String),
    Trigger(String),
    Inverse(String),
    Output,
    PulseIn,
    TriggerIn,
    Key,
    Bus,
}

crate::instrument_view!(RfPulse, Pulse, PulseCommand, pulse);

fn pulse(v: &Pulse, send: Callback<PulseCommand>) -> Element {
    let source = if v.external { "external" } else { "internal" };
    let locked = v.disabled || v.external;
    let gate = v.trigger == Trigger::Gate;
    let triggers = &[
        ("auto", "Auto"),
        ("external", "Ext Trig"),
        ("gate", "Ext Gate"),
        ("key", "Key"),
        ("bus", "Bus"),
    ];
    let edge = if v.inverse { "inverse" } else { "normal" };
    let edges = if gate {
        &[("normal", "Normal"), ("inverse", "Inverse")]
    } else {
        &[("normal", "Rising"), ("inverse", "Falling")]
    };
    let fallback = Status::default();
    let status = v.status.as_ref().unwrap_or(&fallback);
    rsx! {
        section { class: "rf-group", aria_label: "Pulse modulation",
            div { class: "bench-keys",
                {choice("Pulse source", source, SOURCES, v.disabled, send, PulseCommand::Source)}
                {choice("Trigger mode", v.trigger.value(), triggers, locked, send, PulseCommand::Trigger)}
                {key("Pulse out", locked, Some(!v.external && v.output), send, PulseCommand::Output)}
            }
            {slot("train")}
            div { class: "bench-fields", {slot("period")} {slot("width")} }
            if !v.external && matches!(v.trigger, Trigger::Gate | Trigger::External) {
                div { class: "bench-fields",
                    if !gate { {slot("delay")} }
                    {choice(if gate { "Gate polarity" } else { "Trigger slope" }, edge, edges, v.disabled, send, PulseCommand::Inverse)}
                }
            }
            div { class: "bench-keys",
                if v.external {
                    {key("Pulse in", v.inactive, Some(status.pulse_in), send, PulseCommand::PulseIn)}
                } else {
                    match v.trigger {
                        Trigger::Gate | Trigger::External => key("Trigger in", v.inactive, Some(status.trigger_in), send, PulseCommand::TriggerIn),
                        Trigger::Key => key("Key trigger", v.inactive, None, send, PulseCommand::Key),
                        Trigger::Bus => key("Bus trigger", v.inactive, None, send, PulseCommand::Bus),
                        Trigger::Auto => rsx! {},
                    }
                }
                small {
                    "Simulated TTL · Gate " if status.gate { "high" } else { "low" }
                    if !v.external && v.output {
                        " · Pulse out " if status.output.unwrap_or_default() { "high" } else { "low" }
                    }
                }
            }
            if let Some(duty) = v.duty { small { "{duty}% duty · Minimum width and off time 10 ns" } }
        }
    }
}
