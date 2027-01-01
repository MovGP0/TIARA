use super::{choice, key, slot};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct Snapshot {
    region: String,
    disabled: bool,
    track: String,
    coupled: bool,
    supported: bool,
    active: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
enum Command {
    Track(String),
    Copy { from: u8 },
}

crate::instrument_view!(WaveformLinks, Snapshot, Command, render);

fn render(v: &Snapshot, send: Callback<Command>) -> Element {
    let mut expanded = use_signal(|| false);
    let open = expanded();
    let tracking = v.track != "off";
    let linked = tracking || v.coupled;
    rsx! {
        div { class:"gen-links",
            div { class:"gen-link-summary",
                button { r#type:"button",class:"vi-key",aria_expanded:open.to_string(),aria_controls:"{v.region}",onclick:move |_| expanded.set(!open),
                    span { aria_hidden:"true", if open { "▾" } else { "▸" } } " Channel links"
                }
                output { aria_label:"Channel relationship","data-active":linked.to_string(),
                    if v.coupled { "Coupled · {v.active}" }
                    else if v.track=="normal" { "Track · CH2 follows CH1" }
                    else if v.track=="invert" { "Track · CH2 inverted" }
                    else { "Independent" }
                }
            }
            fieldset { id:"{v.region}",hidden:!open,disabled:v.disabled,aria_label:"Channel links",
                div { class:"gen-link-actions",
                    {choice("Track",&v.track,&[("off","Off"),("normal","Normal"),("invert","Invert")],v.coupled,send,Command::Track)}
                    {key("Copy CH1 to CH2",None,linked,send,Command::Copy{from:1})}
                    {key("Copy CH2 to CH1",None,linked,send,Command::Copy{from:2})}
                }
                {slot("relations")}
                small {
                    if tracking { "CH1 controls both signals. Each output switch and lead remains independent." }
                    else if !v.supported { "Coupling needs continuous sine, square, ramp or frequency-clocked arbitrary signals on both channels." }
                    else { "Set CH2 = CH1 + deviation or CH1 × ratio, then check the axis. Edit either channel to adjust both." }
                }
            }
        }
    }
}
