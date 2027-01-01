use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Settings {
    count: Option<u32>,
    speed: String,
    interval_ms: u32,
    done: u32,
    status: String,
    running: bool,
    connected: bool,
    held: bool,
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum Command {
    BurstCommand,
    SpeedCommand { speed: String },
    SingleCommand { single: bool },
}

crate::instrument_view!(MeterAcquisition, Settings, Command, acquisition);

fn acquisition(view: &Settings, send: Callback<Command>) -> Element {
    let single = view.count.is_some();
    rsx! {
        details {class:"dmm-trigger",open:single,
            summary {"Trigger · " if single {"Single"}else{"Auto"} " · {view.speed} · {view.interval_ms} ms"
                if let Some(count)=view.count {" · {view.done}/{count}"}}
            fieldset {class:"dmm-footer",disabled:view.held || view.running,
                label {"Trigger mode"
                    select {value:if single {"single"}else{"auto"},onchange:move|e|send.call(Command::SingleCommand{single:e.value()=="single"}),
                        option {value:"auto","Auto"} option {value:"single","Single"}
                    }
                }
                label {"Speed"
                    select {value:"{view.speed}",onchange:move|e|send.call(Command::SpeedCommand{speed:e.value()}),
                        option {value:"fast","Fast"} option {value:"middle","Middle"} option {value:"slow","Slow"}
                    }
                }
                div {"data-rsx-slot":"interval"}
                if single {div {"data-rsx-slot":"count"}}
            }
            if let Some(count)=view.count {
                div {class:"dmm-footer",
                    small {aria_live:"polite",if view.connected {"{view.status} · {view.done} of {count}"}else{"Connect the meter"}}
                    button {r#type:"button",class:"vi-key",disabled:!view.connected || (!view.running && view.held),
                        onclick:move |_|send.call(Command::BurstCommand),
                        if view.running {"Cancel burst"}else if view.done>0 {"Rearm"}else{"Trigger"}}
                }
            }
        }
    }
}
