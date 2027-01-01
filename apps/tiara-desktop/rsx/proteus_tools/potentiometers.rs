use super::{Part, engineering};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

crate::instrument_view!(ProteusPotentiometers, Snapshot, WiperCommand, render);

#[derive(Deserialize)]
struct Wiper {
    device: usize,
    state: String,
    ohms: f64,
    nets: [usize; 3],
    arms: [Option<String>; 2],
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Setting {
    device: usize,
    basis_points: u16,
}

#[derive(Deserialize)]
struct Snapshot {
    wipers: Vec<Wiper>,
    devices: Vec<Part>,
    entries: HashMap<usize, String>,
    settings: Vec<Setting>,
    net: Option<usize>,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum WiperCommand {
    Trace { net: usize },
    Edit { device: usize, value: String },
}

fn render(view: &Snapshot, send: Callback<WiperCommand>) -> Element {
    rsx! {
        section {
            class:"proteus-logic",
            aria_label:"Linear potentiometers",
            strong {"Linear potentiometers"}
            p {"Enter the percentage of total resistance between pin 1 and wiper 2 (0.01–99.99%). Check the original circuit. The saved state has no verified percentage scale."}
            p {"TIARA creates fixed resistors. A wire across a section bypasses that resistor."}
            for wiper in &view.wipers {
                {editor(view,wiper,send)}
            }
        }
    }
}

fn editor(view: &Snapshot, wiper: &Wiper, send: Callback<WiperCommand>) -> Element {
    let device = wiper.device;
    let reference = &view.devices[device].reference;
    let text = view.entries.get(&device).map_or("", String::as_str);
    let points = view
        .settings
        .iter()
        .find(|setting| setting.device == device)
        .map(|s| s.basis_points);
    let invalid = !text.is_empty() && points.is_none();
    let ohms = engineering(wiper.ohms, "Ω");
    rsx! {
        div {class:"proteus-drive proteus-pot",
            div {
                strong {"{reference}"}
                span {"{ohms} · State {wiper.state}"}
            }
            div {
                for (i,net) in wiper.nets.into_iter().enumerate() {
                    button {
                        r#type:"button",
                        onclick:move |_|send.call(WiperCommand::Trace{net}),
                        aria_pressed:view.net==Some(net),
                        if i==1 {"Wiper"} else {"Pin"}
                        " {i+1} · #{net+1}"
                    }
                }
            }
            label {
                input {
                    aria_label:"Wiper percentage for {reference}",
                    inputmode:"decimal",
                    placeholder:"Position",
                    value:text,
                    aria_invalid:invalid,
                    oninput:move |event|send.call(WiperCommand::Edit{device,value:event.value()}),
                }
                "%"
            }
            if invalid {
                p {role:"alert","Use 0.01 to 99.99 with at most two decimal places."}
            }
            div {
                class:"proteus-arms",
                aria_live:"polite",
                for (i,name) in wiper.arms.iter().enumerate() {
                    span {
                        "{i+1}–{i+2} · "
                        {name.as_deref().unwrap_or("Bypassed")}
                        if let Some(bps)=points.filter(|_|name.as_ref().is_some_and(|s|!s.is_empty())) {
                            strong {
                                " "
                                {engineering(wiper.ohms*f64::from(if i==0 {bps} else {10_000-bps})/10_000.0,"Ω")}
                            }
                        }
                    }
                }
            }
        }
    }
}
