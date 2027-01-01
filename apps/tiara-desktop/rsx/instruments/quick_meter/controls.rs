use super::{Measurement, Mode, Statistics};
use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
pub enum MeterCommand {
    Dc,
    AcRms,
    TotalRms,
    Frequency,
    Ideal,
    Realistic,
    Hold,
    Resume,
    Cycle,
    Clear,
    Retry,
}

#[derive(Deserialize)]
#[serde(tag = "state", rename_all = "camelCase")]
enum Reading {
    Error { message: String },
    Sample { meter: Option<Meter> },
}

#[derive(Deserialize)]
struct Meter {
    reading: Measurement,
    #[serde(default)]
    held: bool,
    statistics: Option<Statistics>,
}

#[derive(Deserialize)]
pub struct Snapshot {
    pub mode: Mode,

    pub ideal: bool,
    pub saving: bool,
    reading: Reading,
    error: String,
}

pub fn screen(
    view: &Snapshot,
    coupling: &str,
    unit: &str,
    command: Callback<MeterCommand>,
) -> Element {
    let meter = match &view.reading {
        Reading::Error { message } => {
            return rsx! {
                div { class: "vi-status", role: "status", "data-state": "error", strong { "error" } span { "{message}" } }
                Key { label: "Retry", action: MeterCommand::Retry, command }
            };
        }
        Reading::Sample {
            meter:
                Some(Meter {
                    reading: Measurement::Open,
                    ..
                }),
        } => {
            return rsx! {
                div { class: "vi-status", role: "status", "data-state": "disconnected",
                    strong { "disconnected" } span { "Open terminals." } }
            };
        }
        Reading::Sample { meter } => meter.as_ref(),
    };
    let sample = meter.and_then(|m| m.reading.value());
    let present = sample.is_some();
    let held = meter.is_some_and(|m| m.held);
    let statistics = meter.and_then(|m| m.statistics.as_ref());
    let value = statistics.map_or(sample, |stats| stats.value(sample));
    let unit = if view.mode == Mode::Frequency {
        "Hz"
    } else {
        unit
    };
    let output = value.map_or_else(|| "—".into(), |n| super::super::units::reading(n, unit));
    let status = if held {
        "held"
    } else if present {
        "live"
    } else {
        "connecting"
    };
    let recording = statistics.is_some();
    rsx! {
        div { class: "vi-screen quick-reading",
            div { class: "vi-status", role: "status", "data-state": status, strong { "{status}" } }
            b { {view.mode.title()} }
            output { "{output}" }
            if let Some(stats) = statistics { span { class: "quick-statistic", {stats.caption(held)} } }
            Key { label: "Hold", pressed: held, disabled: !present,
                action: if held { MeterCommand::Resume } else { MeterCommand::Hold }, command }
        }
        if view.mode == Mode::Frequency {
            small { class: "quick-counter", "{coupling}"
                if !present { " · Waiting for sampled zero crossings" }
            }
        }
        div { class: "quick-keys",
            Key { label: "MIN MAX", pressed: recording, disabled: !recording && !present,
                clear_on_hold: recording, action: MeterCommand::Cycle, command }
            if recording { Key { label: "Clear", action: MeterCommand::Clear, command } }
        }
        if !view.error.is_empty() { small { role: "alert", "{view.error}" } }
    }
}

#[component]
pub fn Key(
    label: &'static str,
    action: MeterCommand,
    command: Callback<MeterCommand>,
    pressed: Option<bool>,
    #[props(default)] disabled: bool,
    #[props(default)] clear_on_hold: bool,
) -> Element {
    let mut down = use_signal(|| None);
    rsx! {
        button { class: "vi-key", r#type: "button", disabled,
            aria_pressed: pressed.map(|v| v.to_string()),
            title: clear_on_hold.then_some("Hold for clear recording"),
            onpointerdown: move |event| {
                let pointer = event.as_web_event();
                down.set((pointer.is_primary() && pointer.button() == 0).then(|| pointer.time_stamp()));
            },
            onpointercancel: move |_| down.set(None),
            onclick: move |event| {
                let mouse = event.as_web_event();
                let long = down.write().take().is_some_and(|start| mouse.detail() > 0 && mouse.time_stamp() - start > 1000.0);
                command.call(if clear_on_hold && long { MeterCommand::Clear } else { action });
            },
            if pressed.is_some() { span { class: "vi-lamp", aria_hidden: "true" } }
            "{label}"
        }
    }
}
