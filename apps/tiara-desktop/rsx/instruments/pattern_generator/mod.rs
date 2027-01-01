//! Digital signal generator front panel and addressed pattern memory.
mod controller;
mod pod;
mod program;

use crate::instruments::digital::{DigitalKey, Integer, LogicWord, NumberField};
use dioxus::prelude::*;
use pod::Pod;
use program::{Memory, Protocol};
use serde::{Deserialize, Serialize};

crate::instrument_view!(
    PatternGenerator,
    Snapshot,
    controller::PanelCommand,
    controller::panel
);

#[derive(Deserialize)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Independent live indicators from the session"
)]
struct Snapshot {
    ready: bool,
    running: bool,
    id: String,
    links: Vec<i32>,
    voltage: bool,
    retry: bool,
    targets: bool,
    events: usize,
    error: String,
    selected: usize,
    settings: Settings,
}

#[derive(Deserialize)]
struct Settings {
    #[serde(rename = "clockHz")]
    clock_hz: f64,
    #[serde(default = "controller::lanes")]
    protocol: Protocol,
    #[serde(default = "controller::automatic")]
    schedule: Schedule,
    #[serde(default = "controller::memory")]
    memory: Memory,
    #[serde(default = "controller::pod")]
    pod: Pod,
    lanes: Vec<Lane>,
    length: u32,
    repeats: u32,
}

#[derive(Deserialize, Serialize, Clone)]
struct Lane {
    enabled: bool,
    kind: String,
    bits: String,
}

#[derive(Deserialize, Serialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Source {
    Internal,
    Manual,
    External,
}

#[derive(Deserialize, Serialize, Clone, Copy)]
#[serde(
    tag = "kind",
    rename_all = "lowercase",
    rename_all_fields = "camelCase"
)]
enum Schedule {
    Auto { interval_seconds: f64 },
    Burst { source: Source },
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
enum Edit {
    Protocol(Protocol),
    Schedule(Schedule),
    Pod(Pod),
    Repeats(u32),
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
enum LaneEdit {
    Kind(String),
    Bits(String),
    Enabled(bool),
}

#[derive(Serialize)]
#[serde(tag = "type")]
#[allow(
    clippy::enum_variant_names,
    reason = "The event bridge requires explicit command suffixes"
)]
enum Command {
    ClockCommand { value: f64 },
    RunCommand,
    StopCommand,
    ResetCommand,
    RetryCommand,
    PathCommand { voltage: bool },
    SelectLaneCommand { index: usize },
    ConfigureCommand { patch: Edit },
    EditLaneCommand { patch: LaneEdit },
    ResizeCommand { length: u32 },
    TriggerCommand { source: Source, seconds: f64 },
    OffsetCommand { offset: u32 },
    CountCommand { count: u32 },
    WriteWordCommand { index: u32, value: u16 },
}

fn render(view: &Snapshot, send: Callback<Command>) -> Element {
    let settings = &view.settings;
    let running = view.running;
    let connected = view.connected();
    let clock = crate::instruments::units::reading(settings.clock_hz, "Hz");
    let duration =
        crate::instruments::units::reading(f64::from(settings.length) / settings.clock_hz, "s");
    let status = if !connected {
        "disconnected"
    } else if running {
        "live"
    } else {
        "stopped"
    };
    let run = if running {
        "Stop"
    } else if matches!(settings.schedule, Schedule::Burst { .. }) {
        "Arm"
    } else {
        "Run"
    };
    let raw = matches!(settings.protocol, Protocol::Lanes);
    let serial = matches!(settings.protocol, Protocol::Rs232(_));
    rsx! {
        div { class: "logic-actions vi-summary",
            div { class: "vi-status", role: "status", "data-state": status, strong { "{status}" } span { "{clock}" } }
            DigitalKey { label: run, disabled: !view.ready || !connected && !running,
                onpress: move |()| send.call(if running { Command::StopCommand } else { Command::RunCommand }) }
            DigitalKey { label: "Reset", disabled: !view.ready, onpress: move |()| send.call(Command::ResetCommand) }
        }
        if !view.error.is_empty() { span { role: "alert", "{view.error}" } }
        if view.retry { DigitalKey { label: "Retry", onpress: move |()| send.call(Command::RetryCommand) } }
        label { "Output path"
            select { value: if view.voltage { "voltage" } else { "digital" }, disabled: running,
                onchange: move |event| send.call(Command::PathCommand { voltage: event.value() == "voltage" }),
                option { value: "digital", "Digital events" } option { value: "voltage", "Voltage to ground" }
            }
        }
        fieldset { class: "pattern-controls", disabled: !view.ready,
            div { class: "logic-fields",
                {view.clock_dial(send)}
                div { class: "logic-pair",
                    if raw { Integer { label: "Length", min: 1, max: 4096, value: settings.length,
                        oncommit: move |length| send.call(Command::ResizeCommand {length}) } }
                    if matches!(settings.schedule, Schedule::Auto { .. }) {
                        Integer { label: "Repeats", max: 65535, value: settings.repeats,
                            oncommit: move |n| send.call(Command::ConfigureCommand {patch: Edit::Repeats(n)}) }
                    }
                }
            }
            {schedule(settings.schedule, running, view.events, send)}
            {pod::controls(settings.pod, view.voltage, serial, send)}
            {program::program(settings.protocol, &settings.memory, view.selected, send)}
            if raw || matches!(settings.protocol, Protocol::Parallel(_)) { {lanes(settings, view.selected, raw, send)} }
            if raw { small { "One cycle lasts {duration}. X is unknown. Z is high impedance." } }
            if view.ready && !view.voltage && !view.targets { small { "Add a digital pulse source to the circuit to drive a lane." } }
            small { if view.voltage { "Voltage mode allows 65,536 integration steps per batch. Burst times are measured from arming." }
                else { "Simulation limit per capture is 1,000,000 cycles and 1,000,000 edges." } }
        }
    }
}

fn schedule(current: Schedule, running: bool, events: usize, send: Callback<Command>) -> Element {
    let mut time = use_signal(|| 0.0);
    let set = move |schedule| {
        send.call(Command::ConfigureCommand {
            patch: Edit::Schedule(schedule),
        });
    };
    let kind = if matches!(current, Schedule::Auto { .. }) {
        "auto"
    } else {
        "burst"
    };
    rsx! {
        div { class: "logic-pair",
            label { "Trigger"
                select { value: kind, onchange: move |event| set(if event.value() == "auto" {
                    Schedule::Auto { interval_seconds: 0.0 }
                } else { Schedule::Burst { source: Source::Internal } }),
                    option { value: "auto", "Auto" } option { value: "burst", "Burst" }
                }
            }
            if let Schedule::Auto { interval_seconds } = current {
                NumberField { label: "Interval (s)", fraction: true, max: 30., value: interval_seconds,
                    oncommit: move |interval_seconds| set(Schedule::Auto {interval_seconds}) }
            }
            if let Schedule::Burst { source } = current {
                label { "Trigger source"
                    select { value: match source { Source::Internal => "internal", Source::Manual => "manual", Source::External => "external" },
                        onchange: move |event| set(Schedule::Burst {source: match event.value().as_str() {
                            "manual" => Source::Manual, "external" => Source::External, _ => Source::Internal
                        }}),
                        option { value: "internal", "Internal" } option { value: "manual", "Manual" } option { value: "external", "Simulated external" }
                    }
                }
                if source != Source::Internal {
                    NumberField { label: "Event time (s)", fraction: true, max: 9007., value: time(), oncommit: move |value| time.set(value) }
                    DigitalKey { label: if source == Source::Manual { "Trigger once" } else { "External edge" }, disabled: !running,
                        onpress: move |()| send.call(Command::TriggerCommand { source, seconds: time() }) }
                }
            }
        }
        small {
            match current {
                Schedule::Auto { .. } => rsx! { "0 repeats runs continuously. Interval is idle time between cycles." },
                Schedule::Burst {source: Source::Internal} => rsx! { "One cycle at time zero per arm." },
                Schedule::Burst { .. } => rsx! { "{events}" if events == 1 { " event." } else { " events." }
                    " Enter increasing simulation times. Overlapping bursts are refused. Edits and Stop clear events." },
            }
        }
    }
}

fn lanes(settings: &Settings, selected: usize, raw: bool, send: Callback<Command>) -> Element {
    let Some(lane) = settings.lanes.get(selected) else {
        return rsx! {};
    };
    let enabled = lane.enabled;
    let edit = move |patch| send.call(Command::EditLaneCommand { patch });
    rsx! {
        div { class: "pattern-lanes", aria_label: "Digital lanes",
            for (index, item) in settings.lanes.iter().enumerate() {
                button { class: "vi-key", r#type: "button", aria_pressed: (index == selected).to_string(),
                    onclick: move |_| send.call(Command::SelectLaneCommand {index}),
                    span { class: "vi-lamp", aria_hidden: "true" }
                    "D{index} "
                    small { if !item.enabled { "off" } else if raw { "{item.kind}" } else { "on" } }
                    strong {
                        if let Protocol::Parallel(p) = settings.protocol {
                            if p.tri_state & (1 << index) != 0 { "Mask" } else { "Word" }
                        } else if item.kind == "data" { "{item.bits}" } else if item.kind == "counter" { "Bit {index}" }
                        else { "{item.kind}" }
                    }
                }
            }
        }
        div { class: "logic-pair",
            div { "data-rsx-slot": "lane" }
            if raw {
                label { "Pattern"
                    select { value: "{lane.kind}", onchange: move |event| edit(LaneEdit::Kind(event.value())),
                        option { value: "data", "Data" } option { value: "clock", "Clock" } option { value: "counter", "Counter" }
                        option { value: "low", "Low" } option { value: "high", "High" } option { value: "alternating", "Alternating 01" }
                        for n in [8, 16, 32] { option { value: "prbs{n}", selected: lane.kind == format!("prbs{n}"), "PRBS {n}" } }
                    }
                }
            }
        }
        div { class: "logic-actions",
            DigitalKey { label: "D{selected} enabled", pressed: enabled, onpress: move |()| edit(LaneEdit::Enabled(!enabled)) }
            if raw && lane.kind == "data" {
                LogicWord { key: "{selected}/{settings.length}", label: "Lane data", bits: lane.bits.clone(), length: settings.length as usize,
                    oncommit: move |bits| edit(LaneEdit::Bits(bits)) }
            }
        }
    }
}
