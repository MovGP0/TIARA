//! Shared state for the DC supply and electronic load. React hosts native
//! subscriptions and passes acknowledgements back to this reducer.
mod clock;
mod threshold;

pub(super) use threshold::Protection;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;
use wasm_bindgen::prelude::*;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Device {
    Supply,
    Load,
}

#[derive(Serialize)]
struct Leads {
    positive: &'static str,
    reference: &'static str,
}

#[derive(Serialize)]
struct LayoutResponse {
    name: &'static str,
    supply: bool,
    probes: Vec<Leads>,
}

#[wasm_bindgen]
pub fn power_panel_layout(device: &str) -> Result<String, JsError> {
    let device: Device = serde_json::from_str(device)?;
    let (name, supply, count) = match device {
        Device::Supply => ("DC power supply", true, 3),
        Device::Load => ("Electronic load", false, 2),
    };
    let probes = (0..count)
        .map(|index| Leads {
            positive: "",
            reference: if supply || index == 0 { "ground" } else { "" },
        })
        .collect();
    Ok(serde_json::to_string(&LayoutResponse {
        name,
        supply,
        probes,
    })?)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WiringQuery {
    channels: Vec<usize>,
    probes: usize,
    pins: Option<usize>,
    #[serde(default)]
    remote_sense: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WiringResponse {
    outputs: Vec<bool>,
    connected: bool,
    missing_sense: bool,
    legacy: bool,
}

#[wasm_bindgen]
pub fn power_panel_wiring(query: &str) -> Result<String, JsError> {
    let query: WiringQuery = serde_json::from_str(query)?;
    let missing_sense = query.remote_sense && !query.channels.contains(&2);
    let response = WiringResponse {
        outputs: (1..=query.probes)
            .map(|i| query.channels.contains(&i))
            .collect(),
        connected: query.channels.contains(&1) && !missing_sense,
        missing_sense,
        legacy: query.pins.is_some_and(|count| count < 4),
    };
    Ok(serde_json::to_string(&response)?)
}

// Only settings and clock actions need local pending state. All other power
// actions pass straight through to the instrument service.
#[derive(Deserialize)]
#[serde(untagged)]
enum PowerCommand {
    Edit {
        settings: Value,
    },
    Pause {
        #[serde(rename = "clockPaused")]
        _paused: bool,
    },
    Advance {
        #[serde(rename = "advancePs")]
        _delta: serde::de::IgnoredAny,
    },
    Other(serde::de::IgnoredAny),
}

#[derive(Deserialize)]
#[serde(tag = "type")]
enum PanelEvent {
    SelectChannel { index: usize },
    Reconnect,
    Retry,
    Submit { command: PowerCommand },
    Finished { token: u32, error: Option<String> },
}

#[derive(Default, Serialize, Deserialize)]
struct PanelState {
    selected: usize,
    retry: u32,
    error: String,
    draft: Option<Value>,
    sequence: u32,
    edits: BTreeSet<u32>,
    clock: Option<u32>,
}

#[derive(Serialize)]
struct PanelResponse {
    state: PanelState,
    token: Option<u32>,
    save: bool,
}

impl PanelState {
    fn apply(mut self, event: PanelEvent) -> PanelResponse {
        let mut token = None;
        let mut save = false;
        match event {
            PanelEvent::SelectChannel { index } => self.selected = index,
            PanelEvent::Reconnect => self.error.clear(),
            PanelEvent::Retry => self.retry = self.retry.wrapping_add(1),
            PanelEvent::Submit { command } => {
                self.sequence = self.sequence.wrapping_add(1);
                token = Some(self.sequence);
                match command {
                    PowerCommand::Edit { settings } => {
                        self.edits.insert(self.sequence);
                        self.draft = Some(settings);
                    }
                    PowerCommand::Pause { .. } | PowerCommand::Advance { .. } => {
                        if self.clock.is_some() {
                            token = None;
                        } else {
                            self.clock = token;
                        }
                    }
                    PowerCommand::Other(_) => {}
                }
            }
            PanelEvent::Finished { token: ack, error } => {
                if self.clock == Some(ack) {
                    self.clock = None;
                }
                if self.edits.remove(&ack) {
                    save = error.is_none();
                    if self.edits.is_empty() {
                        self.draft = None;
                    }
                }
                self.error = error.unwrap_or_default();
            }
        }
        PanelResponse {
            state: self,
            token,
            save,
        }
    }
}

#[wasm_bindgen]
pub fn power_panel_event(state: Option<String>, event: &str) -> Result<String, JsError> {
    let state: PanelState = state
        .map(|json| serde_json::from_str(&json))
        .transpose()?
        .unwrap_or_default();
    Ok(serde_json::to_string(
        &state.apply(serde_json::from_str(event)?),
    )?)
}
