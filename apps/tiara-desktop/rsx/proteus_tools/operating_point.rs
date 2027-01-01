use super::engineering;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(ProteusOperatingPoint, Snapshot, BiasCommand, render);

#[derive(Deserialize)]
struct Snapshot {
    busy: bool,
    error: String,
    values: Option<Vec<Option<f64>>>,
    net: Option<usize>,
    names: Vec<String>,
    blocked: bool,
    models: usize,
    required: Option<usize>,
    drives: usize,
    generators: usize,
    wipers: usize,
    pots: usize,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum BiasCommand {
    Solve,
    Trace { net: usize },
}

fn render(view: &Snapshot, send: Callback<BiasCommand>) -> Element {
    let reason = if view.blocked {
        "Resolve the remaining project issues before running DC."
    } else if Some(view.models) != view.required {
        "Confirm a model for each group."
    } else if view.drives != view.generators || view.wipers != view.pots {
        "Complete the source and wiper settings."
    } else {
        ""
    };
    let invalid = view.values.as_ref().is_some_and(|values| {
        values.len() != view.names.len() || values.iter().any(Option::is_none)
    });
    let error = if invalid {
        "Error: Missing or invalid net voltage."
    } else {
        &view.error
    };
    let values = view
        .values
        .as_deref()
        .filter(|_| !invalid)
        .unwrap_or_default();
    let status = if !reason.is_empty() {
        reason
    } else if values.is_empty() {
        "TIARA Spice uses the confirmed models and source settings."
    } else {
        "Voltages relative to GND · Select a net to trace its connections."
    };
    rsx! {
        section {
            aria_label:"DC operating point",
            class:"proteus-logic proteus-bias",
            div {class:"proteus-drive",
                button {
                    r#type:"button",
                    disabled:view.busy || !reason.is_empty(),
                    onclick:move |_|send.call(BiasCommand::Solve),
                    if view.busy {"Solving…"} else {"Run DC operating point"}
                }
                span {"{status}"}
            }
            if !error.is_empty() {p {role:"alert",class:"proteus-gap","{error}"}}
            if !values.is_empty() {
                div {
                    class:"proteus-drive proteus-voltages",
                    aria_live:"polite",
                    for (net,value) in values.iter().flatten().enumerate() {
                        button {
                            r#type:"button",
                            aria_pressed:view.net==Some(net),
                            onclick:move |_|send.call(BiasCommand::Trace{net}),
                            span {"{view.names[net]}"}
                            strong {{engineering(*value,"V")}}
                        }
                    }
                }
            }
        }
    }
}
