use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Amplifier {
    source: String,
    model: String,
    positive: String,
    negative: String,
    output: String,
    positive_rail: Option<String>,
    negative_rail: Option<String>,
    supply: Option<String>,
}

#[derive(Deserialize)]
struct Snapshot {
    id: String,
    model: Amplifier,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
enum Field {
    Model,
    Positive,
    Negative,
    Output,
    PositiveRail,
    NegativeRail,
    Supply,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum ModelCommand {
    Import,
    Change { field: Field, value: String },
    Terminals { supply: Option<&'static str> },
}

crate::instrument_view!(FilterSpiceModel, Snapshot, ModelCommand, render);
type SendCommand = Callback<ModelCommand>;

// Completion hints only. The native parser verifies the full subcircuit and mapping.
fn declarations(source: &str) -> Vec<(String, Vec<String>)> {
    let mut joined = String::new();
    for (index, line) in source.lines().enumerate() {
        if index > 0
            && let Some(rest) = line.trim_start_matches([' ', '\t']).strip_prefix('+')
        {
            joined.push(' ');
            joined.push_str(rest);
        } else {
            joined.push('\n');
            joined.push_str(line);
        }
    }
    let mut order = Vec::new();
    let mut headers = HashMap::new();
    for line in joined.lines() {
        let header = line.split([';', '$']).next().unwrap_or_default();
        let mut tokens = header
            .split(|c: char| c.is_whitespace() || matches!(c, ',' | '(' | ')'))
            .filter(|part| !part.is_empty());
        let (Some(directive), Some(name)) = (tokens.next(), tokens.next()) else {
            continue;
        };
        if !directive.eq_ignore_ascii_case(".subckt") {
            continue;
        }
        let pins: Vec<String> = tokens
            .take_while(|part| {
                let lower = part.to_ascii_lowercase();
                !lower.starts_with("params:")
                    && !lower.starts_with("optional:")
                    && !lower.contains('=')
            })
            .map(str::to_owned)
            .collect();
        if headers.insert(name, pins).is_none() {
            order.push(name);
        }
    }
    order
        .into_iter()
        .map(|name| (name.to_owned(), headers.remove(name).unwrap_or_default()))
        .collect()
}

fn field(label: &str, key: Field, value: &str, list: Option<&str>, send: SendCommand) -> Element {
    rsx! {
        label {
            "{label}"
            input {
                list,
                spellcheck: list.map(|_| "false"),
                value,
                oninput: move |event| send.call(ModelCommand::Change { field:key,value:event.value() }),
            }
        }
    }
}

fn mappings(model: &Amplifier, id: &str, send: SendCommand) -> Element {
    let names = format!("{id}-names");
    let pins = format!("{id}-pins");
    let headers = declarations(&model.source);
    let selected = headers.iter().find(|(name, _)| name == &model.model);
    let rails = model.supply.is_some();
    rsx! {
        datalist {
            id: "{names}",
            for (name,_) in &headers {
                option { value: "{name}" }
            }
        }
        datalist {
            id: "{pins}",
            if let Some((_,terminals))=selected {
                for name in terminals {
                    option { value: "{name}" }
                }
            }
        }
        {field("Subcircuit name",Field::Model,&model.model,Some(&names),send)}
        label {
            "Terminals"
            select {
                value: if rails { "5" } else { "3" },
                onchange: move |event| send.call(ModelCommand::Terminals {
                    supply: (event.value()=="5").then_some("15"),
                }),
                option {
                    value: "3",
                    selected: !rails,
                    "3 pins"
                }
                option {
                    value: "5",
                    selected: rails,
                    "5 pins with supply"
                }
            }
        }
        p { "Assign a distinct terminal name or number from the declaration to each role." }
        {field("Non-inverting (+)",Field::Positive,&model.positive,Some(&pins),send)}
        {field("Inverting (−)",Field::Negative,&model.negative,Some(&pins),send)}
        {field("Output",Field::Output,&model.output,Some(&pins),send)}
        if let Some(supply)=&model.supply {
            {field("Supply (±V)",Field::Supply,supply,None,send)}
            {field("Positive rail",Field::PositiveRail,model.positive_rail.as_deref().unwrap_or_default(),Some(&pins),send)}
            {field("Negative rail",Field::NegativeRail,model.negative_rail.as_deref().unwrap_or_default(),Some(&pins),send)}
        }
    }
}

fn render(view: &Snapshot, send: SendCommand) -> Element {
    rsx! {
        section {
            class: "filter-spice filter-inputs",
            aria_label: "Op-amp mapping",
            div {
                class: "filter-tools",
                strong { "SPICE op-amp" }
                div { "data-rsx-slot": "file" }
                button {
                    r#type: "button",
                    onclick: move |_| send.call(ModelCommand::Import),
                    "Import SPICE…"
                }
            }
            p { "Paste a self-contained .SUBCKT or import up to 64 KiB of UTF-8 text. Settings and generated circuits include the source." }
            div { "data-rsx-slot": "source" }
            {mappings(&view.model,&view.id,send)}
        }
    }
}
