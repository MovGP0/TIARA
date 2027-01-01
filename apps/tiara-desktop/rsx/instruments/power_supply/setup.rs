use crate::instruments::{
    controls::inputs::{Dial, DialCommand, RotaryDial, Scale},
    power::{Tick, interval},
    power_panel::Protection,
};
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

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
enum Mode {
    #[default]
    Independent,
    Synchronous,
}

#[derive(Serialize, Deserialize, Clone, Copy, Default)]
pub(super) struct Tracking {
    channels: [bool; 2],
    mode: Mode,
    pub(super) output: bool,
}

impl Tracking {
    pub(super) const fn linked(self, index: usize) -> bool {
        index < 2 && (self.channels[0] || self.channels[1])
    }

    pub(super) const fn follows(self, index: usize) -> bool {
        index < 2 && self.channels[1 - index] && !self.channels[index]
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Cursor {
    enabled: bool,
    next_ps: Option<Tick>,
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

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Channel {
    volts: f64,
    current_limit: f64,
    ovp_volts: Option<f64>,
    ocp_amperes: Option<f64>,
}

#[derive(Deserialize)]
struct Snapshot {
    id: String,
    selected: usize,
    channels: [Channel; 3],
    applied: Option<[Channel; 3]>,
    #[serde(default)]
    tracking: Tracking,
    offline: bool,
    timers: Option<Vec<Cursor>>,
    delayers: Option<Vec<Cursor>>,
}

fn active(list: Option<&[Cursor]>, selected: usize) -> Option<&Cursor> {
    list?.get(selected).filter(|c| c.enabled)
}

#[derive(Serialize, Clone, Copy)]
#[serde(tag = "type")]
enum Command {
    SetTrackingCommand {
        tracking: Tracking,
        channels: [Channel; 3],
    },
    SetChannelsCommand {
        channels: [Channel; 3],
    },
}

#[derive(Clone, Copy)]
struct Settings {
    selected: usize,
    tracking: Tracking,
    channels: [Channel; 3],
    send: Callback<Command>,
}

impl Settings {
    fn track(mut self, tracking: Tracking) {
        if tracking.channels.contains(&true) {
            let [left, right] = tracking.channels;
            let source = if left == right {
                self.selected
            } else {
                usize::from(right)
            };
            let volts = self.channels[source].volts;
            self.channels[0].volts = volts;
            self.channels[1].volts = volts;
        }
        self.send.call(Command::SetTrackingCommand {
            tracking,
            channels: self.channels,
        });
    }

    fn change(mut self, edit: impl FnOnce(&mut Channel)) {
        edit(&mut self.channels[self.selected]);
        self.send.call(Command::SetChannelsCommand {
            channels: self.channels,
        });
    }

    fn voltage(mut self, volts: f64) {
        if self.tracking.linked(self.selected) {
            self.channels[1 - self.selected].volts = volts;
        }
        self.change(|c| c.volts = volts);
    }
}

crate::instrument_view!(SupplySetup, Snapshot, Command, render);

fn render(view: &Snapshot, send: Callback<Command>) -> Element {
    let mut selected_tab = use_signal(|| Tab::Setpoints);
    let channel = view.selected + 1;
    let maximum = if channel == 3 { 5 } else { 30 };
    let timer = active(view.timers.as_deref(), view.selected);
    let delay = active(view.delayers.as_deref(), view.selected);
    let next = delay
        .or(timer)
        .and_then(|c| c.next_ps)
        .map(|t| interval(t.ps()));
    let disabled = view.offline || timer.is_some() || delay.is_some();
    let track_locked = view.offline
        || [view.timers.as_deref(), view.delayers.as_deref()]
            .into_iter()
            .flatten()
            .any(|v| v.iter().take(2).any(|c| c.enabled));
    let settings = Settings {
        selected: view.selected,
        tracking: view.tracking,
        channels: view.channels,
        send,
    };
    rsx! {
        div { class: "power-keys",
            for tab in [Tab::Setpoints, Tab::Timer, Tab::Delayer, Tab::Monitor, Tab::Recorder, Tab::Trigger] {
                button { class: "vi-key", r#type: "button", aria_pressed: "{selected_tab() == tab}",
                    onclick: move |_| selected_tab.set(tab),
                    span { class: "vi-lamp", aria_hidden: "true" }
                    "{tab:?}"
                }
            }
            if let Some(delay) = delay {
                strong { class: "supply-state", {delay.label("Delayer armed")} }
            }
            if let Some(timer) = timer {
                strong { class: "supply-state", {timer.label("Armed · waiting for output")} }
            }
            if let Some(next) = next { strong { class: "supply-state", "Next change · {next}" } }
        }
        if selected_tab() == Tab::Setpoints {
            if channel < 3 { {track(settings, track_locked)} }
            fieldset { disabled,
                span { class: "vi-trace", "data-channel": "ch{channel}", "CH{channel} · {maximum} V / 3 A" }
                {setpoints(view, settings, disabled, timer.is_some())}
            }
        } else {
            for tab in [selected_tab()] {
                div {key:"{tab:?}","data-rsx-slot":"{tab:?}"}
            }
        }
    }
}

fn setpoints(view: &Snapshot, settings: Settings, disabled: bool, running: bool) -> Element {
    let index = view.selected;
    let paired =
        |list: Option<&[Cursor]>| view.tracking.linked(index) && active(list, 1 - index).is_some();
    let paired_timer = paired(view.timers.as_deref());
    let channel = if running || paired_timer {
        view.applied.as_ref().unwrap_or(&view.channels)[index]
    } else {
        view.channels[index]
    };
    let voltage_locked = disabled
        || view.tracking.follows(index)
        || paired_timer
        || paired(view.delayers.as_deref());
    let dial = |label: &str, unit: &str, value, max, fine, locked| Dial {
        id: format!("{}-{unit}", view.id),
        label: label.into(),
        unit: unit.into(),
        disabled: locked,
        linked: false,
        scale: Scale {
            value,
            min: 0.0,
            max,
            coarse: 0.1,
            fine,
            logarithmic: false,
        },
    };
    let rating = if index == 2 { 5.0 } else { 30.0 };
    let voltage = dial("Voltage", "V", channel.volts, rating, 0.01, voltage_locked);
    let current = dial(
        "Current limit",
        "A",
        channel.current_limit,
        3.0,
        0.001,
        disabled,
    );
    rsx! {
        div {
            class: "power-fields",
            RotaryDial {
                view: voltage,
                send: move |command:DialCommand| {
                    if command.value.to_bits() != channel.volts.to_bits() {
                        settings.voltage(command.value);
                    }
                },
            }
            RotaryDial {
                view: current,
                send: move |command:DialCommand| {
                    if command.value.to_bits() != channel.current_limit.to_bits() {
                        settings.change(|c| c.current_limit = command.value);
                    }
                },
            }
        }
        Protection {
            id:format!("{}-ovp",view.id),
            label:"OVP",
            unit:"V",
            value:channel.ovp_volts,
            min:0.01,
            max:if index == 2 {5.5} else {33.0},
            disabled,
            change:move |value|settings.change(|c|c.ovp_volts = value),
        }
        Protection {
            id:format!("{}-ocp",view.id),
            label:"OCP",
            unit:"A",
            value:channel.ocp_amperes,
            min:0.001,
            max:3.3,
            disabled,
            change:move |value|settings.change(|c|c.ocp_amperes = value),
        }
    }
}

fn track(settings: Settings, locked: bool) -> Element {
    let tracking = settings.tracking;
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
    let update = move |tracking| settings.track(tracking);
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
