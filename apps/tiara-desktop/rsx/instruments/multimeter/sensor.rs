use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct Pair {
    input: String,
    quantity: String,
}
#[derive(Deserialize)]
struct Draft {
    name: String,
    unit: String,
    pairs: Vec<Pair>,
}
#[derive(Deserialize)]
struct Sensor {
    reading: String,
    selected: String,
    names: Vec<String>,
    edit: bool,
    draft: Draft,
    unit: String,
    active: bool,
    invalid: bool,
    error: String,
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum SensorCommand {
    RecallCommand {
        name: String,
    },
    NameCommand {
        value: String,
    },
    UnitCommand {
        value: String,
    },
    PairCommand {
        index: usize,
        column: &'static str,
        value: String,
    },
    RemoveCommand {
        index: usize,
    },
    AddCommand,
    SaveCommand,
    CancelCommand,
    EditCommand,
}
crate::instrument_view!(SensorConversion, Sensor, SensorCommand, sensor);

fn sensor(view: &Sensor, send: Callback<SensorCommand>) -> Element {
    let draft = &view.draft;
    rsx! {
        strong {aria_label:"Sensor reading","{view.reading}"}
        label {"Saved sensor"
            select {value:"{view.selected}",onchange:move |e|send.call(SensorCommand::RecallCommand{name:e.value()}),
                option {value:"","New sensor"}
                for name in &view.names {option {value:"{name}",selected:name==&view.selected,"{name}"}}
            }
        }
        if view.edit {
            small {"Linear interpolation · preview"}
            label {"Sensor name" input {maxlength:"48",value:"{draft.name}",oninput:move |e|send.call(SensorCommand::NameCommand{value:e.value()})}}
            label {"Output unit" input {placeholder:"°C",value:"{draft.unit}",oninput:move |e|send.call(SensorCommand::UnitCommand{value:e.value()})}}
            div {class:"dmm-pairs",
                span {"Measured ({view.unit})"} span {"Quantity"} span {}
                for (index,pair) in draft.pairs.iter().enumerate(){
                    div {
                        input {r#type:"number",step:"any",aria_label:"Measured {index+1}",value:"{pair.input}",
                            oninput:move |e|send.call(SensorCommand::PairCommand{index,column:"input",value:e.value()})}
                        input {r#type:"number",step:"any",aria_label:"Quantity {index+1}",value:"{pair.quantity}",
                            oninput:move |e|send.call(SensorCommand::PairCommand{index,column:"quantity",value:e.value()})}
                        button {r#type:"button",aria_label:"Remove pair {index+1}",disabled:draft.pairs.len()<=2,
                            onclick:move |_|send.call(SensorCommand::RemoveCommand{index}),"×"}
                    }
                }
            }
            button {r#type:"button",class:"vi-key",onclick:move |_|send.call(SensorCommand::AddCommand),"Add pair"}
            div {
                button {r#type:"button",class:"vi-key",disabled:view.invalid,onclick:move |_|send.call(SensorCommand::SaveCommand),"Save"}
                if view.active {button {r#type:"button",class:"vi-key",onclick:move |_|send.call(SensorCommand::CancelCommand),"Cancel"}}
            }
            small {class:"dmm-sensor-help","DCV, DCI and two-wire Ω only. Frequency, four-wire, thermocouple and nonlinear conversion are unavailable."}
        }else{button {r#type:"button",class:"vi-key",onclick:move |_|send.call(SensorCommand::EditCommand),"Edit sensor"}}
        if !view.error.is_empty() {small {role:"alert","{view.error}"}}
    }
}
