use super::connections::{Channel, Port, Terminal};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

const DATA: usize = 16;
const WITH_CLOCKS: usize = DATA + 2;

#[derive(Deserialize)]
struct Pins {
    id: u32,
    pins: Vec<Option<String>>,
}

#[derive(Serialize)]
struct Projection {
    leads: Vec<Option<Terminal>>,
    channels: Vec<Channel>,
    fixed: usize,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "type")]
enum LogicCommand {
    ConnectCommand {
        index: usize,
        terminal: Option<Terminal>,
    },
}

// Pattern voltage outputs have their own patch. Analyzer mode switches
// reuse the same data inputs, with ground as the voltage reference.
#[wasm_bindgen]
pub struct LogicPatches {
    data: Vec<Option<Terminal>>,
    voltage: Vec<Option<Terminal>>,
}

#[wasm_bindgen]
impl LogicPatches {
    #[wasm_bindgen(constructor)]
    pub fn new(clocks: bool) -> Self {
        Self {
            data: vec![None; if clocks { WITH_CLOCKS } else { DATA }],
            voltage: vec![None; WITH_CLOCKS],
        }
    }

    pub fn connect(&mut self, voltage: bool, input: &str) -> Result<(), JsError> {
        let LogicCommand::ConnectCommand { index, terminal } = serde_json::from_str(input)?;
        let patch = if voltage && self.data.len() == WITH_CLOCKS {
            &mut self.voltage
        } else {
            &mut self.data
        };
        if let Some(slot) = patch.get_mut(index) {
            *slot = terminal;
        }
        Ok(())
    }

    pub fn project(&self, voltage: bool, unit: &str) -> Result<String, JsError> {
        let mut leads = if voltage && self.data.len() == WITH_CLOCKS {
            self.voltage.clone()
        } else {
            self.data.clone()
        };
        let mut fixed = 0;
        if let Some(Pins { id, pins }) = serde_json::from_str(unit)? {
            fixed = pins.len();
            leads.resize(leads.len().max(fixed), None);
            for (lead, name) in leads.iter_mut().zip(pins) {
                *lead = name.map(|name| Terminal::Pin { part: id, name });
            }
        }
        let channels = leads
            .iter()
            .enumerate()
            .filter_map(|(index, lead)| {
                let terminal = lead.clone()?;
                Some(Channel {
                    number: index + 1,
                    port: if voltage {
                        Port::Voltage {
                            leads: [terminal, Terminal::Ground],
                        }
                    } else {
                        Port::Logic { terminal }
                    },
                })
            })
            .collect();
        Ok(serde_json::to_string(&Projection {
            leads,
            channels,
            fixed,
        })?)
    }
}

#[derive(Deserialize)]
struct Choice {
    #[serde(alias = "label")]
    name: String,
    terminal: Terminal,
}

#[derive(Deserialize)]
struct Logic {
    index: usize,
    fixed: usize,
    output: bool,
    current: Option<Terminal>,
    targets: Option<Vec<Choice>>,
    nodes: Vec<Choice>,
}

crate::instrument_view!(LogicLead, Logic, LogicCommand, logic);

fn key(terminal: &Terminal) -> String {
    serde_json::to_string(terminal).unwrap_or_default()
}

fn logic(s: &Logic, send: Callback<LogicCommand>) -> Element {
    let index = s.index;
    let label = if index < DATA {
        format!("D{index}")
    } else {
        format!("C{}", index - DATA)
    };
    if index < s.fixed {
        return super::port(&label, s.current.is_some());
    }
    let output = s.output || s.targets.is_some();
    let caption = format!("{label} {}", if output { "output" } else { "probe" });
    let choices: Vec<_> = s
        .targets
        .as_ref()
        .unwrap_or(&s.nodes)
        .iter()
        .filter(|item| s.targets.is_some() || !matches!(item.terminal, Terminal::Ground))
        .map(|item| (key(&item.terminal), item.name.clone()))
        .collect();
    let current = s.current.as_ref().map_or_else(String::new, key);
    super::terminal(
        &caption,
        &caption,
        &current,
        &choices,
        "Unavailable",
        move |id| {
            send.call(LogicCommand::ConnectCommand {
                index,
                terminal: serde_json::from_str(&id).ok(),
            });
        },
    )
}
