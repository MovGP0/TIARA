use super::{
    array, get, number,
    session::{first_length, origin},
    set, text,
};
use crate::instruments::scope_math::scope_sample_x;
use js_sys::{Array, JSON, Object};
use wasm_bindgen::prelude::*;

const MAX_SAMPLES: u32 = 65_536;
const REFERENCE: &str = "TIARA reference 1";
const SETUP: &str = "TIARA setup 1";

fn unit(channel: &JsValue) -> String {
    get(channel, "unit")
        .as_string()
        .unwrap_or_else(|| "V".into())
}

#[wasm_bindgen]
pub fn scope_snapshot(
    capture: &JsValue,
    settings: &JsValue,
    index: u32,
    label: &str,
) -> Result<JsValue, JsError> {
    let trace = array(&get(capture, "channels")).get(index);
    let volts = array(&get(&trace, "volts"));
    if volts.length() == 0 || get(capture, "timesSeconds").is_truthy() {
        return Err(JsError::new("Choose a uniformly sampled input"));
    }
    let channel = array(&get(settings, "channels")).get(index);
    let result = Object::new();
    set(&result, "label", label);
    set(&result, "enabled", true);
    set(&result, "unit", unit(&channel));
    set(&result, "scale", get(&channel, "voltsPerDiv"));
    set(&result, "offset", get(&channel, "offsetVolts"));
    set(&result, "shift", 0.);
    set(&result, "zero", origin(capture, volts.length()));
    set(&result, "step", get(capture, "stepSeconds"));
    set(&result, "values", volts.slice(0, volts.length()));
    Ok(result.into())
}

#[wasm_bindgen]
pub fn scope_write_reference(reference: &JsValue) -> Result<String, JsValue> {
    let root = Object::new();
    set(&root, "format", REFERENCE);
    set(&root, "reference", reference.clone());
    JSON::stringify(&root).map(String::from)
}

fn short(value: &JsValue, key: &str, max: usize) -> bool {
    get(value, key)
        .as_string()
        .is_some_and(|s| s.encode_utf16().count() <= max)
}

#[wasm_bindgen]
pub fn scope_read_reference(input: &str) -> Result<JsValue, JsValue> {
    let parsed = JSON::parse(input)?;
    let reference = get(&parsed, "reference");
    let values = array(&get(&reference, "values"));
    if text(&parsed, "format") != REFERENCE
        || !short(&reference, "label", 48)
        || get(&reference, "enabled").as_bool().is_none()
        || !matches!(text(&reference, "unit").as_str(), "V" | "A" | "W" | "U")
        || !["step", "zero", "offset", "shift", "scale"]
            .iter()
            .all(|key| number(&reference, key).is_finite())
        || number(&reference, "step") <= 0.
        || number(&reference, "scale") <= 0.
        || !(1..=MAX_SAMPLES).contains(&values.length())
        || !values
            .iter()
            .all(|v| v.as_f64().is_some_and(f64::is_finite))
    {
        return Err(JsError::new("Invalid TIARA reference").into());
    }
    Ok(reference)
}

fn decimal(value: f64) -> String {
    js_sys::Number::from(value)
        .to_string_with_radix(10)
        .map_or_else(|_| value.to_string(), String::from)
}

fn sample(output: &mut String, values: &Array, index: u32) {
    output.push(',');
    if let Some(value) = values.get(index).as_f64() {
        output.push_str(&decimal(value));
    }
}

#[wasm_bindgen]
pub fn scope_reference_csv(reference: &JsValue) -> String {
    let mut output = format!("Time (s),Signal ({})\r\n", unit(reference));
    let values = array(&get(reference, "values"));
    let step = number(reference, "step");
    let zero = number(reference, "zero");
    let shift = number(reference, "shift");
    for i in 0..values.length() {
        output.push_str(&decimal(f64::from(i) * step - zero + shift));
        sample(&mut output, &values, i);
        output.push_str("\r\n");
    }
    output
}

fn column_name(index: u32, channel: &JsValue) -> String {
    let mut label = String::new();
    let mut newline = false;
    for ch in text(channel, "label").chars() {
        let line_break = matches!(ch, '\r' | '\n');
        if line_break {
            if !newline {
                label.push(' ');
            }
        } else {
            if ch == '"' {
                label.push(ch);
            }
            label.push(ch);
        }
        newline = line_break;
    }
    if !label.is_empty() {
        label.insert(0, ' ');
    }
    format!(",\"CH{}{label} ({})\"", index + 1, unit(channel))
}

#[wasm_bindgen]
pub fn scope_csv(
    capture: &JsValue,
    settings: &JsValue,
    screen: bool,
    range: &JsValue,
) -> Result<String, JsError> {
    let mut output = String::from("Time (s)");
    let channels = array(&get(settings, "channels"));
    let traces = array(&get(capture, "channels"));
    let mut columns = Vec::new();
    for i in 0..traces.length() {
        let trace = traces.get(i);
        let channel = channels.get(i);
        if !trace.is_truthy() || screen && !get(&channel, "enabled").is_truthy() {
            continue;
        }
        output.push_str(&column_name(i, &channel));
        columns.push(array(&get(&trace, "volts")));
    }
    output.push_str("\r\n");
    let header = output.len();
    let count = columns.first().map_or(0, Array::length);
    if !(1..=MAX_SAMPLES).contains(&count) {
        return Err(JsError::new("No exportable samples"));
    }
    let start = number(capture, "startSeconds");
    let step = number(capture, "stepSeconds");
    let zero = origin(capture, first_length(capture).unwrap_or(1));
    let times = array(&get(capture, "timesSeconds"));
    let position = number(settings, "positionDiv");
    let seconds = number(settings, "secondsPerDiv");
    let bounds = range
        .is_truthy()
        .then(|| (number(range, "0"), number(range, "1")));
    for i in 0..count {
        let index = f64::from(i);
        let time = times.get(i).as_f64();
        if screen
            && bounds.map_or_else(
                || {
                    let x = scope_sample_x(index, time, start, step, zero, position, seconds);
                    !x.is_nan() && !(-1e-6..=1_000.000_001).contains(&x)
                },
                |(low, high)| index < low || index > high,
            )
        {
            continue;
        }
        output.push_str(&decimal(time.unwrap_or(start + index * step)));
        for column in &columns {
            sample(&mut output, column, i);
        }
        output.push_str("\r\n");
    }
    if output.len() == header {
        return Err(JsError::new("The visible interval is empty"));
    }
    Ok(output)
}

fn setup_view(view: &JsValue) -> Object {
    let result = Object::new();
    for key in ["screen", "xy", "math"] {
        set(&result, key, get(view, key));
    }
    result
}

#[wasm_bindgen]
pub fn scope_write_setup(
    name: &str,
    settings: &JsValue,
    view: &JsValue,
) -> Result<String, JsValue> {
    let root = Object::new();
    set(&root, "format", SETUP);
    set(&root, "name", name);
    set(&root, "settings", settings.clone());
    set(&root, "view", setup_view(view));
    JSON::stringify(&root).map(String::from)
}

// Validate the frontend controls before native validation of instrument settings.
// Matching the full template also rejects embedded references, logs and wiring.
fn shape(value: &JsValue, template: &JsValue) -> bool {
    if template.as_f64().is_some() {
        return value.as_f64().is_some_and(f64::is_finite);
    }
    if Array::is_array(template) {
        let Some(items) = value.dyn_ref::<Array>() else {
            return false;
        };
        let model = array(template);
        return items.length() == model.length()
            && items
                .iter()
                .zip(model.iter())
                .all(|(item, pattern)| shape(&item, &pattern));
    }
    if template.is_object() {
        if !value.is_object() || Array::is_array(value) {
            return false;
        }
        let keys = Object::keys(template.unchecked_ref::<Object>());
        return Object::keys(value.unchecked_ref::<Object>()).length() == keys.length()
            && keys.iter().all(|key| {
                let key = key.as_string().unwrap_or_default();
                shape(&get(value, &key), &get(template, &key))
            });
    }
    value.js_typeof() == template.js_typeof()
}

fn valid_display(view: &JsValue) -> bool {
    let xy = get(view, "xy");
    let screen = get(view, "screen");
    let intensity = number(&screen, "intensity");
    ["x", "y", "z"].iter().all(|axis| {
        let index = number(&xy, axis);
        let min = if *axis == "z" { -1. } else { 0. };
        index.fract() == 0. && (min..=3.).contains(&index)
    }) && matches!(
        text(&screen, "anchor").as_str(),
        "Left" | "Center" | "Right" | "Trigger"
    ) && matches!(text(&screen, "grid").as_str(), "Full" | "Axes" | "None")
        && (1.0..=100.).contains(&number(&screen, "zoom"))
        && number(&screen, "pan").abs() <= 100.
        && intensity > 0.
        && intensity <= 1.
        && (120.0..=600.).contains(&number(&screen, "height"))
        && number(&screen, "persistence") >= -1.
}

fn valid_math(view: &JsValue, operations: &Array, windows: &Array) -> bool {
    array(&get(view, "math"))
        .iter()
        .enumerate()
        .all(|(index, channel)| {
            let peaks = get(&channel, "peaks");
            let count = number(&peaks, "count");
            operations.includes(&get(&channel, "operation"), 0)
                && windows.includes(&get(&channel, "window"), 0)
                && short(&channel, "label", 32)
                && number(&channel, "scale") > 0.
                && count.fract() == 0.
                && (0.0..=50.).contains(&count)
                && matches!(text(&peaks, "order").as_str(), "frequency" | "amplitude")
                && ["source", "other"].iter().all(|key| {
                    let source = number(&channel, key);
                    source.fract() == 0.
                        && source >= 0.
                        && (source < 8. + index as f64 || (12.0..22.).contains(&source))
                })
        })
}

#[wasm_bindgen]
pub fn scope_read_setup(
    input: &str,
    template: &JsValue,
    operations: &JsValue,
    windows: &JsValue,
) -> Result<JsValue, JsValue> {
    let parsed = JSON::parse(input)?;
    let view = get(&parsed, "view");
    if text(&parsed, "format") != SETUP
        || !get(&parsed, "settings").is_truthy()
        || !short(&parsed, "name", 48)
        || !shape(&view, &setup_view(template))
    {
        return Err(JsError::new("Invalid TIARA setup").into());
    }
    if !valid_display(&view) || !valid_math(&view, &array(operations), &array(windows)) {
        return Err(JsError::new("Invalid display, source or math setting").into());
    }
    let result = Object::new();
    for key in ["name", "settings", "view"] {
        set(&result, key, get(&parsed, key));
    }
    Ok(result.into())
}
