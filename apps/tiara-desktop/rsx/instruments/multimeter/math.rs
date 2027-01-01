use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

use super::{Mode, Operation, Reading, References, decimal, units};

#[derive(Deserialize)]
struct Statistics {
    count: usize,
    paused: bool,
    minimum: f64,
    average: f64,
    maximum: f64,
}

#[derive(Deserialize)]
struct Snapshot {
    refs: References,
    held: bool,
    secondary: Option<Mode>,
    reading: Option<Reading>,
    statistics: Option<Statistics>,
}

#[allow(
    clippy::struct_excessive_bools,
    reason = "Mode capabilities, reference capture and statistics are independent"
)]
struct Math {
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

impl Snapshot {
    fn display(&self) -> Math {
        let refs = &self.refs;
        let mode = refs.mode;
        let label = mode.unit();
        let reading = self.reading.as_ref();
        let result = refs.derive(reading);
        let display = match result {
            Ok(Some((value, unit))) if refs.operation == Operation::Relative => {
                units::reading(value, unit)
            }
            Ok(Some((value, unit))) if value.is_infinite() => format!("−∞ {unit}"),
            Ok(Some((value, unit))) => {
                let rounded = js_sys::Number::from(value)
                    .to_fixed(5)
                    .map_or(value, |n| super::numeric(&String::from(n)));
                format!("{} {unit}", decimal(rounded))
            }
            _ => "—".into(),
        };
        let stats = self.statistics.as_ref();
        let count = stats.map_or(0, |s| s.count);
        let values = stats.map_or([0.0; 3], |s| [s.minimum, s.average, s.maximum]);
        Math {
            held: self.held,
            alternate: self.secondary.is_some_and(|other| other != mode),
            secondary: self.secondary.is_some(),
            sensor: mode.dc() || mode == Mode::Resistance,
            voltage: mode.voltage(),
            display,
            can_capture: reading.and_then(|r| r.sample(mode)).is_some(),
            label: label.into(),
            verdict: refs.verdict(reading).into(),
            error: result.err().map(str::to_owned),
            count,
            stats: ["minimum", "average", "maximum"]
                .into_iter()
                .zip(values)
                .map(|(field, value)| {
                    (
                        field.into(),
                        if count == 0 {
                            "—".into()
                        } else {
                            units::reading(value, label)
                        },
                    )
                })
                .collect(),
            paused: stats.is_some_and(|s| s.paused),
            available: stats.is_some(),
        }
    }
}

enum EditCommand {
    OperationCommand { value: String },
    ReferenceCommand { field: &'static str, value: String },
    CaptureCommand,
    ClearCommand,
    StatisticsCommand { action: &'static str },
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum MathCommand {
    ChangeCommand { refs: References },
    StatisticsCommand { action: &'static str },
}

crate::instrument_view!(MeterMath, Snapshot, MathCommand, math);

fn math(snapshot: &Snapshot, emit: Callback<MathCommand>) -> Element {
    let view = snapshot.display();
    let refs = &snapshot.refs;
    let original = refs.clone();
    let sample = snapshot.reading.as_ref().and_then(|r| r.sample(refs.mode));
    let send = use_callback(move |command| {
        let mut refs = original.clone();
        match command {
            EditCommand::StatisticsCommand { action } => {
                return emit.call(MathCommand::StatisticsCommand { action });
            }
            EditCommand::OperationCommand { value } => {
                let Ok(operation) = Operation::deserialize(serde_json::Value::from(value)) else {
                    return;
                };
                refs.operation = operation;
            }
            EditCommand::ReferenceCommand { field, value } => match field {
                "zero" => refs.zero = value,
                "lower" => refs.lower = value,
                "upper" => refs.upper = value,
                "level" => refs.level = value,
                "resistance" => refs.resistance = value,
                _ => return,
            },
            EditCommand::CaptureCommand => {
                let Some(value) = sample else { return };
                refs.zero = decimal(value);
            }
            EditCommand::ClearCommand => {
                refs.zero.clear();
                refs.operation = Operation::Off;
            }
        }
        emit.call(MathCommand::ChangeCommand { refs });
    });
    controls(&view, refs, send)
}

fn controls(view: &Math, refs: &References, send: Callback<EditCommand>) -> Element {
    let relative = refs.operation == Operation::Relative;
    let operation = serde_json::to_value(refs.operation).unwrap_or_default();
    let operation = operation.as_str().unwrap_or_default();
    let content = match operation {
        "sensor" => rsx! {div {"data-rsx-slot":"sensor"}},
        "statistics" => rsx! {
            strong {aria_label:"Sample count","{view.count} samples"}
            dl {for (field,value) in &view.stats {div {dt {"{field}"} dd {"{value}"}}}}
            div {
                button {r#type:"button",class:"vi-key",disabled:view.held || !view.available,
                    onclick:{let action=if view.paused {"resume"}else{"pause"};move |_|send.call(EditCommand::StatisticsCommand{action})},
                    if view.paused {"Resume"}else{"Pause"}}
                button {r#type:"button",class:"vi-key",disabled:view.held || !view.available,
                    onclick:move |_|send.call(EditCommand::StatisticsCommand{action:"clear"}),"Clear"}
            }
        },
        "limits" => rsx! {
            strong {aria_label:"Limit result","{view.verdict}"}
            for (field,title,value) in [("lower","Lower",&refs.lower),("upper","Upper",&refs.upper)]{
                label {"{title} ({view.label})" input {r#type:"number",step:"any",value:"{value}",
                    oninput:move|e|send.call(EditCommand::ReferenceCommand{field,value:e.value()})}}
            }
            if view.verdict=="Invalid" {small {role:"alert","Enter both limits with the lower limit at or below the upper."}}
        },
        "off" => rsx! {},
        _ => rsx! {
            strong {aria_label:"Math reading",if relative {"REL "} "{view.display}"}
            if relative {
                label {"Reference ({view.label})" input {r#type:"number",step:"any",value:"{refs.zero}",
                    oninput:move|e|send.call(EditCommand::ReferenceCommand{field:"zero",value:e.value()})}}
                div {
                    button {r#type:"button",class:"vi-key",disabled:view.held || !view.can_capture,
                        onclick:move |_|send.call(EditCommand::CaptureCommand),"Capture"}
                    button {r#type:"button",class:"vi-key",disabled:view.held,onclick:move |_|send.call(EditCommand::ClearCommand),"Clear"}
                }
            }else{
                label {"Reference (Ω)" input {r#type:"number",step:"any",min:"2",max:"8000",value:"{refs.resistance}",
                    oninput:move|e|send.call(EditCommand::ReferenceCommand{field:"resistance",value:e.value()})}}
                if refs.operation == Operation::Db {
                    label {"Reference (dBm)" input {r#type:"number",step:"any",min:"-120",max:"120",value:"{refs.level}",
                        oninput:move|e|send.call(EditCommand::ReferenceCommand{field:"level",value:e.value()})}}
                }else{small {"Calculation only. Input load unchanged."}}
            }
            if let Some(message)=&view.error {small {role:"alert","{message}"}}
        },
    };
    rsx! {
        fieldset {class:"dmm-math",disabled:view.held,
            label {"Math"
                select {value:"{operation}",onchange:move|e|send.call(EditCommand::OperationCommand{value:e.value()}),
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
