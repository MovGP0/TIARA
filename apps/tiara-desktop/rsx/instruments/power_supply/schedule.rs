//! A timer and a delayer have the same sequencing, paging and enable rules.
use dioxus::prelude::*;
use serde::Serialize;

mod draft;
use draft::{Draft, Input, Program};

#[derive(Clone)]
struct Group {
    volts: Option<String>,
    current_limit: Option<String>,
    seconds: String,
    enabled: Option<bool>,
}

#[allow(
    clippy::struct_excessive_bools,
    reason = "Independent control states supplied by the bench session"
)]
struct Snapshot {
    count: String,
    cycles: String,
    continuous: bool,
    end: String,
    delay: bool,
    page: Vec<Group>,
    offset: usize,
    total: usize,
    current: Option<i32>,
    limit: f64,
    active: bool,
    blocked: bool,
    disabled: bool,
    dirty: bool,
    error: String,
    status: String,
    clock_seconds: u32,
    page_size: usize,
    duration: String,
    volts: Option<String>,
    amperes: Option<String>,
    condition: Option<String>,
    value: Option<String>,
    unit: Option<String>,
}

#[derive(Clone, Copy)]
enum Field {
    Volts,
    CurrentLimit,
    Seconds,
    Enabled,
}

enum Command {
    ResizeCommand {
        value: String,
    },
    CyclesCommand {
        value: String,
    },
    ContinuousCommand {
        enabled: bool,
    },
    EndCommand {
        value: String,
    },
    EditGroupCommand {
        index: usize,
        field: Field,
        value: String,
    },
    PageCommand {
        offset: usize,
    },
    AlternateCommand {
        enabled: bool,
    },
    ConditionCommand {
        value: String,
    },
    ThresholdCommand {
        value: String,
    },
    ApplyCommand,
    ToggleCommand,
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum ScheduleCommand {
    ApplyTimerCommand { program: Program },
    ApplyDelayCommand { delay: draft::Delay },
    ToggleCommand { channel: usize, enabled: bool },
}

crate::instrument_view!(SupplySchedule, Input, ScheduleCommand, schedule);

fn schedule(input: &Input, send: Callback<ScheduleCommand>) -> Element {
    let mut draft = use_signal(|| Draft::new(input));
    let (view, program) = draft.read().snapshot(input);
    let channel = input.selected + 1;
    let enabled = !view.active;
    let delay = view.delay;
    let edit = use_callback(move |command| match command {
        Command::ToggleCommand => send.call(ScheduleCommand::ToggleCommand { channel, enabled }),
        Command::ApplyCommand => send.call(if delay {
            ScheduleCommand::ApplyDelayCommand {
                delay: program.clone().into(),
            }
        } else {
            ScheduleCommand::ApplyTimerCommand {
                program: program.clone(),
            }
        }),
        change => draft.write().edit(change),
    });
    render(&view, edit)
}

fn render(view: &Snapshot, send: Callback<Command>) -> Element {
    let delay = view.delay;
    let active = view.active;
    let invalid = !view.error.is_empty();
    let continuous = view.continuous;
    let apply = if delay {
        "Apply delay"
    } else {
        "Apply program"
    };
    let toggle = match (delay, active) {
        (true, true) => "Stop delayer",
        (true, false) => "Enable delayer",
        (false, true) => "Stop timer",
        (false, false) => "Enable timer",
    };
    let class = if delay {
        "supply-timer supply-delay"
    } else {
        "supply-timer"
    };
    rsx! {
        div { class,
            fieldset { disabled: view.disabled || active,
                div { class: "timer-parameters",
                    label { "Groups"
                        input { r#type: "number", min: 1, max: 2048, value: "{view.count}",
                            oninput: move |e| send.call(Command::ResizeCommand { value: e.value() }) }
                    }
                    label { "Cycles"
                        input { r#type: "number", min: 1, max: 99999, disabled: continuous, value: "{view.cycles}",
                            oninput: move |e| send.call(Command::CyclesCommand { value: e.value() }) }
                    }
                    label {
                        input { r#type: "checkbox", checked: continuous,
                            onchange: move |e| send.call(Command::ContinuousCommand { enabled: e.checked() }) }
                        "Continuous"
                    }
                    label { "End state"
                        select { value: "{view.end}", disabled: !delay && continuous,
                            onchange: move |e| send.call(Command::EndCommand { value: e.value() }),
                            option { value: "off", "Output off" }
                            if delay { option { value: "on", "Output on" } }
                            option { value: "last", "Last state" }
                        }
                    }
                }
                if delay { {condition(view,send)} }
                if invalid { span { role: "alert", "{view.error}" } } else { {preview(view)} }
                if delay {
                    div { class: "power-keys",
                        span { "Alternate states" }
                        for (enabled,label) in [(false,"Off → On"),(true,"On → Off")] {
                            button { class: "vi-key", r#type: "button", onclick: move |_| send.call(Command::AlternateCommand { enabled }), "{label}" }
                        }
                    }
                }
                div { class: "timer-row",
                    span { "No." }
                    if delay { span { "Output" } span { "Delay (s)" } }
                    else { span { "Voltage (V)" } span { "Limit (A)" } span { "Duration (s)" } }
                }
                for (i, row) in view.page.iter().enumerate() { {group(view,send,i,row)} }
            }
            if view.total > view.page_size { {pages(view,send)} }
            div { class: "power-keys",
                button { class: "vi-key", r#type: "button", disabled: view.disabled || active || invalid || !view.dirty,
                    onclick: move |_| send.call(Command::ApplyCommand), "{apply}" }
                button { class: "vi-key", r#type: "button", aria_pressed: "{active}",
                    disabled: view.disabled || (!active && (invalid || view.dirty || view.blocked)),
                    onclick: move |_| send.call(Command::ToggleCommand),
                    span { class: "vi-lamp", aria_hidden: "true" }
                    "{toggle}"
                }
            }
            small { "{view.status}" }
        }
    }
}

fn condition(view: &Snapshot, send: Callback<Command>) -> Element {
    rsx! {
        div { class: "delay-condition",
            label { "Stop condition"
                select { value: view.condition.as_deref().unwrap_or_default(),
                    onchange: move |e| send.call(Command::ConditionCommand { value: e.value() }),
                    option { value: "", "None" }
                    for title in ["Voltage","Current","Power"] {
                        for comparison in ["below","above"] {
                            option { value: "{title.to_lowercase()}-{comparison}", "{title} {comparison}" }
                        }
                    }
                }
            }
            if let Some(unit) = &view.unit {
                label { "Stop value ({unit})"
                    input { r#type: "number", min: 0, step: "any", max: view.limit, value: view.value.as_deref().unwrap_or_default(),
                        oninput: move |e| send.call(Command::ThresholdCommand { value: e.value() }) }
                }
            }
        }
    }
}

fn group(view: &Snapshot, send: Callback<Command>, i: usize, row: &Group) -> Element {
    let index = view.offset + i;
    let current = view.current.and_then(|n| usize::try_from(n).ok()) == Some(i);
    let edit = move |field, value| {
        send.call(Command::EditGroupCommand {
            index,
            field,
            value,
        });
    };
    let time = if view.delay { "delay" } else { "duration" };
    rsx! {
        div { class: "timer-row", key: "{index}", "data-current": "{current}",
            b { "{index}" }
            if let Some(enabled) = row.enabled {
                select { aria_label: "Group {index} output", value: if enabled { "on" } else { "off" },
                    onchange: move |e| edit(Field::Enabled,e.value()),
                    option { value: "off", "Off" } option { value: "on", "On" }
                }
            } else {
                for (field,title,max,value) in [
                    (Field::Volts,"voltage",view.limit,&row.volts),
                    (Field::CurrentLimit,"current limit",3.0,&row.current_limit),
                ] {
                    input { r#type: "number", step: "any", min: 0, max, aria_label: "Group {index} {title}",
                        value: value.as_deref().unwrap_or_default(), oninput: move |e| edit(field,e.value()) }
                }
            }
            input { r#type: "number", step: "any", min: "1e-12", max: view.clock_seconds, aria_label: "Group {index} {time}",
                value: "{row.seconds}", oninput: move |e| edit(Field::Seconds,e.value()) }
        }
    }
}

fn pages(view: &Snapshot, send: Callback<Command>) -> Element {
    let start = view.offset;
    let size = view.page_size;
    let total = view.total;
    let end = start + view.page.len();
    let go = move |offset| send.call(Command::PageCommand { offset });
    rsx! {
        div { class: "power-keys",
            button { class: "vi-key", r#type: "button", disabled: start == 0,
                onclick: move |_| go(start.saturating_sub(size)), "Previous" }
            if view.delay {
                select { aria_label: "Delay page", value: "{start}",
                    onchange: move |e| if let Ok(offset) = e.value().parse() { go(offset); },
                    for offset in (0..total).step_by(size) {
                        option { value: "{offset}", "{offset}–{(offset + size).min(total)-1}" }
                    }
                }
            } else { span { "{start}–{end-1} of {total}" } }
            button { class: "vi-key", r#type: "button", disabled: end >= total,
                onclick: move |_| go(start + size), "Next" }
        }
    }
}

fn preview(view: &Snapshot) -> Element {
    let parse = |v: &str| v.parse::<f64>().unwrap_or_default();
    let seconds: f64 = view.page.iter().map(|g| parse(&g.seconds)).sum();
    let mut left = 0.0;
    let width = if view.delay { 400.0 } else { 448.0 };
    let edges: Vec<_> = view
        .page
        .iter()
        .map(|g| {
            let start = left;
            left += width * parse(&g.seconds) / seconds;
            (start, left - start, left)
        })
        .collect();
    let highlight = view.current.and_then(|n| usize::try_from(n).ok());
    let path = |values: Vec<f64>| {
        let maximum = values
            .iter()
            .copied()
            .reduce(f64::max)
            .filter(|v| *v > 0.0)
            .unwrap_or(1.0);
        edges
            .iter()
            .zip(values)
            .enumerate()
            .map(|(i, ((_, _, right), v))| {
                let code = if i == 0 { "M0 " } else { "V" };
                let y = if view.delay {
                    v
                } else {
                    (v / maximum).mul_add(-82.0, 91.0)
                };
                format!("{code}{y}H{right}")
            })
            .collect::<Vec<_>>()
            .join(" ")
    };
    if view.delay {
        let trace = path(
            view.page
                .iter()
                .map(|g| if g.enabled == Some(true) { 12.0 } else { 84.0 })
                .collect(),
        );
        return rsx! {
            div { class: "timer-preview",
                div { span { "Output state" } b { "Page · {view.duration}" } }
                svg { view_box: "0 0 442 96", role: "img", "aria-label": "Delayer output state versus time",
                    text { x: 6, y: 16, "On" } text { x: 6, y: 88, "Off" }
                    g { transform: "translate(36 0)",
                        for (i,(x,w,_)) in edges.iter().enumerate() {
                            g {
                                rect { x: "{x}", y: "0", height: "96", width: "{w}",
                                    fill: if highlight == Some(i) { "#76dbff33" } else if view.page[i].enabled == Some(true) { "#ffda6412" } else { "none" } }
                                line { x1: "{x}", x2: "{x}", y1: 0, y2: 96, stroke: "#516578" }
                                if *w >= 38.0 { text { x: "{x+w/2.0}", y: 52, text_anchor: "middle", "{view.offset+i}" } }
                            }
                        }
                        path { d: trace, fill: "none", stroke: "#ffda64", stroke_width: "2.5" }
                    }
                }
            }
        };
    }
    let volts = view.volts.as_deref().unwrap_or_default();
    let amps = view.amperes.as_deref().unwrap_or_default();
    let voltage = path(
        view.page
            .iter()
            .filter_map(|g| g.volts.as_deref().map(parse))
            .collect(),
    );
    let current = path(
        view.page
            .iter()
            .filter_map(|g| g.current_limit.as_deref().map(parse))
            .collect(),
    );
    rsx! {
        div { class: "timer-preview",
            div { span { "V · {volts}" } b { "Page · {view.duration}" } span { "A · {amps}" } }
            svg { view_box: "0 0 448 100", preserve_aspect_ratio: "none", role: "img", "aria-label": "Timer voltage and current limit versus time",
                if let Some((x,w,_)) = highlight.and_then(|i| edges.get(i)) {
                    rect { x: "{x}", width: "{w}", height: 100, fill: "#ffffff1c" }
                }
                for (x,_,_) in &edges { line { x1: "{x}", x2: "{x}", y1: 0, y2: 100, stroke: "#516578" } }
                path { d: voltage, fill: "none", stroke: "#ffda64", stroke_width: "2.5" }
                path { d: current, fill: "none", stroke: "#76dbff", stroke_width: 2, stroke_dasharray: "5 3" }
            }
        }
    }
}
