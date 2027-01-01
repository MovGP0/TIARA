use super::{Part, TraceCommand};
use dioxus::prelude::*;
use serde::Deserialize;
use std::collections::HashMap;

crate::instrument_view!(ProteusModelRequirements, Snapshot, TraceCommand, render);

#[derive(Deserialize)]
struct Terminal {
    role: String,
    contact: Option<usize>,
    shared: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Unit {
    device: usize,
    package: String,
    primitive: String,
    declared_order: bool,
    pins: Vec<Terminal>,
}

#[derive(Deserialize)]
#[serde(tag = "source", rename_all = "camelCase")]
enum Origin {
    Spice { library: String },
    Proteus { kind: String },
}

#[derive(Deserialize)]
struct Group {
    name: String,
    #[serde(flatten)]
    origin: Origin,
    units: Vec<Unit>,
}

#[derive(Deserialize)]
struct Snapshot {
    groups: Vec<Group>,
    devices: Vec<Part>,
    nets: Vec<String>,
    net: Option<usize>,
    selections: HashMap<usize, serde_json::Value>,
}

fn render(view: &Snapshot, send: Callback<TraceCommand>) -> Element {
    let count = view.groups.len();
    let confirmed = (0..count)
        .filter(|i| view.selections.contains_key(i))
        .count();
    rsx! {
        section {
            class:"proteus-logic proteus-models",
            aria_label:"External models",
            strong {"External models · {count}"}
            p {"{confirmed} of {count} confirmed. Expand a model to trace pins or choose a library. Selections last until you close this dialog."}
            for (i,group) in view.groups.iter().enumerate() {
                details {
                    key:"{i}",
                    summary {
                        span {"{group.name}"}
                        span {
                            match &group.origin {
                                Origin::Spice{library}=>rsx!{"SPICE library · {library}"},
                                Origin::Proteus{kind}=>rsx!{"Proteus type · {kind}"},
                            }
                        }
                        span {
                            for (index,unit) in group.units.iter().enumerate() {
                                if index>0 {", "}
                                "{view.devices[unit.device].label()}"
                            }
                        }
                    }
                    div {"data-rsx-slot":"{i}"}
                    for unit in &group.units {
                        {unit_panel(view,unit,send)}
                    }
                }
            }
        }
    }
}

fn unit_panel(view: &Snapshot, unit: &Unit, send: Callback<TraceCommand>) -> Element {
    let part = &view.devices[unit.device];
    rsx! {
        div {class:"proteus-model-unit",
            div {
                strong {"{part.label()} · {part.device}"}
                " · {unit.package} · {unit.primitive}"
                span {
                    if unit.declared_order {"SPICE pin order"} else {"Symbol pins · model order unknown"}
                }
            }
            div {class:"proteus-drive",
                for pin in &unit.pins {
                    {terminal(view,part,pin,send)}
                }
            }
        }
    }
}

fn terminal(view: &Snapshot, part: &Part, pin: &Terminal, send: Callback<TraceCommand>) -> Element {
    let contact = pin.contact.and_then(|i| part.pins.get(i));
    let role = if pin.role.is_empty() {
        "Unknown"
    } else {
        &pin.role
    };
    let label = contact
        .filter(|p| !p.number.is_empty())
        .map_or_else(|| role.to_owned(), |p| format!("{role} ({})", p.number));
    let Some(net) = contact.and_then(|p| p.net) else {
        let reason = if contact.is_some() {
            "Unconnected"
        } else {
            "Unresolved"
        };
        return rsx! {span {class:"proteus-gap","{label} · {reason}"}};
    };
    let name = view
        .nets
        .get(net)
        .filter(|s| !s.is_empty())
        .map_or_else(|| format!("#{}", net + 1), |s| format!("#{} {s}", net + 1));
    let suffix = if pin.shared { " shared" } else { "" };
    rsx! {
        button {
            r#type:"button",
            aria_pressed:view.net==Some(net),
            aria_label:"{part.reference} {label} on {name}{suffix}",
            onclick:move |_|send.call(TraceCommand{net}),
            "{label} → {name}"
            if pin.shared {small {"Shared"}}
        }
    }
}
