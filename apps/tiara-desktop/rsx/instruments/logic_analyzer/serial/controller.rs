use super::{Action, Event, Serial, Snapshot, render};
use crate::instruments::{
    logic_analyzer::{PanelCommand, Snapshot as Analyzer},
    power_math::decoder::{
        serial_bounds, serial_conditions, serial_details, serial_protocols, serial_qualifiers,
    },
};
use dioxus::prelude::*;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use wasm_bindgen::UnwrapThrowExt;

const LANES: [&str; 9] = [
    "clock", "data", "mosi", "miso", "select", "ws", "rx", "tx", "input",
];

struct Catalog {
    protocols: Vec<(String, String, Value)>,
    conditions: BTreeMap<String, String>,
}

impl Catalog {
    fn new() -> Self {
        let protocols = serde_json::from_str(&serial_protocols().unwrap_throw()).unwrap_throw();
        let entries: Vec<(String, String)> =
            serde_json::from_str(&serial_conditions().unwrap_throw()).unwrap_throw();
        Self {
            protocols,
            conditions: entries.into_iter().collect(),
        }
    }

    fn serial(&self, settings: &Value) -> Serial {
        let bus = &settings["bus"];
        let on = text(&settings["on"]);
        let used = LANES
            .iter()
            .filter_map(|&key| usize::try_from(bus[key].as_u64()?).ok())
            .collect();
        let name = self
            .protocols
            .iter()
            .find(|(key, _, _)| bus["protocol"] == key.as_str())
            .map_or("", |(_, name, _)| name.as_str());
        let limits = serial_bounds(&settings.to_string()).unwrap_throw();
        Serial {
            bus: serde_json::from_value(bus.clone()).unwrap_throw(),
            summary: format!("{name} · {}", self.conditions[on]),
            on: on.into(),
            compare: text(&settings["compare"]).into(),
            value: settings["value"].as_f64().unwrap_or_default(),
            min: limits[0],
            max: limits[1],
            qualifiers: qualifiers(bus)
                .into_iter()
                .map(|key| {
                    let label = self.conditions[&key].clone();
                    (key, label)
                })
                .collect(),
            used,
        }
    }

    fn apply(&self, model: &Analyzer, action: Action) -> Option<PanelCommand> {
        let serial = match action {
            Action::ProtocolCommand { protocol } => {
                if protocol.is_empty() {
                    return Some(PanelCommand::DisableSerialCommand);
                }
                let (_, _, bus) = self
                    .protocols
                    .iter()
                    .find(|(name, _, _)| *name == protocol)?;
                json!({"bus":bus,"on":"observe","compare":"equal","value":0})
            }
            Action::AssignCommand { key, lane } => {
                let mut next = model.serial.clone()?;
                let bus = &mut next["bus"];
                let field = json!(key);
                let key = text(&field);
                let value = json!(lane);
                if lane.is_some()
                    && let Some(other) = LANES.into_iter().find(|&k| bus[k] == value)
                {
                    bus[other] = bus[key].clone();
                }
                bus[key] = value;
                normalize(next)
            }
            Action::ConfigureCommand { patch } => {
                let mut next = model.serial.clone()?;
                for (key, value) in json!(patch).as_object()? {
                    // Protocol widths are integral on the decoder wire.
                    next["bus"][key] = value
                        .as_f64()
                        .filter(|n| n.fract() == 0.0)
                        .and_then(|n| n.to_string().parse::<i64>().ok())
                        .map_or_else(|| value.clone(), Value::from);
                }
                normalize(next)
            }
            Action::ArmCommand { on } => {
                json!({"bus":model.serial.as_ref()?["bus"],"on":on,"compare":"equal","value":0})
            }
            Action::CompareCommand { compare } => {
                let mut next = model.serial.clone()?;
                next["compare"] = json!(compare);
                next
            }
            Action::ValueCommand { value } => {
                let mut next = model.serial.clone()?;
                next["value"] = json!(value);
                next
            }
            Action::LocateCommand { at } => return model.locate(at),
            Action::PageCommand { .. } => return None,
        };
        Some(PanelCommand::ConfigureCommand {
            patch: json!({"serial":serial}),
        })
    }
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}

fn qualifiers(bus: &Value) -> Vec<String> {
    serde_json::from_str(&serial_qualifiers(&bus.to_string()).unwrap_throw()).unwrap_throw()
}

fn normalize(mut settings: Value) -> Value {
    let limits = serial_bounds(&settings.to_string()).unwrap_throw();
    let value = settings["value"].as_f64().unwrap_or_default();
    if !qualifiers(&settings["bus"])
        .iter()
        .any(|key| settings["on"] == key.as_str())
    {
        settings["on"] = json!("observe");
        settings["value"] = json!(0);
    } else if value < limits[0] || value > limits[1] {
        settings["value"] = json!(0);
    }
    settings
}

fn event(item: &Value) -> Event {
    Event {
        start: item["startPs"].as_f64().unwrap_or_default(),
        end: item["endPs"].as_f64().unwrap_or_default(),
        kind: text(&item["kind"]).into(),
        details: serial_details(&item.to_string()).unwrap_throw(),
        status: item["error"].as_str().unwrap_or("OK").into(),
    }
}

pub(in crate::instruments::logic_analyzer) fn panel(
    model: &Analyzer,
    reply: Callback<PanelCommand>,
) -> (Element, Option<String>) {
    let source = use_context::<Signal<Analyzer>>();
    let catalog = use_signal(Catalog::new);
    let mut offset = use_signal(|| 0_usize);
    let send = use_callback(move |action| {
        if let Action::PageCommand { offset: page } = action {
            offset.set(page);
            return;
        }
        if !matches!(action, Action::LocateCommand { .. }) {
            offset.set(0);
        }
        let response = catalog.peek().apply(&source.peek(), action);
        if let Some(command) = response {
            reply.call(command);
        }
    });
    let catalog = catalog.read();
    let serial = model.serial.as_ref().map(|s| catalog.serial(s));
    let summary = serial
        .as_ref()
        .filter(|s| s.on != "observe")
        .map(|s| s.summary.clone());
    let missing = serial
        .iter()
        .flat_map(|s| s.used.iter().copied())
        .filter(|&i| !model.links.contains(&i) || !model.channels.get(i).is_some_and(|c| c.enabled))
        .map(|i| format!("D{i}"))
        .collect::<Vec<_>>()
        .join(", ");
    let events = model
        .capture
        .as_ref()
        .map_or(&[][..], |c| c.events.as_slice());
    let count = events.len();
    let start = if offset() < count { offset() } else { 0 };
    let view = Snapshot {
        disabled: model.mode.is_none(),
        protocols: catalog
            .protocols
            .iter()
            .map(|(key, name, _)| (key.clone(), name.clone()))
            .collect(),
        serial,
        missing,
        start,
        count,
        captured: model.capture.is_some(),
        events: events.iter().skip(start).take(32).map(event).collect(),
    };
    (render(&view, send), summary)
}
