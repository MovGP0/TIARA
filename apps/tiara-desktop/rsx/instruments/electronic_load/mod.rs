//! Electronic load panel. The DC bench owns the session and simulation clock.
#![allow(
    clippy::enum_variant_names,
    reason = "The serialized bridge variants use explicit Command suffixes"
)]
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

mod model;
mod numbers;
use crate::instruments::units::reading;
use model::{Controller, Settings, Update};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    id: String,
    settings: Settings,
    panel: Option<Panel>,
    connected: bool,
    missing_sense: bool,
    legacy: bool,
    clock_seconds: f64,
}

#[derive(Deserialize, Default)]
struct Panel {
    enabled: Vec<bool>,
    readings: Vec<Reading>,
    #[serde(default)]
    short: bool,
    program: Option<setup::Program>,
    test: Option<diagnostics::Status>,
}

#[derive(Deserialize)]
struct Reading {
    state: String,
    trip: Option<String>,
    volts: f64,
    amperes: f64,
    watts: f64,
    ohms: Option<f64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
enum LoadCommand {
    Output { channel: u8, enabled: bool },
    Short(bool),
    Reset,
    Settings(Box<Settings>),
    Trigger(String),
}

crate::instrument_view!(ElectronicLoad, Snapshot, LoadCommand, render);

fn summary(sample: Option<&Reading>) -> Element {
    let Some(sample) = sample else {
        return rsx! { small {"—"} };
    };
    let hidden = matches!(sample.state.as_str(), "off" | "waiting" | "open");
    let state = sample.trip.as_ref().map_or_else(
        || sample.state.to_uppercase(),
        |trip| format!("{} trip", trip.to_uppercase()),
    );
    let values = [
        (Some(sample.volts), "V"),
        (Some(sample.amperes), "A"),
        (Some(sample.watts), "W"),
        (sample.ohms, "Ω"),
    ];
    rsx! {
        b {
            "data-trip":"{sample.trip.is_some()}",
            "{state}"
        }
        for (number, unit) in values {
            strong {
                {number.filter(|_| !hidden).map_or_else(||format!("— {unit}"),|v|reading(v,unit))}
            }
        }
    }
}

fn render(view: &Snapshot, send: Callback<LoadCommand>) -> Element {
    let ready = view.panel.is_some();
    let empty = Panel::default();
    let panel = view.panel.as_ref().unwrap_or(&empty);
    let enabled = panel.enabled.first().copied().unwrap_or_default();
    let short = panel.short;
    let settings = view.settings.clone();
    let control = Controller(use_callback(move |update: Update| {
        let mut next = Box::new(settings.clone());
        update(&mut next);
        send.call(LoadCommand::Settings(next));
    }));
    rsx! {
        div {class:"power-monitor vi-summary",
            {summary(panel.readings.first())}
        }
        div {"data-rsx-slot":"clock"}
        div {"data-rsx-slot":"waveform"}
        div {"data-rsx-slot":"error"}
        {setup::controls(view,panel,enabled,control,send)}
        div {class:"power-leads", div {"data-rsx-slot":"leads"}}
        fieldset {class:"load-sense",disabled:!ready || enabled,
            label {"Voltage sense"
                select {value: if view.settings.remote_sense.unwrap_or(false) {"remote"} else {"local"},
                    onchange:move |e| control.edit(move |s| s.remote_sense=Some(e.value()=="remote")),
                    option {value:"local","Local"} option{value:"remote","Remote"}
                }
            }
            if !view.legacy {div {class:"power-leads", div {"data-rsx-slot":"sense"}}}
            if view.missing_sense {
                small {role:"alert",
                    if view.legacy { "Use a four-pin load for remote sense, or select Local." }
                    else { "Connect both sense terminals at the source, or select Local." }
                }
            }
        }
        div {class:"power-keys",
            button {class:"vi-key",r#type:"button","data-channel":"ch1",aria_pressed:"{enabled}",
                disabled:!ready || (!enabled && !view.connected),
                onclick:move |_|send.call(LoadCommand::Output{channel:1,enabled:!enabled}),
                span {class:"vi-lamp",aria_hidden:"true"} "Input"
            }
            button {class:"vi-key",r#type:"button",aria_pressed:"{short}",
                disabled:!enabled || !view.connected || view.settings.automated(),
                onclick:move |_|send.call(LoadCommand::Short(!short)),
                span {class:"vi-lamp",aria_hidden:"true"} "Short"
            }
            button {class:"vi-key",r#type:"button",disabled:!ready,
                onclick:move |_|send.call(LoadCommand::Reset),"Reset trips"}
        }
    }
}
mod diagnostics;
mod program;
mod setup;
mod waveform;
