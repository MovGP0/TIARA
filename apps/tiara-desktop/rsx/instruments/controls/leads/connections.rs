use super::Probe;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use wasm_bindgen::prelude::*;

#[derive(Deserialize)]
struct Sheet {
    parts: Vec<Part>,
    wires: Vec<(u32, String)>,
    names: Vec<(Option<u32>, String)>,
}

#[derive(Deserialize)]
struct Part {
    id: u32,
    kind: String,
    #[serde(default)]
    label: Option<String>,
    pins: Vec<String>,
    #[serde(default)]
    hidden: bool,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
pub(super) enum Terminal {
    Ground,
    Pin { part: u32, name: String },
    Wire(u32),
}

#[derive(Serialize)]
struct Node {
    label: String,
    terminal: Terminal,
}

fn pin_key(part: u32, name: &str) -> String {
    format!("pin/{part}/{name}")
}

#[wasm_bindgen]
pub fn instrument_connections(input: &str) -> Result<String, JsError> {
    let sheet: Sheet = serde_json::from_str(input)?;
    let mut nodes = vec![(
        "ground".to_owned(),
        Node {
            label: "Ground".into(),
            terminal: Terminal::Ground,
        },
    )];
    for part in sheet.parts.into_iter().filter(|part| !part.hidden) {
        let label = part
            .label
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("{} #{}", part.kind, part.id));
        for name in part.pins {
            nodes.push((
                pin_key(part.id, &name),
                Node {
                    label: format!("{label} · {name}"),
                    terminal: Terminal::Pin {
                        part: part.id,
                        name,
                    },
                },
            ));
        }
    }
    // A wire can appear under multiple aliases. Prefer its first sheet label.
    let names: HashMap<_, _> = sheet.names.into_iter().rev().collect();
    for (id, kind) in sheet.wires {
        if kind == "Wire" {
            let label = names.get(&Some(id)).filter(|s| !s.is_empty()).map_or_else(
                || format!("Wire {id}"),
                |name| format!("{name} · Wire {id}"),
            );
            nodes.push((
                format!("wire/{id}"),
                Node {
                    label,
                    terminal: Terminal::Wire(id),
                },
            ));
        }
    }
    Ok(serde_json::to_string(&nodes)?)
}

#[wasm_bindgen]
pub fn placed_leads(id: u32, pins: &str, count: usize) -> Result<String, JsError> {
    let names: Vec<Option<String>> = serde_json::from_str(pins)?;
    let pin = |index: usize| {
        names
            .get(index)
            .and_then(Option::as_ref)
            .map_or_else(String::new, |name| pin_key(id, name))
    };
    let probes: Vec<_> = (0..count)
        .map(|i| Probe {
            positive: pin(i * 2),
            reference: pin(i * 2 + 1),
        })
        .collect();
    Ok(serde_json::to_string(&probes)?)
}

#[derive(Serialize)]
pub(super) struct Channel {
    pub(super) number: usize,
    pub(super) port: Port,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub(super) enum Port {
    Voltage { leads: [Terminal; 2] },
    Logic { terminal: Terminal },
}

#[wasm_bindgen]
pub fn voltage_channels(input: &str) -> Result<String, JsError> {
    let pairs: Vec<[Option<Terminal>; 2]> = serde_json::from_str(input)?;
    let channels: Vec<_> = pairs
        .into_iter()
        .enumerate()
        .filter_map(|(index, [positive, reference])| {
            Some(Channel {
                number: index + 1,
                port: Port::Voltage {
                    leads: [positive?, reference?],
                },
            })
        })
        .collect();
    Ok(serde_json::to_string(&channels)?)
}
