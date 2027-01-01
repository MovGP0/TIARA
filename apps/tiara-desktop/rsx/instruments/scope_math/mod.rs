//! Oscilloscope math. Keep sample arrays out of JSON to preserve gaps and signed zero.
#![allow(
    clippy::suboptimal_flops,
    reason = "match per-operation rounding in existing captures and scope projections"
)]
#![allow(
    clippy::cast_precision_loss,
    reason = "wasm32 array indices fit exactly into a double"
)]

mod evaluate;
mod fft;

use js_sys::{Array, Float64Array, Number, Object, Reflect};
use wasm_bindgen::prelude::*;

fn put(object: &Object, key: &str, value: &JsValue) -> Result<(), JsValue> {
    Reflect::set(object, &key.into(), value).map(|_| ())
}

fn samples(values: &[f64]) -> Array {
    Array::from(&Float64Array::from(values))
}

fn inputs(arrays: &Array) -> Vec<Option<Vec<f64>>> {
    arrays
        .iter()
        .map(|value| Array::is_array(&value).then(|| Float64Array::new(&value).to_vec()))
        .collect()
}

fn spectrum_response(spectrum: &fft::Spectrum) -> Result<Object, JsValue> {
    let output = Object::new();
    put(&output, "amplitudes", &samples(&spectrum.amplitudes))?;
    put(&output, "spacing", &spectrum.spacing.into())?;
    Ok(output)
}

#[wasm_bindgen]
pub fn scope_spectrum(data: &[f64], dt: f64, window: &str) -> Result<Object, JsValue> {
    let window = serde_json::from_value(window.into()).map_err(|e| JsError::new(&e.to_string()))?;
    let result = fft::spectrum(data, dt, window).map_err(|e| JsError::new(&e))?;
    spectrum_response(&result)
}

#[wasm_bindgen]
pub fn scope_filtered(
    data: &[f64],
    dt: f64,
    filter: &str,
    low: f64,
    high: f64,
) -> Result<Vec<f64>, JsError> {
    let filter = serde_json::from_value(filter.into())?;
    fft::filtered(data, dt, filter, low, high).map_err(|e| JsError::new(&e))
}

#[wasm_bindgen]
pub fn scope_peaks(
    data: &[f64],
    count: usize,
    threshold: f64,
    excursion: f64,
    frequency_order: bool,
) -> Vec<u32> {
    fft::peaks(data, count, threshold, excursion, frequency_order)
}

#[wasm_bindgen]
pub fn scope_evaluate(query: &str, channels: &Array, references: &Array) -> Result<Array, JsValue> {
    let query: evaluate::ScopeQuery =
        serde_json::from_str(query).map_err(|e| JsError::new(&e.to_string()))?;
    let output = Array::new();
    for trace in query.evaluate(&inputs(channels), &inputs(references)) {
        let row = Object::new();
        let values = trace
            .values
            .as_deref()
            .map_or(JsValue::NULL, |v| samples(v).into());
        put(&row, "values", &values)?;
        put(&row, "unit", &trace.unit.into())?;
        if let Some(error) = trace.error {
            put(&row, "error", &error.into())?;
        }
        if let Some(spectrum) = trace.spectrum {
            put(
                &row,
                "spectrum",
                &JsValue::from(spectrum_response(&spectrum)?),
            )?;
        }
        output.push(&row);
    }
    Ok(output)
}

#[wasm_bindgen]
pub fn scope_initial_view() -> String {
    let curves: Vec<_> = (0..4).map(|i| serde_json::json!({
        "operation": "Copy", "other": 1, "a": 1, "b": 0, "low": 1000, "high": 10000,
        "integralOffset": 0, "smoothing": 1,
        "peaks": { "count": 0, "threshold": 0, "excursion": 0, "order": "amplitude" },
        "thresholdA": 0, "thresholdB": 0, "window": "Hanning", "log": false, "start": 0, "stop": 0,
        "enabled": false, "source": i, "scale": 1, "offset": 0, "invert": false,
        "label": format!("Math{}",i+1)
    })).collect();
    serde_json::json!({
        "math": curves, "references": vec![None::<u8>; 10],
        "xy": {"enabled":false, "x":0, "y":1, "z":-1}
    })
    .to_string()
}

#[wasm_bindgen]
pub fn scope_origin(trigger: Option<f64>, start: f64, step: f64, length: usize) -> f64 {
    trigger.map_or((length as f64 - 1.) * step / 2., |t| t - start)
}

#[wasm_bindgen]
pub fn scope_sample_x(
    index: f64,
    roll_time: Option<f64>,
    start: f64,
    step: f64,
    origin: f64,
    position: f64,
    seconds: f64,
) -> f64 {
    roll_time.map_or(
        500. + 100. * (position + (index * step - origin) / seconds),
        |t| 100. * (t - start) / seconds,
    )
}

#[wasm_bindgen]
pub fn scope_fit(values: &[f64]) -> Vec<f64> {
    let mut min = f64::INFINITY;
    let mut max = f64::NEG_INFINITY;
    for &value in values {
        if value.is_finite() {
            min = min.min(value);
            max = max.max(value);
        }
    }
    if min > max {
        return Vec::new();
    }
    let scale = [max / 6. - min / 6., (max / 3.).abs()]
        .into_iter()
        .find(|&v| v != 0.)
        .unwrap_or(1.);
    vec![-(min / 2. + max / 2.), scale]
}

// Invalid samples and blanked intervals always start a new subpath.
#[wasm_bindgen]
pub fn scope_path(points: &[f64]) -> Result<String, JsValue> {
    let mut path = String::new();
    let mut pen = false;
    for point in points.as_chunks::<2>().0 {
        if !point[0].is_finite() || !point[1].is_finite() {
            pen = false;
            continue;
        }
        path.push(if pen { 'L' } else { 'M' });
        path.push_str(&String::from(Number::from(point[0]).to_fixed(2)?));
        path.push(',');
        path.push_str(&String::from(Number::from(point[1]).to_fixed(2)?));
        pen = true;
    }
    Ok(path)
}
