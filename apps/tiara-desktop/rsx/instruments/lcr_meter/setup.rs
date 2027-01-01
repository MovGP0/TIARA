use super::{key, slot, status};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct Run {
    stopped: bool,
    saving: bool,
}
#[derive(Clone, Serialize)]
enum RunCommand {
    Toggle,
    Reset,
}
crate::instrument_view!(LcrSession, Run, RunCommand, session);
fn session(view: &Run, send: Callback<RunCommand>) -> Element {
    rsx! {
        if view.stopped { {status("stopped")} } else { {slot("live")} }
        div {class:"lcr-row",
            {key(if view.stopped {"Run"} else {"Stop"},None,false,send,RunCommand::Toggle)}
            {key("Reset",None,view.saving,send,RunCommand::Reset)}
        }
    }
}

#[derive(Deserialize)]
struct Threshold {
    label: String,
    summary: String,
    min: f64,
    max: f64,
    value: f64,
}
crate::instrument_view!(LcrThreshold, Threshold, f64, threshold);
fn threshold(view: &Threshold, send: Callback<f64>) -> Element {
    let mut draft = use_signal(|| None::<f64>);
    let value = view.value;
    rsx! {
        details {class:"lcr-setup",
            summary {"Ai threshold · {view.summary}"}
            form {class:"lcr-row",
                onsubmit:move |event| {
                    event.prevent_default();
                    send.call(draft.write().take().unwrap_or(value));
                },
                label {"{view.label}"
                    input {key:"{view.label}{value}", r#type:"number", step:"any", required:true,name:"angle",
                        min:view.min,max:view.max,value:"{value}",oninput:move |e|draft.set(e.value().parse().ok())}
                }
                button {class:"vi-key",r#type:"submit","Apply"}
            }
            small {"Rounded to the nearest degree."}
        }
    }
}

#[derive(Deserialize)]
struct Limits {
    slot: u8,
    low: String,
    high: String,
    valid: bool,
}
#[derive(Clone, Serialize)]
enum LimitsCommand {
    Select(String),
    Low(String),
    High(String),
    Confirm,
    Cancel,
}
crate::instrument_view!(LcrLimits, Limits, LimitsCommand, limits);
fn limits(view: &Limits, send: Callback<LimitsCommand>) -> Element {
    use LimitsCommand::{Cancel, Confirm, High, Low, Select};
    rsx! {
        div {class:"lcr-options",
            label {"Limit set"
                select {value:"{view.slot}",onchange:move |e|send.call(Select(e.value())),
                    for (i,bank) in ["Factory","User"].into_iter().enumerate(){
                        optgroup {label:bank,for n in 1..=16 {option {selected: usize::from(view.slot) == i*16+n, value:"{i*16+n}","{bank} {n}"}}}
                    }
                }
            }
            div {class:"lcr-row",
                label {"Low" input {inputmode:"numeric",readonly:view.slot<=16,value:"{view.low}",oninput:move |e|send.call(Low(e.value()))}}
                label {"High" input {inputmode:"numeric",readonly:view.slot<=16,value:"{view.high}",oninput:move |e|send.call(High(e.value()))}}
            }
            if view.valid {small {"Hold confirms now. Sorting starts after 3 seconds of inactivity."}}
            else {small {role:"alert","Use ordered counts from 0 to 19999."}}
            div {class:"lcr-row",
                {key("Hold",None,!view.valid,send,Confirm)}
                {key("Cancel",None,false,send,Cancel)}
            }
        }
    }
}
