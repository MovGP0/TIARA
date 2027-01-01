use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
enum Tab {
    Setpoints,
    Timer,
    Delayer,
    Monitor,
    Recorder,
    Trigger,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Mode {
    Independent,
    Synchronous,
}

#[derive(Serialize, Deserialize, Clone, Copy)]
struct Tracking {
    channels: [bool; 2],
    mode: Mode,
    output: bool,
}

#[derive(Deserialize)]
struct Cursor {
    cycle: u64,
    group: Option<usize>,
}

impl Cursor {
    fn label(&self, waiting: &str) -> String {
        self.group.map_or_else(
            || waiting.to_string(),
            |group| format!("Cycle {} · Group {group}", self.cycle),
        )
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    selected: usize,
    tracking: Tracking,
    disabled: bool,
    track_locked: bool,
    next: Option<String>,
    timer: Option<Cursor>,
    delay: Option<Cursor>,
}

#[derive(Serialize, Clone, Copy)]
#[serde(tag = "type")]
enum Command {
    SetTrackingCommand { tracking: Tracking },
}

crate::instrument_view!(SupplySetup, Snapshot, Command, render);

fn render(view: &Snapshot, send: Callback<Command>) -> Element {
    let mut selected_tab = use_signal(|| Tab::Setpoints);
    let channel = view.selected + 1;
    let maximum = if channel == 3 { 5 } else { 30 };
    rsx! {
        div { class: "power-keys",
            for tab in [Tab::Setpoints, Tab::Timer, Tab::Delayer, Tab::Monitor, Tab::Recorder, Tab::Trigger] {
                button { class: "vi-key", r#type: "button", aria_pressed: "{selected_tab() == tab}",
                    onclick: move |_| selected_tab.set(tab),
                    span { class: "vi-lamp", aria_hidden: "true" }
                    "{tab:?}"
                }
            }
            if let Some(delay) = &view.delay {
                strong { class: "supply-state", {delay.label("Delayer armed")} }
            }
            if let Some(timer) = &view.timer {
                strong { class: "supply-state", {timer.label("Armed · waiting for output")} }
            }
            if let Some(next) = &view.next { strong { class: "supply-state", "Next change · {next}" } }
        }
        if selected_tab() == Tab::Setpoints {
            if channel < 3 { {track(view.tracking, view.track_locked, send)} }
            fieldset { disabled: view.disabled,
                span { class: "vi-trace", "data-channel": "ch{channel}", "CH{channel} · {maximum} V / 3 A" }
                div { class: "power-fields",
                    div { "data-rsx-slot": "voltage" }
                    div { "data-rsx-slot": "current" }
                }
                div { "data-rsx-slot": "ovp" }
                div { "data-rsx-slot": "ocp" }
            }
        } else {
            for tab in [selected_tab()] {
                div {key:"{tab:?}","data-rsx-slot":"{tab:?}"}
            }
        }
    }
}

fn track(tracking: Tracking, locked: bool, send: Callback<Command>) -> Element {
    let Tracking {
        channels,
        output,
        mode,
    } = tracking;
    let link = match channels {
        [true, true] => "CH1 ↔ CH2",
        [false, false] => "Unlinked",
        [true, false] => "CH1 → CH2",
        [false, true] => "CH2 → CH1",
    };
    let function = if output {
        "Voltage and output switching"
    } else {
        "Voltage only"
    };
    let update = move |tracking| send.call(Command::SetTrackingCommand { tracking });
    let synchronous = mode == Mode::Synchronous;
    rsx! {
        fieldset { class: "supply-track", disabled: locked,
            div { class: "power-keys",
                select { aria_label: "Tracking mode", value: if synchronous { "synchronous" } else { "independent" },
                    onchange: move |event| {
                        let sync = event.value() == "synchronous";
                        update(Tracking {
                            mode: if sync { Mode::Synchronous } else { Mode::Independent },
                            channels: if sync && channels.contains(&true) { [true, true] } else { channels }, output
                        });
                    },
                    option { value: "independent", "Independent" }
                    option { value: "synchronous", "Synchronous" }
                }
                for (i, active) in channels.into_iter().enumerate() {
                    button { class: "vi-key", r#type: "button", aria_pressed: "{active}",
                        onclick: move |_| {
                            let mut pair = channels;
                            pair[i] = !active;
                            if synchronous { pair[1-i] = !active; }
                            update(Tracking { channels: pair, ..tracking });
                        },
                        span { class: "vi-lamp", aria_hidden: "true" }
                        "Track CH{i+1}"
                    }
                }
                button { class: "vi-key", r#type: "button", aria_pressed: "{output}",
                    onclick: move |_| update(Tracking { output: !output, ..tracking }),
                    span { class: "vi-lamp", aria_hidden: "true" }
                    "Track on/off"
                }
            }
            small { "{link} · {function} · Current limits stay separate" }
        }
    }
}
