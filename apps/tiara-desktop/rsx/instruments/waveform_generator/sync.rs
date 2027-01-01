use super::{choice, slot};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct Snapshot {
    region: String,
    states: [String; 2],
    selected: Option<u8>,
    legacy: bool,
    available: bool,
    enabled: bool,
    inverted: bool,
    hint: String,
}

#[derive(Clone, Serialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
enum Command {
    Select(u8),
    Enable(bool),
    Polarity(String),
}

crate::instrument_view!(WaveformSync, Snapshot, Command, render);

fn render(v: &Snapshot, send: Callback<Command>) -> Element {
    let polarity = if v.inverted { "invert" } else { "normal" };
    rsx! {
        section { class:"gen-sync",aria_label:"Sync outputs",
            div { class:"gen-sync-head",
                for (i,state) in v.states.iter().enumerate() {
                    div {
                        button { r#type:"button",class:"vi-key","data-channel":"ch{i+1}",
                            aria_expanded:(v.selected.map(usize::from)==Some(i+1)).to_string(),
                            aria_controls:"{v.region}",aria_describedby:"{v.region}{i+1}",
                            onclick:move |_| send.call(Command::Select(if i==0 {1} else {2})),
                            span { aria_hidden:"true", if v.selected.map(usize::from)==Some(i+1) { "▾" } else { "▸" } }
                            " CH{i+1} sync"
                        }
                        output { id:"{v.region}{i+1}", aria_label:"CH{i+1} sync state", "data-active":(state=="Driving").to_string(), "{state}" }
                    }
                }
            }
            div { id:"{v.region}", hidden:v.selected.is_none(),
                if let Some(channel)=v.selected {
                    div { class:"gen-sync-body",
                        if v.legacy { small { "This generator has no sync terminals. Place a new generator for SY1 and SY2." } }
                        else { div { class:"gen-two", {slot("leads")} } }
                        fieldset { class:"gen-sync-fields gen-compact", disabled:!v.available,
                            label {
                                input { r#type:"checkbox", checked:v.enabled, onchange:move |event| send.call(Command::Enable(event.checked())) }
                                "Enable CH{channel} sync"
                            }
                            {choice(&format!("CH{channel} sync polarity"),polarity,&[("normal","Normal"),("invert","Invert")],false,send,Command::Polarity)}
                            {slot("delay")}
                        }
                        if !v.hint.is_empty() { small { "{v.hint}" } }
                    }
                }
            }
        }
    }
}
