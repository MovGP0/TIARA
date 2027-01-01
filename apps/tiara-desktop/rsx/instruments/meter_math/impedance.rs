use super::{Value, encode, json};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

#[derive(Deserialize, Serialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Device {
    Impedance,
    Lcr,
    Voltmeter,
    Ammeter,
}

#[derive(Deserialize)]
struct Identity {
    slot: u32,
    device: Device,
    label: Option<String>,
}

#[wasm_bindgen]
pub fn quick_meter_title(input: &str) -> Result<String, JsError> {
    let Identity {
        slot,
        device,
        label,
    } = serde_json::from_str(input)?;
    let name = label
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("Meter {slot}"));
    let (title, model) = match device {
        Device::Impedance => ("Impedance meter", "Ω"),
        Device::Lcr => ("LCR meter", "LCR"),
        Device::Voltmeter => ("Voltmeter", "V"),
        Device::Ammeter => ("Ammeter", "A"),
    };
    let close = if matches!(device, Device::Lcr) {
        "Close LCR meter"
    } else {
        "Close meter"
    };
    encode(&json!({
        "name":name, "label":format!("{title} {name}"),
        "model":format!("{model} · {slot}"),"closeLabel":format!("{close} {name}"),
    }))
}

#[derive(Deserialize, Serialize, Copy, Clone, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Wait {
    Armed,
    Tracking,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum State {
    Live,
    Connecting,
    Paused,
    Error,
    Disconnected,
    Ended,
}

#[derive(Deserialize)]
struct Query {
    #[serde(flatten)]
    panel: Panel,
    state: State,
    message: Option<String>,
    #[serde(default)]
    reading: Value,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum SampleEvent {
    Ignore,
    Track,
    Capture,
    Error { message: String },
}

impl Query {
    fn valid(&self) -> bool {
        if self.reading["sample"].as_f64() == Some(0.0) {
            return false;
        }
        let impedance = &self.reading["impedance"];
        match self.reading["type"].as_str() {
            Some("open" | "short") => true,
            Some("finite") if self.panel.dc() => impedance["real"].is_number(),
            Some("finite") => {
                impedance["magnitude"].as_f64().is_some_and(|v| v >= 0.0)
                    && impedance["phase"].is_number()
            }
            _ => false,
        }
    }

    fn next(&self) -> SampleEvent {
        if self.panel.waiting.is_none()
            || self.panel.held.is_null()
            || matches!(self.state, State::Connecting | State::Paused)
        {
            return SampleEvent::Ignore;
        }
        if matches!(self.state, State::Error) {
            return SampleEvent::Error {
                message: self.message.clone().unwrap_or_default(),
            };
        }
        if !matches!(self.state, State::Live) {
            return SampleEvent::Error {
                message: "Measurement interrupted. Check both terminals.".into(),
            };
        }
        let sample = &self.reading["sample"];
        let settled = self.reading["settled"].as_bool();
        if !self.valid()
            || sample
                .as_i64()
                .is_none_or(|id| id.unsigned_abs() > 9_007_199_254_740_991)
            || settled.is_none()
        {
            return SampleEvent::Error {
                message: "No valid impedance sample. Check both terminals and try Next again."
                    .into(),
            };
        }
        // Rebinding can reuse the held ID after a different unsettled sample.
        if matches!(self.panel.waiting, Some(Wait::Armed))
            && self.panel.held["instance"] == self.reading["instance"]
            && self.panel.held["sample"] == *sample
        {
            return SampleEvent::Ignore;
        }
        if settled == Some(true) {
            SampleEvent::Capture
        } else {
            SampleEvent::Track
        }
    }
}

#[derive(Deserialize, Serialize)]
struct Panel {
    settings: Value,
    held: Value,
    waiting: Option<Wait>,
    stopped: bool,
    error: String,
}

impl Panel {
    fn dc(&self) -> bool {
        self.settings["mode"] == "resistance"
    }

    fn release(&mut self) {
        self.held = Value::Null;
        self.waiting = None;
        self.error.clear();
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Initial {
    original: Value,
    settings: Value,
    supports_dc: bool,
    revision: u64,
}

#[wasm_bindgen]
pub fn impedance_start(input: &str) -> Result<String, JsError> {
    let initial: Initial = serde_json::from_str(input)?;
    let saved =
        initial.revision != 0 && (initial.supports_dc || initial.settings["mode"] != "resistance");
    encode(&Panel {
        settings: if saved {
            initial.settings
        } else {
            initial.original
        },
        held: Value::Null,
        waiting: None,
        stopped: false,
        error: String::new(),
    })
}

#[derive(Deserialize)]
enum MeterCommand {
    Toggle,
    Change(Value),
    Reset(Value),
    Hold,
    Next,
}

#[wasm_bindgen]
pub fn impedance_change(input: &str, command: &str, reading: &str) -> Result<String, JsError> {
    let mut panel: Panel = serde_json::from_str(input)?;
    match serde_json::from_str(command)? {
        MeterCommand::Toggle => {
            panel.release();
            panel.stopped = !panel.stopped;
        }
        MeterCommand::Change(settings) | MeterCommand::Reset(settings) => panel.settings = settings,
        MeterCommand::Hold if panel.held.is_null() => panel.held = serde_json::from_str(reading)?,
        MeterCommand::Hold => panel.release(),
        MeterCommand::Next => {
            panel.error.clear();
            panel.waiting = Some(Wait::Armed);
        }
    }
    encode(&panel)
}

#[wasm_bindgen]
pub fn impedance_sample(input: &str) -> Result<String, JsError> {
    let mut query: Query = serde_json::from_str(input)?;
    let held = !query.panel.held.is_null();
    let live = matches!(query.state, State::Live);
    let status = if held {
        "held"
    } else if live {
        "live"
    } else {
        "connecting"
    };
    let problem = if held {
        None
    } else if matches!(query.state, State::Error) {
        query.message.as_deref()
    } else if live && !query.valid() {
        Some("No impedance reading for this channel.")
    } else {
        None
    };
    let screen = json!({
        "state": status,
        "reading": if held { &query.panel.held } else if live { &query.reading } else { &Value::Null },
        "dc": (live || held) && query.panel.dc(),
        "waiting": query.panel.waiting.is_some(),
        "error": query.panel.error,
    });
    let issue = problem.map(|detail| json!({"detail":detail,"retry":!live}));
    let update = match query.next() {
        SampleEvent::Ignore => false,
        SampleEvent::Track => query.panel.waiting.replace(Wait::Tracking) != Some(Wait::Tracking),
        SampleEvent::Capture => {
            query.panel.held = query.reading;
            query.panel.waiting = None;
            true
        }
        SampleEvent::Error { message } => {
            query.panel.error = message;
            query.panel.waiting = None;
            true
        }
    };
    encode(&json!({"screen":screen, "issue":issue, "next":update.then_some(query.panel)}))
}

#[derive(Deserialize)]
struct SelectionQuery {
    id: u64,
    quick: Vec<Quick>,
    impedance: Vec<Schematic>,
    kind: Option<String>,
}

#[derive(Deserialize)]
struct Quick {
    id: u64,
    device: Device,
}

#[derive(Deserialize)]
struct Schematic {
    id: u64,
}

#[wasm_bindgen]
pub fn quick_meter_selection(input: &str) -> Result<Option<String>, JsError> {
    let query: SelectionQuery = serde_json::from_str(input)?;
    let id = query.id;
    let device = query
        .quick
        .iter()
        .find(|meter| meter.id == id)
        .map(|meter| meter.device)
        .or_else(|| {
            query
                .impedance
                .iter()
                .any(|meter| meter.id == id)
                .then_some(if query.kind.as_deref() == Some("LcrMeter") {
                    Device::Lcr
                } else {
                    Device::Impedance
                })
        });
    device
        .map(|device| encode(&json!({"id": id, "device": device})))
        .transpose()
}
