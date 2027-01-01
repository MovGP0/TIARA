use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
enum Mode {
    CC,
    CV,
    CR,
    CP,
}
#[derive(Deserialize)]
struct Program {
    state: String,
    step: Option<usize>,
    cycle: Option<u64>,
    level: Option<String>,
    value: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "The view presents independent instrument controls and interlocks"
)]
struct Snapshot {
    mode: Mode,
    active_mode: Mode,
    labels: Vec<String>,
    range: String,
    enabled: bool,
    ready: bool,
    short: bool,
    locked: bool,
    dynamic: bool,
    list: bool,
    test: Option<String>,
    kind: String,
    trigger: String,
    static_slew: bool,
    separate_fall: bool,
    latch: bool,
    has_start: bool,
    armed: bool,
    restore: Option<String>,
    can_start: bool,
    status: Option<Program>,
}
#[derive(Serialize)]
#[serde(tag = "type")]
enum Command {
    ModeCommand { value: Mode },
    RangeCommand { value: String },
    SourceTestCommand { value: String },
    TransientCommand { value: String },
    TriggerSourceCommand { value: String },
    StaticSlewCommand { enabled: bool },
    SeparateFallCommand { enabled: bool },
    LatchCommand { enabled: bool },
    DynamicCommand,
    ListCommand,
    TriggerCommand,
}

crate::instrument_view!(LoadSetup, Snapshot, Command, render);

fn render(view: &Snapshot, send: Callback<Command>) -> Element {
    let checked = view.test.is_some();
    let dynamic = view.dynamic;
    let list = view.list;
    let mode = view.mode;
    let gated = match view.test.as_deref() {
        Some("charger" | "factory") => false,
        Some(_) => true,
        None => !dynamic && !list && matches!(mode, Mode::CC | Mode::CR),
    };
    rsx! {
        fieldset {class:"load-controls",disabled:!view.ready || view.short,
            if view.short {
                div {class:"load-status", "data-failure":"true",role:"status",
                    b {"SHORT · 44 A ceiling"} span {"Release Short to return to {mode:?}"}
                }
            }
            if dynamic || list { {program(view,send)} }
            if checked { div {"data-rsx-slot":"status"} }
            div {class:"power-keys",
                for value in [Mode::CC,Mode::CV,Mode::CR,Mode::CP] {
                    button {class:"vi-key",r#type:"button",aria_pressed:"{value == view.active_mode}",disabled:checked || list || dynamic,
                        onclick:move |_|send.call(Command::ModeCommand{value}),
                        span {class:"vi-lamp",aria_hidden:"true"} "{value:?}" }
                }
                button {class:"vi-key",r#type:"button",aria_pressed:"{dynamic}",disabled:mode!=Mode::CC || view.enabled || checked || list,
                    onclick:move |_|send.call(Command::DynamicCommand),
                    span {class:"vi-lamp",aria_hidden:"true"} "Dynamic" }
                button {class:"vi-key",r#type:"button",aria_pressed:"{list}",disabled:view.enabled || dynamic || checked,
                    onclick:move |_|send.call(Command::ListCommand),
                    span {class:"vi-lamp",aria_hidden:"true"} "List" }
            }
            if let Some(value) = &view.restore { small {"Returning to static {mode:?} restores Auto range for {value}."} }
            fieldset { disabled:view.enabled,
                div {class:"load-grid",
                    if let [low,high] = view.labels.as_slice() {
                        label {"Range"
                            select {value:"{view.range}", onchange:move |e| send.call(Command::RangeCommand{value:e.value()}),
                                option {value:"auto","Auto"} option {value:"low","Low · {low}"} option {value:"high","High · {high}"}
                            }
                        }
                    }
                    if list { {trigger_menu(view,send)} }
                    else if !dynamic {
                        label {"Source test"
                            select {value:view.test.as_deref().unwrap_or_default(), onchange:move |e|send.call(Command::SourceTestCommand{value:e.value()}),
                                option {value:"","None"} option {value:"ocp","OCP test"} option {value:"opp","OPP test"}
                                option {value:"battery","Battery discharge"} option {value:"charger","CC + CV charger"}
                                option {value:"factory","Factory test"}
                            }
                        }
                    }
                }
                if list {div {"data-rsx-slot":"list"}}
                else if dynamic {{levels(view,send)}}
                else if checked {div {"data-rsx-slot":"diagnostics"}}
            }
            if !dynamic && !list && !checked {
                div {class:"power-fields",
                    div {"data-rsx-slot":"level"}
                    if mode == Mode::CC {
                        div {class:"load-cutoff",
                            label { input {r#type:"checkbox", checked:view.static_slew,
                                onchange:move |e|send.call(Command::StaticSlewCommand{enabled:e.checked()})} "Static slew" }
                            if view.static_slew {div {"data-rsx-slot":"staticSlew"}} else {small {"Immediate"}}
                        }
                    }
                }
            }
            if gated {
                fieldset {disabled:view.enabled,
                    div {class:"load-grid",
                        div {"data-rsx-slot":"start"}
                        label {class:"load-check",input {r#type:"checkbox",checked:view.latch,disabled:!view.has_start,
                            onchange:move |e|send.call(Command::LatchCommand{enabled:e.checked()})} "Von latch"}
                    }
                    if view.armed {small {"Input armed · waiting for start voltage"}}
                }
            }
            fieldset {class:"load-protection",disabled:view.locked,
                span {"Load protection"}
                div {"data-rsx-slot":"ovp"} div {"data-rsx-slot":"ocp"} div {"data-rsx-slot":"opp"}
            }
        }
    }
}

fn program(view: &Snapshot, send: Callback<Command>) -> Element {
    let status = view.status.as_ref();
    let state = status.map_or("idle", |s| s.state.as_str());
    let ready = if view.enabled {
        state == "armed" || (view.list && state == "holding")
    } else {
        view.list && view.can_start
    };
    let label = match view.trigger.as_str() {
        "bus" => "Send bus trigger",
        "digital" => "Pulse digital input",
        _ => "Trigger",
    };
    rsx! {
        div {class:"load-status",
            b {role:"status","{state.to_uppercase()}"}
            if let Some(s)=status {
                if let Some(step)=s.step { span {"Step {step}" if let Some(cycle)=s.cycle {" · Cycle {cycle}"} } }
                if let Some(level)=&s.level {span {"Level {level.to_uppercase()}"}}
                if let Some(value)=&s.value {span {"{value}"}}
            }
            if view.list || view.kind!="continuous" {
                button {class:"vi-key",r#type:"button",disabled:!ready,onclick:move |_|send.call(Command::TriggerCommand),
                    if view.list && !view.enabled {"Start list · "} "{label}"
                }
            }
        }
    }
}

fn trigger_menu(view: &Snapshot, send: Callback<Command>) -> Element {
    rsx! {
        label {"Trigger source"
            select {value:"{view.trigger}",onchange:move |e|send.call(Command::TriggerSourceCommand{value:e.value()}),
                option {value:"manual","Manual"} option {value:"bus","Bus"} option {value:"digital","Simulated digital"}
            }
        }
    }
}

fn levels(view: &Snapshot, send: Callback<Command>) -> Element {
    rsx! {
        div {class:"load-grid",
            label {"Transient"
                select {value:"{view.kind}",onchange:move |e|send.call(Command::TransientCommand{value:e.value()}),
                    option {value:"continuous","Continuous"} option {value:"pulsed","Pulsed"} option {value:"toggled","Toggled"}
                }
            }
            if view.kind!="continuous" {{trigger_menu(view,send)}}
        }
        div {class:"load-grid",
            div {"data-rsx-slot":"low"} div {"data-rsx-slot":"high"}
            if view.kind=="continuous" {div {"data-rsx-slot":"lowTime"}}
            if view.kind!="toggled" {div {"data-rsx-slot":"highTime"}}
        }
        div {class:"load-grid",
            div {"data-rsx-slot":"slew"}
            div {class:"load-cutoff",
                label {input {r#type:"checkbox",checked:view.separate_fall,
                    onchange:move |e|send.call(Command::SeparateFallCommand{enabled:e.checked()})} "Separate fall"}
                if view.separate_fall { div {"data-rsx-slot":"fall"} } else {small {"Same as rise"}}
            }
        }
        small {"Starts at B (low). Slew rate sets the rise to A (high)."
            if view.kind=="pulsed" {" Each trigger pulses A then returns to B."}
            if view.kind=="toggled" {" Each trigger switches levels."}
        }
    }
}
