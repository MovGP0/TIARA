use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct References {
    operation: String,
    lower: String,
    upper: String,
    zero: String,
    resistance: String,
    level: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Mode capabilities, reference capture and statistics are independent"
)]
struct Math {
    refs: References,
    held: bool,
    alternate: bool,
    secondary: bool,
    sensor: bool,
    voltage: bool,
    display: String,
    can_capture: bool,
    label: String,
    verdict: String,
    error: Option<String>,
    count: usize,
    stats: Vec<(String, String)>,
    paused: bool,
    available: bool,
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum MathCommand {
    OperationCommand { value: String },
    ReferenceCommand { field: &'static str, value: String },
    CaptureCommand,
    ClearCommand,
    StatisticsCommand { action: &'static str },
}
crate::instrument_view!(MeterMath, Math, MathCommand, math);
fn math(view: &Math, send: Callback<MathCommand>) -> Element {
    let refs = &view.refs;
    let relative = refs.operation == "relative";
    let content = match refs.operation.as_str() {
        "sensor" => rsx! {div {"data-rsx-slot":"sensor"}},
        "statistics" => rsx! {
            strong {aria_label:"Sample count","{view.count} samples"}
            dl {for (field,value) in &view.stats {div {dt {"{field}"} dd {"{value}"}}}}
            div {
                button {r#type:"button",class:"vi-key",disabled:view.held || !view.available,
                    onclick:{let action=if view.paused {"resume"}else{"pause"};move |_|send.call(MathCommand::StatisticsCommand{action})},
                    if view.paused {"Resume"}else{"Pause"}}
                button {r#type:"button",class:"vi-key",disabled:view.held || !view.available,
                    onclick:move |_|send.call(MathCommand::StatisticsCommand{action:"clear"}),"Clear"}
            }
        },
        "limits" => rsx! {
            strong {aria_label:"Limit result","{view.verdict}"}
            for (field,title,value) in [("lower","Lower",&refs.lower),("upper","Upper",&refs.upper)]{
                label {"{title} ({view.label})" input {r#type:"number",step:"any",value:"{value}",
                    oninput:move|e|send.call(MathCommand::ReferenceCommand{field,value:e.value()})}}
            }
            if view.verdict=="Invalid" {small {role:"alert","Enter both limits with the lower limit at or below the upper."}}
        },
        "off" => rsx! {},
        _ => rsx! {
            strong {aria_label:"Math reading",if relative {"REL "} "{view.display}"}
            if relative {
                label {"Reference ({view.label})" input {r#type:"number",step:"any",value:"{refs.zero}",
                    oninput:move|e|send.call(MathCommand::ReferenceCommand{field:"zero",value:e.value()})}}
                div {
                    button {r#type:"button",class:"vi-key",disabled:view.held || !view.can_capture,
                        onclick:move |_|send.call(MathCommand::CaptureCommand),"Capture"}
                    button {r#type:"button",class:"vi-key",disabled:view.held,onclick:move |_|send.call(MathCommand::ClearCommand),"Clear"}
                }
            }else{
                label {"Reference (Ω)" input {r#type:"number",step:"any",min:"2",max:"8000",value:"{refs.resistance}",
                    oninput:move|e|send.call(MathCommand::ReferenceCommand{field:"resistance",value:e.value()})}}
                if refs.operation=="dB" {
                    label {"Reference (dBm)" input {r#type:"number",step:"any",min:"-120",max:"120",value:"{refs.level}",
                        oninput:move|e|send.call(MathCommand::ReferenceCommand{field:"level",value:e.value()})}}
                }else{small {"Calculation only. Input load unchanged."}}
            }
            if let Some(message)=&view.error {small {role:"alert","{message}"}}
        },
    };
    rsx! {
        fieldset {class:"dmm-math",disabled:view.held,
            label {"Math"
                select {value:"{refs.operation}",onchange:move|e|send.call(MathCommand::OperationCommand{value:e.value()}),
                    option {value:"off","Off"} option {value:"relative","REL"}
                    option {value:"statistics",disabled:view.alternate,"Statistics"}
                    option {value:"limits",disabled:view.secondary,"Pass / Fail"}
                    option {value:"sensor",disabled:view.alternate || !view.sensor,"Sensor"}
                    if !view.alternate && view.voltage {option {value:"dBm","dBm"} option {value:"dB","dB"}}
                }
            }
            {content}
        }
    }
}
