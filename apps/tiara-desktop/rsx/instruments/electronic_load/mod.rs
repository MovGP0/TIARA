//! Electronic load panel. The DC bench owns the session and simulation clock.
#![allow(
    clippy::enum_variant_names,
    reason = "The serialized bridge variants use explicit Command suffixes"
)]
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Readiness, wiring, automation and trip flags are independent"
)]
struct Snapshot {
    values: Vec<String>,
    state: String,
    trip: bool,
    enabled: bool,
    ready: bool,
    short: bool,
    remote: bool,
    connected: bool,
    missing_sense: bool,
    legacy: bool,
    automated: bool,
}
#[derive(Serialize)]
#[serde(tag = "type")]
enum Command {
    InputCommand { enabled: bool },
    ShortCommand { enabled: bool },
    RemoteSenseCommand { enabled: bool },
    ResetTripsCommand,
}

crate::instrument_view!(ElectronicLoad, Snapshot, Command, render);

fn render(view: &Snapshot, send: Callback<Command>) -> Element {
    let enabled = view.enabled;
    let short = view.short;
    rsx! {
        div {class:"power-monitor vi-summary",
            if view.values.is_empty() { small {"—"} }
            else {
                b {"data-trip":"{view.trip}", "{view.state}"}
                for value in &view.values {strong {"{value}"}}
            }
        }
        div {"data-rsx-slot":"clock"}
        div {"data-rsx-slot":"waveform"}
        div {"data-rsx-slot":"error"}
        div {"data-rsx-slot":"controls"}
        div {class:"power-leads", div {"data-rsx-slot":"leads"}}
        fieldset {class:"load-sense",disabled:!view.ready || enabled,
            label {"Voltage sense"
                select {value: if view.remote {"remote"} else {"local"},
                    onchange:move |e| send.call(Command::RemoteSenseCommand{enabled:e.value()=="remote"}),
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
                disabled:!view.ready || (!enabled && !view.connected),
                onclick:move |_|send.call(Command::InputCommand{enabled:!enabled}),
                span {class:"vi-lamp",aria_hidden:"true"} "Input"
            }
            button {class:"vi-key",r#type:"button",aria_pressed:"{short}",
                disabled:!enabled || !view.connected || view.automated,
                onclick:move |_|send.call(Command::ShortCommand{enabled:!short}),
                span {class:"vi-lamp",aria_hidden:"true"} "Short"
            }
            button {class:"vi-key",r#type:"button",disabled:!view.ready,
                onclick:move |_|send.call(Command::ResetTripsCommand),"Reset trips"}
        }
    }
}
mod diagnostics;
mod program;
mod setup;
mod waveform;
