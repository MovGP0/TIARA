use super::{Value, encode, json, numeric};
use wasm_bindgen::prelude::*;

const BAD_PROFILES: &str = "Unrecognized sensor data.";

pub(super) fn calibration(curve: &Value) -> Result<Vec<(f64, f64)>, &'static str> {
    let name = curve["name"].as_str().unwrap_or_default();
    if name.trim().is_empty() || name.encode_utf16().count() > 48 {
        return Err("Enter a sensor name.");
    }
    let unit = curve["unit"].as_str().unwrap_or_default().trim();
    if !(1..=2).contains(&unit.chars().count()) {
        return Err("Enter a one- or two-character output unit.");
    }
    let pairs = curve["pairs"]
        .as_array()
        .filter(|v| v.len() >= 2)
        .ok_or("Enter at least two calibration pairs.")?;
    let mut previous = f64::NEG_INFINITY;
    let mut points = Vec::with_capacity(pairs.len());
    for pair in pairs {
        let [input, quantity] =
            ["input", "quantity"].map(|field| numeric(pair[field].as_str().unwrap_or_default()));
        if !input.is_finite() || !quantity.is_finite() {
            return Err("Enter finite numbers in both columns.");
        }
        if input <= previous {
            return Err("Measured inputs must increase without duplicates.");
        }
        points.push((input, quantity));
        previous = input;
    }
    Ok(points)
}

#[wasm_bindgen]
pub fn sensor_blank() -> Result<String, JsError> {
    let pair = json!({"input": "", "quantity": ""});
    encode(&json!({"name": "", "unit": "", "pairs": [pair, pair]}))
}

#[wasm_bindgen]
pub fn sensor_error(input: &str) -> Result<Option<String>, JsError> {
    Ok(calibration(&serde_json::from_str(input)?)
        .err()
        .map(str::to_owned))
}

#[wasm_bindgen]
pub fn sensor_interpolate(input: &str, raw: f64) -> Option<f64> {
    if !raw.is_finite() {
        return None;
    }
    let points = calibration(&serde_json::from_str(input).ok()?).ok()?;
    interpolate(&points, raw)
}

pub(super) fn interpolate(points: &[(f64, f64)], raw: f64) -> Option<f64> {
    let index = points.partition_point(|(x, _)| *x < raw);
    let &(right, end) = points.get(index)?;
    // Endpoint equality is exact. Do not extrapolate just outside a curve.
    if right <= raw {
        return Some(end);
    }
    let (left, start) = points[index.checked_sub(1)?];
    let span = right - left;
    let fraction = if span.is_finite() {
        (raw - left) / span
    } else {
        (raw / 2.0 - left / 2.0) / (right / 2.0 - left / 2.0)
    };
    let from = (1.0 - fraction) * start;
    let to = fraction * end;
    Some(from + to)
}

fn profiles(input: &str) -> Result<Vec<Value>, JsError> {
    let values: Vec<Value> = serde_json::from_str(input).map_err(|_| JsError::new(BAD_PROFILES))?;
    if values.iter().any(|curve| calibration(curve).is_err()) {
        return Err(JsError::new(BAD_PROFILES));
    }
    Ok(values)
}

#[wasm_bindgen]
pub fn sensor_profiles(input: &str) -> Result<(), JsError> {
    profiles(input)?;
    Ok(())
}

#[wasm_bindgen]
pub fn sensor_save(input: &str, draft: &str, editing: &str) -> Result<String, JsError> {
    let mut curve: Value = serde_json::from_str(draft)?;
    calibration(&curve).map_err(JsError::new)?;
    let mut list = profiles(input)?;
    for field in ["name", "unit"] {
        curve[field] = json!(curve[field].as_str().unwrap_or_default().trim());
    }
    if list
        .iter()
        .any(|item| item["name"] == curve["name"] && item["name"] != editing)
    {
        return Err(JsError::new(
            "Choose a different name or recall that sensor to edit it.",
        ));
    }
    if let Some(item) = list.iter_mut().find(|item| item["name"] == editing) {
        *item = curve;
    } else {
        list.push(curve);
    }
    encode(&list)
}
