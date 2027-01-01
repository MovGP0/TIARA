use super::bench::Settings;
use super::{Mode, Operation, Reading, References, encode, json, units};
use serde::Deserialize;
use wasm_bindgen::prelude::*;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Continuity {
    connected: bool,
    test_volts: f64,
}

#[derive(Deserialize)]
struct LiveQuery {
    settings: Settings,
    refs: References,
    connected: bool,
    held: bool,
    reading: Option<Reading>,
    secondary: Option<Reading>,
    continuity: Option<Continuity>,
    error: String,
}

impl LiveQuery {
    const fn state(&self) -> &'static str {
        if !self.connected || matches!(self.reading, Some(Reading::Open)) {
            "disconnected"
        } else if self.held {
            "held"
        } else if matches!(self.reading, None | Some(Reading::Waiting)) {
            "connecting"
        } else {
            "live"
        }
    }

    fn value(&self) -> String {
        if let Some(reading @ Reading::Value { .. }) = &self.reading {
            if self.settings.secondary == Some(self.settings.mode)
                && let Ok(Some((value, unit))) = self.refs.derive(Some(reading))
                && value.is_finite()
            {
                if self.refs.operation == Operation::Relative {
                    return format!("REL {}", units::reading(value, unit));
                }
                if let Ok(rounded) = js_sys::Number::from(value).to_fixed(5) {
                    let display = super::numeric(&String::from(rounded));
                    return format!("{} {unit}", if display == 0.0 { 0.0 } else { display });
                }
            }
            return reading.display();
        }
        if !self.connected || matches!(self.reading, Some(Reading::Open)) {
            "Open".into()
        } else {
            "—".into()
        }
    }

    fn hint(&self) -> Option<String> {
        Some(match self.settings.mode {
            Mode::Diode => match &self.reading {
                _ if !self.connected => "Connect an isolated generic diode",
                Some(Reading::Open) => "No conduction · open or reversed",
                Some(Reading::Value {
                    value: Some(0.0), ..
                }) => "Shorted leads",
                Some(Reading::Value { .. }) => "Forward drop at 1 mA",
                _ => "Waiting for diode test",
            }
            .into(),
            Mode::Continuity if !self.connected => "Disconnected leads".into(),
            Mode::Continuity if matches!(self.reading, Some(Reading::Open)) => {
                "Open circuit".into()
            }
            Mode::Continuity => self.continuity.as_ref().map_or_else(
                || "Testing…".into(),
                |test| {
                    let label = if test.connected {
                        "Continuity"
                    } else {
                        "No continuity"
                    };
                    format!("{label} · {} at 1 mA", units::reading(test.test_volts, "V"))
                },
            ),
            _ => return None,
        })
    }
}

#[wasm_bindgen]
pub fn meter_live(input: &str) -> Result<String, JsError> {
    let query: LiveQuery = serde_json::from_str(input)?;
    let mode = query.settings.mode;
    encode(&json!({
        "state":query.state(), "mode":mode, "alternate":query.settings.secondary,
        "valid":matches!(query.reading,Some(Reading::Value{..})), "held":query.held,
        "secondary":query.secondary.as_ref().map_or_else(||"—".into(),Reading::display),
        "hint":query.hint(),"error":query.error,"value":query.value(),
        "above":query.settings.overrange(query.reading.as_ref()),
        "waiting":matches!(mode,Mode::Frequency|Mode::Period) && matches!(query.reading,Some(Reading::Waiting)),
    }))
}
