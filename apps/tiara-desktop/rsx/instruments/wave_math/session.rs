use super::{array, get, number, set, text};
use crate::instruments::{
    measure_math::{scope_compare, scope_measure, scope_region, scope_time},
    scope_math::scope_origin,
};
use js_sys::{Array, Float64Array, Math, Object, Reflect};
use serde_json::json;
use wasm_bindgen::prelude::*;

pub(super) fn origin(capture: &JsValue, length: u32) -> f64 {
    scope_origin(
        get(capture, "triggerSeconds").as_f64(),
        number(capture, "startSeconds"),
        number(capture, "stepSeconds"),
        length as usize,
    )
}

pub(super) fn first_length(capture: &JsValue) -> Option<u32> {
    array(&get(capture, "channels"))
        .iter()
        .find(JsValue::is_truthy)
        .map(|trace| array(&get(&trace, "volts")).length())
}

#[wasm_bindgen]
pub fn scope_zoom_range(capture: &JsValue, screen: &JsValue) -> JsValue {
    let zoom = number(screen, "zoom");
    if zoom <= 1. || get(capture, "timesSeconds").is_truthy() {
        return JsValue::UNDEFINED;
    }
    let Some(length) = first_length(capture).filter(|n| *n >= 3) else {
        return JsValue::UNDEFINED;
    };
    let last = f64::from(length - 1);
    let width = Math::round(last / zoom).max(1.);
    let center = match text(screen, "anchor").as_str() {
        "Trigger" => get(capture, "triggerSeconds")
            .as_f64()
            .map_or(last / 2., |time| {
                (time - number(capture, "startSeconds")) / number(capture, "stepSeconds")
            }),
        "Left" => width / 2.,
        "Right" => last - width / 2.,
        _ => last / 2.,
    };
    let start = Math::round(center - width / 2. + last * number(screen, "pan") / 100.)
        .clamp(0., last - width);
    Array::of2(&start.into(), &(start + width).into()).into()
}

fn relative_times(capture: &JsValue) -> JsValue {
    let times = get(capture, "timesSeconds");
    let Some(axis) = times.dyn_ref::<Array>() else {
        return JsValue::UNDEFINED;
    };
    let base = number(capture, "startSeconds");
    let zero = origin(capture, axis.length());
    let mut samples = Float64Array::new(axis).to_vec();
    for time in &mut samples {
        *time = *time - base - zero;
    }
    Array::from(&Float64Array::from(samples.as_slice())).into()
}

#[wasm_bindgen]
pub fn scope_signals(input: &JsValue) -> Array {
    let capture = get(&get(input, "scope"), "capture");
    let settings = array(&get(&get(input, "settings"), "channels"));
    let traces = array(&get(&capture, "channels"));
    let math = array(&get(input, "math"));
    let units = array(&get(input, "mathUnits"));
    let step = number(&capture, "stepSeconds");
    let times = relative_times(&capture);
    let output = Array::new();
    for i in 0..settings.length() + math.length() {
        let values = if i < settings.length() {
            if get(&settings.get(i), "enabled").is_truthy() {
                get(&traces.get(i), "volts")
            } else {
                JsValue::UNDEFINED
            }
        } else {
            math.get(i - settings.length())
        };
        let Some(samples) = values
            .dyn_ref::<Array>()
            .filter(|v| v.length() > 0 && capture.is_truthy())
        else {
            output.push(&JsValue::UNDEFINED);
            continue;
        };
        let unit = if i < 4 {
            get(&settings.get(i), "unit")
                .as_string()
                .unwrap_or_else(|| "V".into())
        } else {
            units.get(i - 4).as_string().unwrap_or_else(|| "U".into())
        };
        let signal = Object::new();
        set(&signal, "values", values.clone());
        set(&signal, "times", times.clone());
        set(&signal, "unit", unit);
        set(&signal, "step", step);
        set(&signal, "zero", origin(&capture, samples.length()) / step);
        output.push(&signal);
    }
    output
}

#[wasm_bindgen]
pub fn scope_paired(key: &str) -> bool {
    matches!(key, "delay" | "phase")
}

fn first(analysis: &JsValue, edge: &str) -> Option<f64> {
    let transition = get(&get(analysis, edge), "0");
    let at = get(&transition, "at").as_f64()?;
    scope_time(&get(analysis, "signal"), at)
}

#[wasm_bindgen]
pub fn scope_results(model: &JsValue, traces: &Array, zoom: &JsValue) -> Array {
    let levels = get(model, "levels");
    let use_zoom = get(model, "zoom").is_truthy();
    let cache = js_sys::Map::new();
    let analysis = |source: &JsValue| {
        if cache.has(source) {
            return cache.get(source);
        }
        let trace = Reflect::get(traces, source).unwrap_or_default();
        let data = if !use_zoom {
            trace
        } else if zoom.is_undefined() {
            JsValue::UNDEFINED
        } else {
            scope_region(trace, zoom)
        };
        let thresholds = Reflect::get(&levels, source).unwrap_or_default();
        let result = scope_measure(&data, &thresholds);
        cache.set(source, &result);
        result
    };
    let rows = Array::new();
    for item in array(&get(model, "items")).iter() {
        let choice = get(&item, "choice");
        let key = text(&choice, "key");
        let left = analysis(&get(&choice, "a"));
        let mut values = get(&left, "values");
        if scope_paired(&key) {
            let right = analysis(&get(&choice, "b"));
            values = scope_compare(
                first(&left, &text(&choice, "first")),
                first(&right, &text(&choice, "second")),
                get(&values, "period").as_f64(),
            );
        }
        let row = Object::new();
        set(&row, "choice", choice);
        set(&row, "stats", get(&item, "stats"));
        set(&row, "value", get(&values, &key));
        rows.push(&row);
    }
    rows
}

#[wasm_bindgen]
pub fn scope_analysis_defaults(selected: u32) -> String {
    let other = (selected + 1) % 4;
    json!({
        "tool":"Measurements","zoom":false,"window":1000,
        "choice":{"key":"period","a":selected,"b":other,"first":"rising","second":"rising"},
        "tracking":{"axis":"off","linked":false,"cursors":[
            {"source":selected,"seconds":0,"value":0},{"source":other,"seconds":0,"value":0}
        ]},
        "dvm":{"source":selected,"mode":"mean","limits":"off","low":-1,"high":1},
        "counter":{"source":selected,"mode":"frequency","digits":4,"level":0,"edge":"rising"},
        "useDvm":false,"useCounter":false,
        "area":{"source":selected,"direction":"vertical","left":-0.001,"right":0.001,"low":-5,"high":5,"bins":32},
        "height":2,"maskSource":selected,"seconds":0,"margin":0.1,"stop":false,"showFailure":false,
        "search":{"source":selected,"slope":"rising","level":0},"hit":0
    }).to_string()
}

fn active(model: &JsValue) -> bool {
    get(&get(model, "mask"), "running").is_truthy()
        || get(model, "histogram").is_truthy()
        || array(&get(model, "items")).length() > 0
}

#[wasm_bindgen]
pub fn scope_analysis_label(model: &JsValue, scope: &JsValue) -> String {
    let mut labels = Vec::new();
    if get(model, "useDvm").is_truthy() {
        labels.push("DVM");
    }
    if get(model, "useCounter").is_truthy() {
        labels.push("Counter");
    }
    if active(model) && get(scope, "mode") != "stop" {
        labels.push("Analyzing");
    }
    if get(&get(model, "mask"), "lastResult") == "Fail" {
        labels.push("Mask failed");
    }
    labels.join(" · ")
}

#[wasm_bindgen]
pub fn scope_analysis_stamp(model: &JsValue, scope: &JsValue) -> Option<f64> {
    let capture = get(scope, "capture");
    let selected = get(&get(scope, "frames"), "selected");
    if !active(model) || !capture.is_truthy() || !(selected.is_null() || selected.is_undefined()) {
        return None;
    }
    let times = array(&get(&capture, "timesSeconds"));
    times
        .length()
        .checked_sub(1)
        .and_then(|i| times.get(i).as_f64())
        .or_else(|| get(&capture, "startSeconds").as_f64())
}

#[wasm_bindgen]
pub fn scope_analysis_reset(model: &JsValue, skip: Option<f64>) -> Result<(), JsValue> {
    for item in array(&get(model, "items")).iter() {
        super::invoke(&get(&item, "stats"), "reset", &Array::of1(&skip.into()))?;
    }
    Ok(())
}

#[wasm_bindgen]
pub fn scope_analysis_accumulate(
    model: &JsValue,
    stamp: f64,
    traces: &Array,
    rows: &Array,
) -> Result<bool, JsValue> {
    let time = JsValue::from(stamp);
    let window = get(model, "window");
    for row in rows.iter() {
        super::invoke(
            &get(&row, "stats"),
            "push",
            &Array::of3(&time, &get(&row, "value"), &window),
        )?;
    }
    let histogram = get(model, "histogram");
    if histogram.is_truthy() {
        let trace = traces.get(super::index(&get(model, "area"), "source"));
        super::invoke(&histogram, "push", &Array::of2(&time, &trace))?;
    }
    let mask = get(model, "mask");
    if !mask.is_truthy() {
        return Ok(false);
    }
    let trace = traces.get(super::index(&mask, "source"));
    Ok(super::invoke(
        &mask,
        "push",
        &Array::of3(&time, &trace, &get(model, "stop")),
    )?
    .is_truthy())
}

#[wasm_bindgen]
pub fn scope_analysis_sources(model: &JsValue) -> Array {
    (0..4)
        .map(|i| {
            JsValue::from(
                (get(model, "useDvm").is_truthy()
                    && super::index(&get(model, "dvm"), "source") == i)
                    || (get(model, "useCounter").is_truthy()
                        && super::index(&get(model, "counter"), "source") == i),
            )
        })
        .collect()
}
