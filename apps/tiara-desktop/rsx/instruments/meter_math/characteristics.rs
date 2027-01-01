use super::{Value, encode, json, units};
use serde::Deserialize;
use wasm_bindgen::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Device {
    Diode,
    Npn,
    Pnp,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Sweep {
    Diode,
    Input,
    Output,
    Transfer,
}

#[wasm_bindgen]
pub fn characteristic_axes() -> Result<String, JsError> {
    encode(&json!({
        "diode": {"x": "VAK", "y": "ID"},
        "input": {"x": "VBE", "y": "IB"},
        "output": {"x": "VCE", "y": "IC"},
        "transfer": {"x": "VBE", "y": "IC"}
    }))
}

#[wasm_bindgen]
pub fn characteristic_preset(
    device: &str,
    mode: &str,
    previous: Option<String>,
) -> Result<String, JsError> {
    let kind = Device::deserialize(Value::from(device))?;
    let diode = kind == Device::Diode;
    let polarity = if kind == Device::Pnp { "-" } else { "" };
    let output = Sweep::deserialize(Value::from(mode))? == Sweep::Output;
    let mut draft = json!({
        "saturationA": if diode {"10 fA"} else {"100 aA"},
        "emission": "1", "beta": "100", "betaExponent": "0", "earlyV": "0",
        "temperaturesC": "0, 27, 60", "points": "201"
    });
    if let Some(previous) = previous
        && let Value::Object(fields) = serde_json::from_str(&previous)?
    {
        for (key, value) in fields {
            draft[key] = value;
        }
    }
    draft["device"] = json!(device);
    draft["mode"] = json!(mode);
    draft["startV"] = json!(if diode { "-0.2" } else { "0" });
    draft["stopV"] = json!(if diode {
        "0.68".to_owned()
    } else if output {
        format!("{polarity}5")
    } else {
        format!("{polarity}0.78")
    });
    draft["biases"] = json!(if diode {
        String::new()
    } else if output {
        format!("{polarity}10 µA, {polarity}20 µA, {polarity}30 µA")
    } else {
        format!("{polarity}5 V")
    });
    encode(&draft)
}

fn read(text: &str, unit: &str, label: &str) -> Result<f64, JsError> {
    units::parse(text, unit).ok_or_else(|| JsError::new(&format!("Check {label}.")))
}

fn series(text: &str, unit: &str, label: &str) -> Result<Vec<f64>, JsError> {
    let values = text
        .split([',', ';', '\n'])
        .map(|value| read(value, unit, label))
        .collect::<Result<Vec<_>, _>>()?;
    if values.len() > 8
        || values
            .iter()
            .enumerate()
            .any(|(i, value)| values[..i].contains(value))
    {
        return Err(JsError::new(&format!(
            "Choose up to eight distinct values for {label}."
        )));
    }
    Ok(values)
}

#[wasm_bindgen]
pub fn characteristic_request(input: &str) -> Result<String, JsError> {
    let draft: Value = serde_json::from_str(input)?;
    let field = |key: &str| draft[key].as_str().unwrap_or_default();
    let points = read(field("points"), "", "sample count")?;
    if points.fract() != 0.0 || !(2.0..=501.0).contains(&points) {
        return Err(JsError::new("Use 2 to 501 samples."));
    }
    let temperatures = series(field("temperaturesC"), "°C", "temperatures")?;
    if temperatures.iter().any(|t| !(-55.0..=150.0).contains(t)) {
        return Err(JsError::new("Temperatures must be between −55 and 150 °C."));
    }
    let start = read(field("startV"), "V", "start voltage")?;
    let stop = read(field("stopV"), "V", "stop voltage")?;
    let kind = Device::deserialize(&draft["device"])?;
    let mode = Sweep::deserialize(&draft["mode"])?;
    let biases = if kind == Device::Diode {
        Vec::new()
    } else {
        series(
            field("biases"),
            if mode == Sweep::Output { "A" } else { "V" },
            "bias steps",
        )?
    };
    encode(&json!({
        "device": field("device"), "mode": field("mode"),
        "points": points, "temperaturesC": temperatures,
        "startV": start, "stopV": stop, "biases": biases,
        "saturationA": read(field("saturationA"),"A","saturation current")?,
        "emission": read(field("emission"),"","emission coefficient")?,
        "beta": read(field("beta"),"","forward gain")?,
        "betaExponent": read(field("betaExponent"),"","gain exponent")?,
        "earlyV": read(field("earlyV"),"V","Early voltage")?
    }))
}

#[wasm_bindgen]
pub fn validate_characteristic(points: u32, lengths: &[u32]) -> Result<(), JsError> {
    if lengths.is_empty() || lengths.iter().any(|&count| count != points) {
        return Err(JsError::new("Incomplete characteristic sweep."));
    }
    Ok(())
}
