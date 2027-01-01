use super::controls::{key, status};
use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use wasm_bindgen::prelude::{JsError, wasm_bindgen};

#[wasm_bindgen]
pub fn lcr_initial_profile(profile: &str, supports_dc: bool) -> Result<String, JsError> {
    let mut profile: Value = serde_json::from_str(profile)?;
    if !supports_dc && profile["settings"]["function"] == "dcr" {
        profile["settings"]["function"] = Value::from("auto");
    }
    Ok(serde_json::to_string(&profile)?)
}

#[wasm_bindgen]
pub fn lcr_profile_changed(saved: &str, acknowledged: &str) -> Result<bool, JsError> {
    let saved: Value = serde_json::from_str(saved)?;
    let acknowledged: Value = serde_json::from_str(acknowledged)?;
    Ok(saved != acknowledged)
}

#[derive(Clone, Copy, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum LcrCommand {
    Auto,
    Function,
    Esr,
    Dcr,
    Model,
    Frequency,
    Secondary,
    Hold,
    Release,
    Record,
    StopRecord,
    Null,
    Tolerance,
    StopComparison,
    Calibrate,
    Capture,
    Cancel,
    Limits,
    Factory { number: u8 },
    User { number: u8, limits: setup::Bounds },
    Threshold { degrees: f64 },
    Representation { value: Representation },
    Angle { value: Angle },
}
#[derive(Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Representation {
    Component,
    Rectangular,
    Polar,
}
#[derive(Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Angle {
    Deg,
    Rad,
    Gon,
}

mod display;
struct Memory {
    name: String,
    model: String,
    secondary: String,
    current: bool,
}
#[allow(
    clippy::struct_excessive_bools,
    reason = "Each switch reports an independent control on the panel"
)]
struct Panel {
    status: String,
    frequency: String,
    description: String,
    primary: String,
    coordinate: Option<String>,
    details: Vec<String>,
    verdict: Option<String>,
    pending: Option<String>,
    representation: Representation,
    angle: Angle,
    error: String,
    prompt: Option<String>,
    threshold: f64,
    factory: [setup::Bounds; 16],
    limits: [setup::Bounds; 16],
    selected: Option<setup::Selection>,
    automatic: bool,
    dcr: bool,
    model: bool,
    supports_dc: bool,
    frozen: bool,
    waiting: bool,
    recording: bool,
    zero: bool,
    calibrated_reading: bool,
    comparing: bool,
    memory: Vec<Memory>,
}

crate::instrument_view!(LcrMeter, display::Snapshot, LcrCommand, render);

fn render(snapshot: &display::Snapshot, send: Callback<LcrCommand>) -> Element {
    use LcrCommand::{Cancel, Capture};
    let view = &snapshot.panel();
    let representation = match view.representation {
        Representation::Component => "component",
        Representation::Polar => "polar",
        Representation::Rectangular => "rectangular",
    };
    let angle = match view.angle {
        Angle::Deg => "deg",
        Angle::Rad => "rad",
        Angle::Gon => "gon",
    };
    let mut sorting = use_signal(|| false);
    let controls = use_callback(move |command| {
        if matches!(command, LcrCommand::Limits) {
            sorting.set(true);
        } else {
            send.call(command);
        }
    });
    let prompt = view.prompt.is_some();
    rsx! {
        div { class:"vi-screen lcr-screen",
            {status(&view.status)}
            b {"{view.frequency}"}
            small {"{view.description}"}
            output { class: view.coordinate.as_ref().map(|_|"lcr-coordinates"), "{view.primary}"
                if let Some(line)=&view.coordinate { br{} "{line}" }
            }
            for detail in &view.details { span { "{detail}" } }
            if let Some(pending)=&view.pending { small {class:"lcr-pending",role:"status","{pending} pending · Waiting for a stable reading"} }
            if let Some(verdict)=&view.verdict {strong {"data-verdict":"{verdict}", {verdict.to_uppercase()}}}
        }
        div {class:"lcr-row lcr-format",
            label {"Readout" select {value:representation, disabled:view.dcr || prompt,
                onchange: move |e| send.call(LcrCommand::Representation{value:match e.value().as_str(){
                    "polar"=>Representation::Polar,"rectangular"=>Representation::Rectangular,_=>Representation::Component}}),
                option {value:"component","LCR"} option {value:"rectangular","R + jX"} option {value:"polar","|Z| ∠ φ"}
            }}
            label {"Angle" select {value:angle, disabled:prompt,
                onchange:move |e|send.call(LcrCommand::Angle{value:match e.value().as_str(){
                    "rad"=>Angle::Rad,"gon"=>Angle::Gon,_=>Angle::Deg}}),
                for unit in ["deg","rad","gon"] {option {value:unit,"{unit}"}}
            }}
        }
        if !view.error.is_empty() {small {role:"alert","{view.error}"}}
        if let Some(standard)=&view.prompt {
            div {class:"lcr-options",small {"Apply the ideal {standard} standard to the virtual leads."}
                div {class:"lcr-row",
                    {key(&format!("Apply {standard}"),None,false,send,Capture)}
                    {key("Cancel",None,false,send,Cancel)}
                }
            }
        } else if sorting() {
            setup::Limits {
                factory: view.factory,
                user: view.limits,
                selected: view.selected,
                finish: move |command| {
                    sorting.set(false);
                    if let Some(command) = command { send.call(command); }
                },
            }
        } else { {keys(view,controls)} }
    }
}

fn keys(view: &Panel, send: Callback<LcrCommand>) -> Element {
    use LcrCommand::{
        Auto, Calibrate, Dcr, Esr, Frequency, Function, Hold, Limits, Model, Null, Record, Release,
        Secondary, StopComparison, StopRecord, Tolerance,
    };
    rsx! {
        div { class:"lcr-keys",
            {key("Ai",Some(view.automatic),false,send,Auto)}
            Alternate {label:"ZLCR", title:"Hold for series or parallel", enabled:view.model, press: move |()| send.call(Function), hold:move |()|send.call(Model)}
            {key("Freq",None,view.dcr,send,Frequency)}
            {key("S/P",None,!view.model,send,Model)}
            Alternate {label:"D/Q/θ",title:"Hold for limits",enabled:true,disabled:!view.model,press:move |()|send.call(Secondary),hold:move |()|send.call(Limits)}
            {key("ESR",None,false,send,Esr)}
            {key("DCR",None,!view.supports_dc,send,Dcr)}
            {key(if view.frozen {"Next"}else{"Hold"},Some(view.frozen),view.waiting,send,Hold)}
            {key("Rec",Some(view.recording),false,send,Record)}
            {key("Null",Some(view.zero),false,send,Null)}
            {key("Limit",None,false,send,Limits)}
            {key("Tol",None,false,send,Tolerance)}
            {key("Cal",None,!view.calibrated_reading,send,Calibrate)}
        }
        if view.frozen { {key("Release Hold",None,false,send,Release)} }
        if view.recording { {key("Stop recording",None,false,send,StopRecord)} }
        if view.comparing { {key("Stop comparison",None,false,send,StopComparison)} }
        {setup::threshold(view, send)}
        if !view.memory.is_empty() {
            details {class:"lcr-setup",summary {"Function memory"}
                dl {class:"lcr-memory",
                    for entry in &view.memory {
                        div {aria_current:entry.current.to_string(),dt{"{entry.name}"} dd{"{entry.model}"} dd{"{entry.secondary}"}}
                    }
                }
                small {"ZLCR selects the function. S/P and D/Q/θ update its saved settings."}
            }
        }
    }
}

#[component]
fn Alternate(
    label: &'static str,
    title: &'static str,
    enabled: bool,
    #[props(default)] disabled: bool,
    press: Callback<()>,
    hold: Callback<()>,
) -> Element {
    let mut down = use_signal(|| None);
    rsx! {
        button {r#type:"button",class:"vi-key",disabled,title:enabled.then_some(title),
            onpointerdown:move |e|{let p=e.as_web_event(); down.set((p.is_primary() && p.button()==0).then(||p.time_stamp()));},
            onpointercancel:move |_|down.set(None),
            onclick:move |e|{
                let m=e.as_web_event();
                let long=down.write().take().is_some_and(|t| m.detail()>0 && m.time_stamp()-t>1000.0);
                if enabled && long { hold.call(()); }else{press.call(());}
            }, "{label}"
        }
    }
}
mod setup;
