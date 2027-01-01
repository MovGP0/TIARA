//! Meter conversions operate only on displayed values. In particular a dBm
//! reference must never change the impedance presented to the circuit.
use super::{Mode, PanelCommand};
use crate::instruments::units;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

mod bench;
mod characteristics;
pub(super) use characteristics::characteristic_preset;
#[path = "../multimeter/sensor.rs"]
mod conversion;
mod impedance;
mod live;
#[path = "../multimeter/math.rs"]
mod math;
mod sensor;

fn decimal(value: f64) -> String {
    js_sys::Number::from(value)
        .to_string_with_radix(10)
        .map_or_else(|_| value.to_string(), String::from)
}

fn encode(value: &impl Serialize) -> Result<String, JsError> {
    Ok(serde_json::to_string(value)?)
}

fn parse_mode(mode: &str) -> Result<Mode, JsError> {
    Ok(Mode::deserialize(serde_json::Value::from(mode))?)
}

impl Mode {
    const fn voltage(self) -> bool {
        matches!(self, Self::DcVolts | Self::AcVolts)
    }

    const fn unit(self) -> &'static str {
        match self {
            Self::DcVolts | Self::AcVolts | Self::Diode => "V",
            Self::Capacitance => "F",
            Self::Frequency => "Hz",
            Self::Period => "s",
            Self::Resistance | Self::Kelvin | Self::Continuity => "Ω",
            Self::AcAmperes | Self::DcAmperes => "A",
        }
    }
}

#[derive(Clone, Copy, Deserialize, Serialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
enum Operation {
    #[default]
    Off,
    Relative,
    #[serde(rename = "dBm")]
    Dbm,
    #[serde(rename = "dB")]
    Db,
    Statistics,
    Limits,
    Sensor,
}

#[derive(Clone, Deserialize, Serialize)]
struct References {
    mode: Mode,
    operation: Operation,
    sensor: String,
    lower: String,
    upper: String,
    zero: String,
    resistance: String,
    level: String,
}

fn numeric(text: &str) -> f64 {
    if text.trim().is_empty() {
        f64::NAN
    } else {
        let Ok(number) = text.parse::<js_sys::Number>();
        number.value_of()
    }
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum Reading {
    Value { value: Option<f64>, unit: String },
    Open,
    Waiting,
}

impl Reading {
    fn sample(&self, mode: Mode) -> Option<f64> {
        match self {
            Self::Value { value, unit } if unit == mode.unit() => *value,
            _ => None,
        }
    }

    fn display(&self) -> String {
        match self {
            Self::Value {
                value: Some(value),
                unit,
            } => units::reading(*value, unit),
            Self::Open => "Open".into(),
            _ => "—".into(),
        }
    }
}

type Derived = Result<Option<(f64, &'static str)>, &'static str>;

impl References {
    fn new(mode: Mode) -> Self {
        Self {
            mode,
            operation: Operation::Off,
            sensor: String::new(),
            lower: String::new(),
            upper: String::new(),
            zero: String::new(),
            resistance: "1000".into(),
            level: "0".into(),
        }
    }

    fn derive(&self, reading: Option<&Reading>) -> Derived {
        let sample = reading.and_then(|sample| sample.sample(self.mode));
        match self.operation {
            Operation::Relative => {
                let zero = numeric(&self.zero);
                if !zero.is_finite() {
                    return Err("Capture a reading or enter a finite reference.");
                }
                let Some(value) = sample.map(|sample| sample - zero) else {
                    return Ok(None);
                };
                if !value.is_finite() {
                    return Err("Difference exceeds numeric range.");
                }
                Ok(Some((value, self.mode.unit())))
            }
            Operation::Db | Operation::Dbm if self.mode.voltage() => {
                let ohms = numeric(&self.resistance);
                if !(2.0..=8000.0).contains(&ohms) {
                    return Err("Reference resistance must be 2–8000 Ω.");
                }
                let (level, unit) = if self.operation == Operation::Db {
                    (numeric(&self.level), "dB")
                } else {
                    (0.0, "dBm")
                };
                if !(-120.0..=120.0).contains(&level) {
                    return Err("Reference level must be −120 to +120 dBm.");
                }
                Ok(sample.map(|sample| {
                    // Splitting the logarithm avoids squaring a large or tiny voltage.
                    let voltage = 20.0 * js_sys::Math::log10(sample.abs());
                    let reference = 10.0 * js_sys::Math::log10(1000.0 / ohms);
                    (voltage + reference - level, unit)
                }))
            }
            _ => Ok(None),
        }
    }

    fn verdict(&self, reading: Option<&Reading>) -> &'static str {
        let low = numeric(&self.lower);
        let high = numeric(&self.upper);
        if !low.is_finite() || !high.is_finite() || low > high {
            return "Invalid";
        }
        match reading.and_then(|r| r.sample(self.mode)) {
            None => "—",
            Some(value) if value < low => "Below",
            Some(value) if value > high => "Above",
            Some(_) => "Pass",
        }
    }
}

#[wasm_bindgen]
pub fn meter_references(mode: &str) -> Result<String, JsError> {
    encode(&References::new(parse_mode(mode)?))
}

#[wasm_bindgen]
pub fn meter_voltage(mode: &str) -> Result<bool, JsError> {
    Ok(parse_mode(mode)?.voltage())
}

#[wasm_bindgen]
pub fn meter_unit(mode: &str) -> Result<String, JsError> {
    Ok(parse_mode(mode)?.unit().into())
}

#[derive(Deserialize)]
struct ReadingQuery {
    refs: References,
    raw: Option<Reading>,
}

#[wasm_bindgen]
pub fn meter_limits(input: &str) -> Result<String, JsError> {
    let query: ReadingQuery = serde_json::from_str(input)?;
    Ok(query.refs.verdict(query.raw.as_ref()).into())
}

#[wasm_bindgen]
pub fn meter_derived(input: &str) -> Result<JsValue, JsValue> {
    let query: ReadingQuery = serde_json::from_str(input).map_err(JsError::from)?;
    let result = js_sys::Object::new();
    match query.refs.derive(query.raw.as_ref()) {
        Err(message) => {
            js_sys::Reflect::set(&result, &"error".into(), &message.into())?;
        }
        Ok(Some((value, unit))) => {
            // A zero voltage is negative infinity in dBm. JSON would erase it.
            js_sys::Reflect::set(&result, &"value".into(), &value.into())?;
            js_sys::Reflect::set(&result, &"unit".into(), &unit.into())?;
        }
        Ok(None) => return Ok(JsValue::UNDEFINED),
    }
    Ok(result.into())
}
