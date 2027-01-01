//! Shared DC bench clock, protection and quantity editors.
#![allow(
    clippy::enum_variant_names,
    reason = "Explicit Command suffixes identify messages across the bridge"
)]
use super::controls::{input_element, key, slot};
use super::units::{editable, parse};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct Protection {
    label: String,
    enabled: bool,
}
#[derive(Deserialize)]
struct Notice {
    message: String,
    retry: bool,
}
#[derive(Deserialize)]
struct Field {
    label: String,
    compact: bool,
    value: f64,
    min: f64,
    max: f64,
    unit: String,
}
#[derive(Deserialize)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Paused state, clock limit, validity and pending requests are independent"
)]
struct Clock {
    busy: bool,
    complete: bool,
    seconds: String,
    paused: bool,
    time: Option<String>,
    valid: bool,
}

#[derive(Serialize, Clone)]
#[serde(tag = "type")]
enum Command {
    ProtectionCommand,
    RetryCommand,
    EditCommand { value: String },
    CommitCommand { value: f64 },
    PauseCommand,
    AdvanceCommand,
}
crate::instrument_view!(PowerProtection, Protection, Command, protection);
crate::instrument_view!(PowerNotice, Notice, Command, notice);
crate::instrument_view!(LoadField, Field, Command, field);
crate::instrument_view!(BenchClock, Clock, Command, clock);

fn protection(view: &Protection, send: Callback<Command>) -> Element {
    rsx! {
        div {class:"power-threshold",
            {key(&view.label,Some(view.enabled),false,send,Command::ProtectionCommand)}
            if view.enabled {{slot("dial")}}
        }
    }
}
fn notice(view: &Notice, send: Callback<Command>) -> Element {
    rsx! {
        span {role:"alert","{view.message}"}
        if view.retry {{key("Retry",None,false,send,Command::RetryCommand)}}
    }
}
impl Field {
    fn display(&self, value: f64) -> String {
        if self.unit == "mAh" {
            format!("{} mAh", editable(value, ""))
        } else {
            editable(value, &self.unit)
        }
    }
    fn check(&self, text: Option<&str>) -> Option<f64> {
        let value = match text {
            Some(text) => parse(text, &self.unit)?,
            None => self.value,
        };
        ((self.min..=self.max).contains(&value) && (!self.unit.is_empty() || value.fract() == 0.0))
            .then_some(value)
    }
}
fn field(view: &Field, send: Callback<Command>) -> Element {
    let mut draft = use_signal(|| None::<String>);
    let text = draft();
    let number = view.check(text.as_deref());
    let displayed = text.unwrap_or_else(|| view.display(view.value));
    let value = view.value;
    let commit = move || {
        if let Some(next) = number
            && draft.peek().is_some()
        {
            draft.set(None);
            if next.to_bits() != value.to_bits() {
                send.call(Command::CommitCommand { value: next });
            }
        }
    };
    let mut blur = commit;
    let mut enter = commit;
    rsx! {
        label{
            span {class:view.compact.then_some("vi-sr"),"{view.label}"}
            input {r#type:"text",spellcheck:"false",aria_invalid:"{number.is_none()}",aria_label:"{view.label}",value:displayed,
                oninput:move|e|draft.set(Some(e.value())),
                onfocus:move|e|if let Some(input)=input_element(&e){input.select();},
                onblur:move |_|blur(),
                onkeydown:move |e|{
                    match e.key(){Key::Escape=>draft.set(None),Key::Enter=>enter(),_=>return}
                    e.prevent_default();
                    e.stop_propagation();
                }
            }
            if number.is_none(){small {role:"alert","Enter {view.display(view.min)} to {view.display(view.max)}" if view.unit.is_empty() {" (integer)"} "."}}
        }
    }
}

#[component]
pub(super) fn TimeRange(value: f64, change: Callback<f64>) -> Element {
    let send = use_callback(move |command| {
        if let Command::CommitCommand { value } = command {
            change.call(value);
        }
    });
    field(
        &Field {
            label: "Time range".into(),
            compact: false,
            value,
            min: 8.0,
            max: 288_000.0,
            unit: "s".into(),
        },
        send,
    )
}

/// Picoseconds arrive as decimal strings above the JavaScript safe integer range.
#[derive(Clone, Copy, Deserialize)]
#[serde(untagged)]
pub(super) enum Tick {
    Numeric(u64),
    Decimal(#[serde(deserialize_with = "decimal_tick")] u64),
}
fn decimal_tick<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<u64, D::Error> {
    String::deserialize(deserializer)?
        .parse()
        .map_err(serde::de::Error::custom)
}
impl Tick {
    pub(super) const fn ps(self) -> u64 {
        match self {
            Self::Numeric(value) | Self::Decimal(value) => value,
        }
    }
    pub(super) fn seconds(self) -> String {
        decimal(self.ps(), 12)
    }
}

fn decimal(value: u64, places: usize) -> String {
    let digits = format!("{value:0width$}", width = places + 1);
    let (whole, part) = digits.split_at(digits.len() - places);
    let part = part.trim_end_matches('0');
    if part.is_empty() {
        whole.to_owned()
    } else {
        format!("{whole}.{part}")
    }
}
pub(super) fn interval(ps: u64) -> String {
    let (places, unit) = match ps {
        0 | 1_000_000_000_000..=u64::MAX => (12, "s"),
        1_000_000_000.. => (9, "ms"),
        1_000_000.. => (6, "µs"),
        1_000.. => (3, "ns"),
        _ => (0, "ps"),
    };
    format!("{} {unit}", decimal(ps, places))
}
fn clock(view: &Clock, send: Callback<Command>) -> Element {
    let valid = view.valid;
    rsx! {
        section {class:"power-clock",aria_label:"DC bench clock",
            div {class:"power-keys",
                span {"Simulation time " b {if let Some(time)=&view.time {"{time} s"}else{"—"}}}
                if view.complete {b {"Clock limit reached"}}
                else {{key(if view.paused {"Resume clock"}else{"Pause clock"},None,view.busy,send,Command::PauseCommand)}}
            }
            if view.paused && !view.complete {
                div {class:"power-keys",
                    label {"Advance by (s)"
                        input {r#type:"text",inputmode:"decimal",spellcheck:"false",aria_invalid:"{!valid}",value:"{view.seconds}",
                            oninput:move |e|send.call(Command::EditCommand{value:e.value()}),
                            onkeydown:move |e|if e.key()==Key::Enter && valid {
                                e.prevent_default();
                                e.stop_propagation();
                                send.call(Command::AdvanceCommand);
                            }
                        }
                    }
                    {key("Advance",None,view.busy || !valid,send,Command::AdvanceCommand)}
                }
                if !valid {small {role:"alert","Enter 1 ps to 1000000 s in whole picoseconds, e.g. 0.000000000001 or 288000."}}
                else {
                    small {"All DC instruments share this clock. " if view.time.is_none() {"The first step samples at zero. "}
                        "Each advance stops at the next scheduled event or dynamic sample if it occurs sooner."}
                }
            }
        }
    }
}
