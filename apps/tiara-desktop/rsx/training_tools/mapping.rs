use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct Snapshot {
    version: usize,
    info: Mapping,
}
#[derive(Deserialize)]
struct Mapping {
    mask: u8,
    reservation: Option<String>,
    device: Option<String>,
    unavailable: Option<String>,
}

#[derive(Serialize)]
struct MappingResponse {
    mask: u8,
    reservation: Option<String>,
}

crate::instrument_view!(FaultMappingDialog, Snapshot, MappingResponse, render);

fn render(snapshot: &Snapshot, send: Callback<MappingResponse>) -> Element {
    let version = snapshot.version;
    let info = &snapshot.info;
    let mut mask = use_signal(|| info.mask);
    let mut transmit = use_signal(|| false);
    let device = info.device.as_deref().filter(|name| {
        !name.is_empty()
            && info.reservation.as_ref().is_some_and(|s| !s.is_empty())
            && info.unavailable.as_deref().is_none_or(str::is_empty)
    });
    let reservation = device.and_then(|_| info.reservation.clone());
    use_effect(move || {
        send.call(MappingResponse {
            mask: mask(),
            reservation: if transmit() {
                reservation.clone()
            } else {
                None
            },
        });
    });
    let off = mask().count_ones();
    let hex = format!("0x{:02X}", mask());
    let unavailable = info
        .unavailable
        .as_deref()
        .unwrap_or("No compatible device is reserved.");
    rsx! {
        div {
            class:"exam-position",
            strong {
                if version==0 {"Original"}else{"Version {version}"}
            }
            output {
                aria_label:"Switch summary",
                "{8-off} on · {off} off · "
                code {"{hex}"}
            }
        }
        div {
            class:"fault-switches",
            role:"group",
            aria_label:"Switch states",
            for index in 0..8 {
                {
                    let bit=1_u8<<index;
                    let on=mask()&bit==0;
                    rsx! {
                        button {
                            key:"{index}",
                            r#type:"button",
                            role:"switch",
                            aria_checked:"{on}",
                            aria_label:"Switch {index+1}",
                            onmounted:move |event|async move {if index==0 {let _=event.set_focus(true).await;}},
                            onclick:move |_| {*mask.write()^=bit;},
                            "Switch {index+1}"
                            span {if on {"On"}else{"Off"}}
                        }
                    }
                }
            }
        }
        p {"Save the circuit to keep these switch settings with this version."}
        if let Some(name)=device {
            label {
                class:"dialog-check",
                input {
                    r#type:"checkbox",
                    checked:transmit(),
                    onchange:move |event|transmit.set(event.checked()),
                }
                "Also send to {name}"
            }
            small {"Schematic Undo cannot reverse changes on the device."}
        }else{
            small {"{unavailable} You can still save the mapping offline."}
        }
    }
}
