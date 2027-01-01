//! Bench multimeter. Acquisition sessions and connection state live in the host.
#![allow(
    clippy::enum_variant_names,
    reason = "Explicit Command suffixes identify messages across the bridge"
)]
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Hold, run state, filter and wiring requirements vary independently"
)]
struct Panel {
    modes: Vec<(String, String)>,
    mode: String,
    paused: bool,
    held: bool,
    armed: bool,
    tolerance: String,
    can_add: bool,
    hint: Option<String>,
    needs_current: bool,
    needs_voltage: bool,
    branch: String,
    legacy: bool,
    threshold: u16,
    filter: bool,
    meters: Vec<(String, String)>,
    secondary: String,
    choices: Vec<(String, String)>,
    dc: bool,
    filterable: bool,
    input: String,
    range: Option<String>,
}
#[derive(Serialize)]
#[serde(tag = "type")]
enum PanelCommand {
    ModeCommand { value: String },
    SecondaryCommand { value: String },
    InputCommand { value: String },
    RangeCommand { value: String },
    ToleranceCommand { value: String },
    BranchCommand { value: String },
    FilterCommand,
    ArmCommand,
    TracerCommand,
    AddCommand,
    PauseCommand,
}

crate::instrument_view!(Multimeter, Panel, PanelCommand, panel);
fn panel(view: &Panel, send: Callback<PanelCommand>) -> Element {
    let held = view.held;
    rsx! {
        if view.paused {
            div {class:"vi-screen",div {role:"status",class:"vi-status","data-state":"stopped",strong {"stopped"}} output {"—"}}
        } else {div {"data-rsx-slot":"live"}}
        div {class:"dmm-keys",
            for (id,label) in &view.modes {
                button {r#type:"button",class:"vi-key",disabled:held,aria_pressed:"{id==&view.mode}",
                    onclick:{let value=id.clone();move |_|send.call(PanelCommand::ModeCommand{value:value.clone()})},
                    span {class:"vi-lamp",aria_hidden:"true"} "{label}"}
            }
            button {r#type:"button",class:"vi-key",disabled:held,onclick:move |_|send.call(PanelCommand::TracerCommand),"Device characteristics"}
        }
        if !view.choices.is_empty(){
            div {class:"dmm-footer",
                label {"Second display"
                    select {disabled:held,value:"{view.secondary}",onchange:move|e|send.call(PanelCommand::SecondaryCommand{value:e.value()}),
                        option {value:"","Off"}
                        for (id,label) in &view.choices {option {value:"{id}",selected:id==&view.secondary,"{label}" if id==&view.mode {" · raw"}}}
                    }
                }
                if view.filterable{
                    button {r#type:"button",class:"vi-key",disabled:held,aria_pressed:"{view.filter}",
                        onclick:move |_|send.call(PanelCommand::FilterCommand),
                        span {class:"vi-lamp",aria_hidden:"true"} "AC filter"}
                } else if !view.secondary.is_empty(){small {if view.secondary==view.mode {"Same reading"}else{"Alternating"}}}
            }
        }
        if view.filter && view.filterable {small {"Simulated DC filter · average of up to 8 readings"}}
        if view.mode=="continuity"{
            div {class:"dmm-footer",div {"data-rsx-slot":"threshold"} small {"1 mA · Pass at ≤ {view.threshold} Ω" br {} "Range 1–2000 Ω"}}
        }
        if view.needs_current{
            fieldset {class:"dmm-leads",disabled:held,
                label {"Series ammeter"
                    select {value:"{view.branch}",onchange:move|e|send.call(PanelCommand::BranchCommand{value:e.value()}),
                        option {value:"","Disconnected"}
                        for (id,label) in &view.meters {option {value:"{id}",selected:id==&view.branch,"{label}"}}
                    }
                }
            }
        }
        if view.needs_voltage {fieldset {class:"dmm-leads",disabled:held,div {"data-rsx-slot":"leads"}}}
        if view.mode=="kelvin"{
            if view.legacy {small {role:"alert","This saved meter has two pins. Place a new bench multimeter for 4W Ω."}}
            else {fieldset {class:"dmm-leads",disabled:held,div {"data-rsx-slot":"sense"}}}
        }
        {footer(view,send)}
    }
}

fn footer(view: &Panel, send: Callback<PanelCommand>) -> Element {
    rsx! {
        div {class:"dmm-footer",
            button {r#type:"button",class:"vi-key",disabled:view.held || view.paused,aria_pressed:"{view.armed}",
                onclick:move |_|send.call(PanelCommand::ArmCommand),span {class:"vi-lamp",aria_hidden:"true"} "Reading Hold"}
            label {"Stability"
                select {disabled:view.held,value:"{view.tolerance}",onchange:move|e|send.call(PanelCommand::ToleranceCommand{value:e.value()}),
                    for value in ["0.01%","0.1%","1%","10%"] {option {value,selected:view.tolerance==value,"{value}"}}
                }
            }
            small {if !view.armed {"4 readings"}else if view.held {"Captured · press Hold to release"}else{"Waiting for 4 stable readings"}}
        }
        if view.dc && !view.armed && view.input=="high" {
            if let Some(range)=&view.range {
                div {class:"dmm-footer",
                    label {"DC range"
                        select {disabled:view.held,value:"{range}",onchange:move|e|send.call(PanelCommand::RangeCommand{value:e.value()}),
                            for (value,label) in [("200mV","200 mV"),("2V","2 V"),("20V","20 V"),("200V","200 V"),("1000V","1000 V")]{
                                option {value,selected:range==value,"{label}"}
                            }
                        }
                    }
                    small {if matches!(range.as_str(),"200mV"|"2V") {"20 GΩ simulated load"}else{"10 MΩ on this range"}}
                }
            }
        }
        div {class:"dmm-footer",
            if let Some(hint)=&view.hint {small {"{hint}"}}
            else if view.dc && view.armed {small {"Reading Hold · 10 MΩ"}}
            else if view.dc {
                label {"Input model"
                    select {disabled:view.held,value:"{view.input}",onchange:move|e|send.call(PanelCommand::InputCommand{value:e.value()}),
                        option {value:"realistic","Realistic · 10 MΩ"} option {value:"high","High Z · DC"} option {value:"ideal","Ideal · ∞ Ω"}
                    }
                }
            } else {div {"data-rsx-slot":"voltage"}}
            if view.can_add {button {r#type:"button",class:"vi-key",onclick:move |_|send.call(PanelCommand::AddCommand),"+ Meter"}}
            button {r#type:"button",class:"vi-key",onclick:move |_|send.call(PanelCommand::PauseCommand),if view.paused {"Run"}else{"Stop"}}
        }
    }
}

#[derive(Deserialize)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Hold, reading validity, frequency acquisition and overrange are independent"
)]
struct Live {
    state: String,
    detail: String,
    valid: bool,
    held: bool,
    secondary: Option<String>,
    hint: Option<String>,
    error: String,
    above: bool,
    value: String,
    waiting: bool,
}
#[derive(Serialize)]
#[serde(tag = "type")]
struct HoldCommand {}
crate::instrument_view!(MultimeterLive, Live, HoldCommand, live);
fn live(view: &Live, send: Callback<HoldCommand>) -> Element {
    rsx! {
        div {class:"vi-screen",
            div {role:"status",class:"vi-status","data-state":"{view.state}",strong {"{view.state}"} span {"{view.detail}"}}
            button {r#type:"button",class:"vi-key",disabled:!view.valid,aria_pressed:"{view.held}",
                onclick:move |_|send.call(HoldCommand{}),span {class:"vi-lamp",aria_hidden:"true"} "Hold"}
            if view.above {small {"Above selected range"}}
            output {"{view.value}"}
            if let Some(secondary)=&view.secondary {strong {class:"dmm-secondary",aria_label:"Secondary reading","{secondary}"}}
            if view.waiting {small {"Waiting for two rising crossings · at least 8 samples per cycle"}}
            if let Some(hint)=&view.hint {small {aria_live:"polite","{hint}"}}
        }
        div {"data-rsx-slot":"math"}
        div {"data-rsx-slot":"acquisition"}
        if !view.error.is_empty() {span {role:"alert","{view.error}"}}
    }
}
mod acquisition;
mod math;
mod plot;
mod sensor;
mod tracer;
