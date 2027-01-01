//! Logic analyzer panel, lane selection and trigger controls.
mod parallel;
mod serial;
mod timing;
use crate::instruments::digital::{DigitalKey, Integer, LogicWord, commit_on_enter, input_element};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(LogicAnalyzer, Snapshot, Action, render);

#[derive(Deserialize)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Independent session and display flags"
)]
struct Snapshot {
    channels: Vec<Channel>,
    selected: usize,
    ready: bool,
    connected: bool,
    running: bool,
    retry: bool,
    info: String,
    error: String,
    voltage: bool,
    cursors: bool,
    delta: String,
    serial: Option<String>,
    trigger: Trigger,
}

#[derive(Deserialize)]
struct Channel {
    enabled: bool,
    label: String,
    group: usize,
}

impl Channel {
    fn name(&self, index: usize) -> String {
        if self.label.is_empty() {
            format!("D{index}")
        } else {
            self.label.clone()
        }
    }
}

#[derive(Deserialize)]
struct Trigger {
    kind: TriggerKind,
    source: usize,
    pattern: String,
    timing: Timing,
}

#[derive(Deserialize, Serialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
enum TriggerKind {
    Auto,
    Rising,
    Falling,
    Pattern,
    PatternEdge,
    Pulse,
    Duration,
    Timeout,
    NthEdge,
    Delay,
    Setup,
    Hold,
    SetupHold,
}

impl TriggerKind {
    const CHOICES: [(Self, &'static str, &'static str); 13] = [
        (Self::Auto, "auto", "Auto"),
        (Self::Rising, "rising", "Rising"),
        (Self::Falling, "falling", "Falling"),
        (Self::Pattern, "pattern", "Pattern"),
        (Self::PatternEdge, "patternEdge", "Edge in pattern"),
        (Self::Pulse, "pulse", "Pulse width"),
        (Self::Duration, "duration", "Duration"),
        (Self::Timeout, "timeout", "Timeout"),
        (Self::NthEdge, "nthEdge", "Nth edge"),
        (Self::Delay, "delay", "Delay"),
        (Self::Setup, "setup", "Setup"),
        (Self::Hold, "hold", "Hold"),
        (Self::SetupHold, "setupHold", "Setup / hold"),
    ];
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
struct Timing {
    falling: bool,
    second: usize,
    second_falling: bool,
    comparison: Comparison,
    count: u32,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Comparison {
    Less,
    Greater,
    Inside,
    Outside,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
#[derive(Clone)]
enum LanePatch {
    Enabled(bool),
    Label(String),
    Group(usize),
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
enum TriggerPatch {
    Kind(TriggerKind),
    Source(usize),
    Pattern(String),
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
enum TimingPatch {
    Falling(bool),
    SecondFalling(bool),
    Second(usize),
    Comparison(String),
    Count(u32),
}

#[derive(Serialize)]
#[allow(
    clippy::enum_variant_names,
    reason = "Instrument commands carry the command suffix on the wire"
)]
#[serde(tag = "type")]
enum Action {
    RunCommand,
    StopCommand,
    ResetCommand,
    SingleCommand,
    RetryCommand,
    CursorsCommand,
    PathCommand { voltage: bool },
    SelectLaneCommand { index: usize },
    EditLaneCommand { patch: LanePatch },
    BankCommand { lanes: Vec<usize>, patch: LanePatch },
    ThresholdCommand { volts: f64 },
    TriggerCommand { patch: TriggerPatch },
    TimingCommand { patch: TimingPatch },
}

fn render(view: &Snapshot, send: Callback<Action>) -> Element {
    let running = view.running;
    let status = if !view.connected {
        "disconnected"
    } else if running {
        "live"
    } else {
        "stopped"
    };
    let Some(lane) = view.channels.get(view.selected) else {
        return rsx! {};
    };
    rsx! {
        div { class: "logic-actions vi-summary",
            div { class: "vi-status", role: "status", "data-state": status, strong { "{status}" } span { "{view.info}" } }
            DigitalKey { label: if running { "Stop" } else { "Run" }, disabled: !view.ready || !view.connected && !running,
                onpress: move |()| send.call(if running { Action::StopCommand } else { Action::RunCommand }) }
            DigitalKey { label: "Single", disabled: !view.ready || !view.connected, onpress: move |()| send.call(Action::SingleCommand) }
            DigitalKey { label: "Clear", disabled: !view.ready, onpress: move |()| send.call(Action::ResetCommand) }
            DigitalKey { label: "Cursors", pressed: view.cursors, disabled: !view.ready, onpress: move |()| send.call(Action::CursorsCommand) }
        }
        if !view.error.is_empty() { span { role: "alert", "{view.error}" } }
        if view.retry { DigitalKey { label: "Retry", onpress: move |()| send.call(Action::RetryCommand) } }
        div { class: "logic-body",
            div { "data-rsx-slot": "timing" }
            div { class: "logic-bank",
                label { "Input signals"
                    select { value: if view.voltage { "voltage" } else { "logic" },
                        onchange: move |event| send.call(Action::PathCommand { voltage: event.value() == "voltage" }),
                        option { value: "logic", "Digital events" } option { value: "voltage", "Voltage to ground" }
                    }
                }
                div { class: "logic-pair",
                    label { "Lane"
                        select { value: "{view.selected}", onchange: move |event| {
                            if let Ok(index) = event.value().parse() { send.call(Action::SelectLaneCommand { index }); }
                        },
                            for (i,c) in view.channels.iter().enumerate() {
                                option { value: "{i}", selected: view.selected == i, "D{i}" if !c.enabled { " · Off" } }
                            }
                        }
                    }
                    div { "data-rsx-slot": "probe" }
                }
                fieldset { disabled: !view.ready, class: "logic-bank",
                    {lane_controls(lane, view.selected, send)}
                    {bank(view, send)}
                    if let Some(serial) = &view.serial {
                        small { "Serial trigger · {serial}. Select Decode only to restore the lane trigger." }
                    } else { {trigger(&view.trigger, send)} }
                    div { "data-rsx-slot": "time" }
                    div { "data-rsx-slot": "position" }
                }
            }
        }
        div { "data-rsx-slot": "parallel" }
        div { "data-rsx-slot": "serial" }
        if view.cursors {
            div { class: "logic-fields",
                div { "data-rsx-slot": "cursors" }
                b { "Δt {view.delta}" }
            }
        }
    }
}

fn lane_controls(lane: &Channel, selected: usize, send: Callback<Action>) -> Element {
    let edit = move |patch| send.call(Action::EditLaneCommand { patch });
    let enabled = lane.enabled;
    let previous = lane.label.clone();
    rsx! {
        div { class: "logic-pair",
            label { "Label"
                for key in [format!("{selected}-{}", lane.label)] {
                    input { key: "{key}", maxlength: "32", initial_value: "{lane.label}", onkeydown: move |event| commit_on_enter(&event),
                        onblur: {
                            let old = previous.clone();
                            move |event| {
                                if let Some(input) = input_element(&event) && input.value() != old { edit(LanePatch::Label(input.value())); }
                            }
                        }
                    }
                }
            }
            label { "Group"
                select { value: "{lane.group}", onchange: move |event| {
                    if let Ok(group) = event.value().parse() { edit(LanePatch::Group(group)); }
                },
                    option { value: "0", "None" }
                    for i in 1..=4 { option { value: "{i}", selected: lane.group == i, "Bus {i}" } }
                }
            }
        }
        label { "Signal preset"
            select { value: "", onchange: move |event| edit(LanePatch::Label(event.value())),
                option { value: "", disabled: true, "Choose a signal" }
                option { "D{selected}" }
                for label in ["CLK", "CS", "DATA", "SDA", "SCL", "MOSI", "MISO", "RX", "TX", "RESET"] { option { "{label}" } }
            }
        }
        DigitalKey { label: "D{selected} enabled", pressed: enabled, onpress: move |()| edit(LanePatch::Enabled(!enabled)) }
    }
}

fn bank(view: &Snapshot, send: Callback<Action>) -> Element {
    let mut target = use_signal(|| String::from("all"));
    let selection = target();
    let bank = if view.selected < 8 {
        "D0–D7"
    } else {
        "D8–D15"
    };
    let members: Vec<_> = view
        .channels
        .iter()
        .enumerate()
        .filter(|(index, ch)| match selection.as_str() {
            "all" => true,
            "lower" => *index < 8,
            "upper" => *index >= 8,
            group => group.parse() == Ok(ch.group),
        })
        .map(|(index, _)| index)
        .collect();
    let grouped = members.iter().any(|i| view.channels[*i].group != 0);
    let empty = members.is_empty();
    let apply = move |patch: LanePatch| {
        let lanes = members.clone();
        move |()| {
            send.call(Action::BankCommand {
                lanes: lanes.clone(),
                patch: patch.clone(),
            });
        }
    };
    rsx! {
        if view.voltage {
            div { "data-rsx-slot": "threshold" }
            small { "{bank} presets · High above threshold" }
            div { class: "logic-pair",
                DigitalKey { label: "TTL 1.4 V", onpress: move |()| send.call(Action::ThresholdCommand {volts: 1.4}) }
                DigitalKey { label: "CMOS 1.65 V", onpress: move |()| send.call(Action::ThresholdCommand {volts: 1.65}) }
            }
        } else { small { "Thresholds do not apply to digital events." } }
        label { "Lane selection"
            select { value: "{selection}", onchange: move |event| target.set(event.value()),
                option { value: "all", "All inputs" }
                option { value: "lower", "D0–D7" }
                option { value: "upper", "D8–D15" }
                for group in 1..=4 { option { value: "{group}", "Bus {group}" } }
            }
        }
        div { class: "logic-actions",
            DigitalKey { label: "Show", disabled: empty, onpress: apply(LanePatch::Enabled(true)) }
            DigitalKey { label: "Hide", disabled: empty, onpress: apply(LanePatch::Enabled(false)) }
            DigitalKey { label: "Ungroup", disabled: !grouped, onpress: apply(LanePatch::Group(0)) }
        }
    }
}

fn trigger(config: &Trigger, send: Callback<Action>) -> Element {
    use TriggerKind::{
        Auto, Delay, Duration, Hold, NthEdge, Pattern, PatternEdge, Pulse, Setup, SetupHold,
        Timeout,
    };
    let Trigger {
        kind,
        source,
        ref pattern,
        timing,
    } = *config;
    let check = matches!(kind, Setup | Hold | SetupHold);
    let pair = check || kind == Delay;
    let compare = matches!(kind, Pulse | Duration | Delay);
    let range = matches!(timing.comparison, Comparison::Inside | Comparison::Outside);
    let timed = compare || check || matches!(kind, Timeout | NthEdge);
    let edit = move |patch| send.call(Action::TriggerCommand { patch });
    let update = move |patch| send.call(Action::TimingCommand { patch });
    let direction = move |second: bool| {
        let falling = if second {
            timing.second_falling
        } else {
            timing.falling
        };
        let pulse = kind == Pulse;
        let label = if pulse {
            "Polarity"
        } else if second {
            "Edge B"
        } else {
            "Edge"
        };
        rsx! {
            label { "{label}"
                select { value: if falling { "falling" } else { "rising" }, onchange: move |event| {
                    let is_falling = event.value() == "falling";
                    update(if second { TimingPatch::SecondFalling(is_falling) } else { TimingPatch::Falling(is_falling) });
                },
                    option { value: "rising", if pulse { "Positive" } else { "Rising" } }
                    option { value: "falling", if pulse { "Negative" } else { "Falling" } }
                }
            }
        }
    };
    rsx! {
        div { class: "logic-pair logic-trigger-fields",
            label { "Trigger"
                select { onchange: move |event| {
                    if let Some((selected,_,_)) = TriggerKind::CHOICES.iter().find(|(_,id,_)| *id == event.value()) {
                        edit(TriggerPatch::Kind(*selected));
                    }
                },
                    for (key,id,label) in TriggerKind::CHOICES { option { value: id, selected: key == kind, "{label}" } }
                }
            }
            label { if check { "Clock" } else if pair { "Source A" } else { "Source" }
                select { value: "{source}", disabled: matches!(kind, Auto | Pattern | Duration), onchange: move |event| {
                    if let Ok(i) = event.value().parse() { edit(TriggerPatch::Source(i)); }
                },
                    for i in 0..16 { option { value: "{i}", selected: i == source, "D{i}" } }
                }
            }
        }
        if matches!(kind, Pattern | Duration | PatternEdge) {
            LogicWord { label: "D0 to D15 · - matches any", wildcard: true, allow_empty: kind == PatternEdge,
                bits: pattern.clone(), length: 16, oncommit: move |text| edit(TriggerPatch::Pattern(text)) }
        }
        if kind == PatternEdge { small { "The edge replaces the D{source} pattern bit." } }
        if pair {
            label { if check { "Data" } else { "Source B" }
                select { value: "{timing.second}", onchange: move |event| {
                    if let Ok(i) = event.value().parse() { update(TimingPatch::Second(i)); }
                },
                    for i in (0..16).filter(|i| *i != source) { option { value: "{i}", selected: i == timing.second, "D{i}" } }
                }
            }
        }
        if kind == PatternEdge || timed && kind != Duration {
            div { class: "logic-pair", {direction(false)} if kind == Delay { {direction(true)} } }
        }
        if compare {
            label { "Condition"
                select { onchange: move |event| update(TimingPatch::Comparison(event.value())),
                    option { value: "greater", selected: timing.comparison == Comparison::Greater, "Greater than" }
                    option { value: "less", selected: timing.comparison == Comparison::Less, "Less than" }
                    option { value: "inside", selected: timing.comparison == Comparison::Inside, "Inside range" }
                    option { value: "outside", selected: timing.comparison == Comparison::Outside, "Outside range" }
                }
            }
        }
        if timed && kind != Hold { div { "data-rsx-slot": "lower" } }
        if compare && range || matches!(kind, Hold | SetupHold) { div { "data-rsx-slot": "upper" } }
        if kind == NthEdge { Integer { label: "Edge count", min: 1, max: 65535, value: timing.count,
            oncommit: move |count| update(TimingPatch::Count(count)) } }
    }
}
