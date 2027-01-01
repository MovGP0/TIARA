use super::{
    choice,
    controls::{Mode, Shape},
    entry::{Field, Numeric, ValueCommand},
    slot,
    timing::{BurstKind, Sweep},
};
use crate::instruments::units::quantity;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct Snapshot {
    region: String,
    selected: Option<u8>,
    legacy: bool,
    output: Output,
    panel: Option<Panel>,
    wave: Carrier,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Panel {
    enabled: [bool; 2],
    sync_available: Option<[bool; 2]>,
    sync_connected: Option<[bool; 2]>,
    sync_delay_allowed: Option<[bool; 2]>,
    outputs: Option<[Output; 2]>,
    counter: Option<CounterState>,
}
#[derive(Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum CounterState {
    Off,
    Run,
    Single,
    Stop,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Output {
    enabled: bool,
    inverted: bool,
    delay_seconds: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Carrier {
    mode: Mode,
    shape: Shape,
    frequency_hz: f64,
    sample_rate_hz: Option<f64>,
    samples: u32,
    burst: Option<BurstKind>,
    sweep: Sweep,
}

#[derive(Clone, Copy, PartialEq)]
enum Status {
    Disconnected,
    Unavailable,
    Off,
    Driving,
    Low,
}
impl Status {
    const fn label(self) -> &'static str {
        match self {
            Self::Disconnected => "Disconnected",
            Self::Unavailable => "Unavailable",
            Self::Off => "Output off",
            Self::Driving => "Driving",
            Self::Low => "Logic low",
        }
    }
}

impl Carrier {
    fn period(&self) -> f64 {
        match (self.shape, self.sample_rate_hz) {
            (Shape::Arbitrary, Some(rate)) => f64::from(self.samples) / rate,
            _ => self.frequency_hz.recip(),
        }
    }
    const fn unavailable(&self, counter: bool) -> &'static str {
        if counter {
            return "Turn the counter off to use CH2 sync. Stop keeps the counter enabled.";
        }
        if matches!(self.shape, Shape::Dc | Shape::Noise) {
            return "DC and noise have no sync signal.";
        }
        match (self.mode, self.burst) {
            (Mode::Modulation, _) => "External modulation uses the sync connector as an input.",
            (Mode::Burst, Some(BurstKind::Gated)) => {
                "Gated burst uses the sync connector as an input."
            }
            _ => "External triggering uses the sync connector as an input.",
        }
    }
    fn timing(&self, output: &Output) -> String {
        if !output.enabled {
            return "Disabled sync holds the line low when the output is on.".into();
        }
        match self.mode {
            Mode::Modulation => "Sync follows the internal modulation rate.".into(),
            Mode::Sweep => {
                let edge = if output.inverted { "Rising" } else { "Falling" };
                format!("{} {edge} edge.", self.sweep.hint())
            }
            Mode::Burst if self.burst != Some(BurstKind::Infinite) => {
                "Sync marks the active burst.".into()
            }
            _ if matches!(self.shape, Shape::Square | Shape::Pulse)
                && self.frequency_hz > 100e3
                && output.delay_seconds == 0.0 =>
            {
                "Sync follows the carrier duty cycle.".into()
            }
            _ => "Sync has a 50% duty cycle.".into(),
        }
    }
}

impl Snapshot {
    fn status(&self, index: usize) -> Status {
        let Some(p) = self.panel.as_ref().filter(|_| !self.legacy) else {
            return Status::Disconnected;
        };
        if !p.sync_available.is_some_and(|flags| flags[index]) {
            Status::Unavailable
        } else if !p.sync_connected.is_some_and(|flags| flags[index]) {
            Status::Disconnected
        } else if !p.enabled[index] {
            Status::Off
        } else if p
            .outputs
            .as_ref()
            .is_none_or(|outputs| outputs[index].enabled)
        {
            Status::Driving
        } else {
            Status::Low
        }
    }
    fn hint(&self, channel: u8, status: Status, delay: bool) -> String {
        let Some(panel) = self.panel.as_ref().filter(|_| !self.legacy) else {
            return String::new();
        };
        let mut hint = match status {
            Status::Unavailable => {
                let counter = channel == 2
                    && panel
                        .counter
                        .as_ref()
                        .is_some_and(|s| *s != CounterState::Off);
                return self.wave.unavailable(counter).into();
            }
            Status::Disconnected => {
                format!("Connect both SY{channel} terminals to distinct nodes. ")
            }
            Status::Off => format!("Turn on Output {channel} to drive this pair. "),
            _ => String::new(),
        };
        hint.push_str(&self.wave.timing(&self.output));
        if delay {
            hint.push_str(" Maximum delay ");
            hint.push_str(&quantity(self.wave.period(), "s", 7));
            hint.push('.');
        } else {
            hint.push_str(" Delay requires Continuous mode.");
        }
        hint
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
enum SyncCommand {
    Select(u8),
    Patch(SyncPatch),
    Reapply(SyncPatch),
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
enum SyncPatch {
    Enabled(bool),
    Inverted(bool),
    DelaySeconds(f64),
}

crate::instrument_view!(WaveformSync, Snapshot, SyncCommand, render);

fn settings(v: &Snapshot, channel: u8, send: Callback<SyncCommand>) -> Element {
    let index = usize::from(channel - 1);
    let status = v.status(index);
    let panel = v.panel.as_ref();
    let available = !v.legacy && panel.is_some() && status != Status::Unavailable;
    let delay = available
        && panel
            .and_then(|p| p.sync_delay_allowed)
            .is_some_and(|flags| flags[index]);
    let hint = v.hint(channel, status, delay);
    let polarity = if v.output.inverted {
        "invert"
    } else {
        "normal"
    };
    let period = v.wave.period();
    let limit = if delay { period } else { 0.0 };
    let field = Field {
        id: format!("{}-{channel}-{limit}-delay", v.region),
        label: format!("CH{channel} sync delay"),
        unit: "s".into(),
        value: Some(v.output.delay_seconds),
        min: 0.0,
        max: period,
        disabled: !delay,
        compact: false,
        pulse_period: None,
    };
    rsx! {
        div {
            class: "gen-sync-body",
            if v.legacy {
                small {

                    "This generator has no sync terminals. Place a new generator for SY1 and SY2."
                }
            } else {
                div {
                    class: "gen-two",
                    {slot("leads")}
                }
            }
            fieldset {
                class: "gen-sync-fields gen-compact",
                disabled: !available,
                label {

                    input {
                        r#type: "checkbox",
                        checked: v.output.enabled,
                        onchange: move |event| send.call(SyncCommand::Patch(SyncPatch::Enabled(event.checked()))),
                    }
                    "Enable CH{channel} sync"
                }
                {
                    choice(
                        &format!("CH{channel} sync polarity"),
                        polarity,
                        &[("normal", "Normal"), ("invert", "Invert")],
                        false,
                        send,
                        |s| SyncCommand::Patch(SyncPatch::Inverted(s == "invert")),
                    )
                }
                Numeric {

                    field,
                    send: move |cmd: ValueCommand| {
                        let patch = SyncPatch::DelaySeconds(cmd.value);
                        send.call(
                            if cmd.unchanged {
                                SyncCommand::Reapply(patch)
                            } else {
                                SyncCommand::Patch(patch)
                            },
                        );
                    },
                }
            }
            if !hint.is_empty() {
                small {

                    "{hint}"
                }
            }
        }
    }
}

fn render(v: &Snapshot, send: Callback<SyncCommand>) -> Element {
    rsx! {
        section {
            class: "gen-sync",
            aria_label: "Sync outputs",
            div {
                class: "gen-sync-head",
                for channel in [1_u8, 2] {
                    div {

                        button {
                            r#type: "button",
                            class: "vi-key",
                            "data-channel": "ch{channel}",
                            aria_expanded: (v.selected == Some(channel)).to_string(),
                            aria_controls: "{v.region}",
                            aria_describedby: "{v.region}{channel}",
                            onclick: move |_| send.call(SyncCommand::Select(channel)),
                            span {
                                aria_hidden: "true",
                                if v.selected == Some(channel) {
                                    "▾"
                                } else {
                                    "▸"
                                }
                            }
                            " CH{channel} sync"
                        }
                        output {
                            id: "{v.region}{channel}",
                            aria_label: "CH{channel} sync state",
                            "data-active": (v.status(usize::from(channel - 1)) == Status::Driving).to_string(),
                            {v.status(usize::from(channel - 1)).label()}
                        }
                    }
                }
            }
            div {
                id: "{v.region}",
                hidden: v.selected.is_none(),
                if let Some(channel @ 1..=2) = v.selected {
                    {settings(v, channel, send)}
                }
            }
        }
    }
}
