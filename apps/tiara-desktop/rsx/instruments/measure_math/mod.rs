//! Scope analysis. Keep numbers on the floating-point boundary so missing data,
//! signed zeros and non-finite readings survive transport without JSON coercion.

// Indices originate in JS arrays (at most u32::MAX on wasm32). Fractional
// sample positions are range checked before truncation to an integer.
#![allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
// Sample and trigger equality is exact by design, including replay stamps.
#![allow(clippy::float_cmp)]

mod accumulate;
pub(super) use accumulate::{ScopeHistogram, ScopeMask, ScopeStatistics};
mod transitions;
pub(super) use transitions::{scope_crosses, scope_measure};

use js_sys::{Array, Float64Array, Object, Reflect};
use wasm_bindgen::prelude::*;

fn get(value: &JsValue, key: &str) -> JsValue {
    Reflect::get(value, &key.into()).unwrap_or(JsValue::UNDEFINED)
}

fn number(value: &JsValue, key: &str) -> f64 {
    get(value, key).as_f64().unwrap_or(f64::NAN)
}

fn set(value: &JsValue, key: &str, item: impl Into<JsValue>) {
    // All writes target fresh result objects.
    let _ = Reflect::set(value, &key.into(), &item.into());
}

fn numbers(fields: &[(&str, f64)]) -> Object {
    let output = Object::new();
    for &(key, value) in fields {
        set(&output, key, value);
    }
    output
}

fn samples(signal: &JsValue) -> Vec<f64> {
    Float64Array::new(&get(signal, "values")).to_vec()
}

#[wasm_bindgen]
pub fn scope_quantity_unit(key: &str, source: &str) -> String {
    match key {
        "rise" | "fall" | "period" | "posWidth" | "negWidth" | "timeMax" | "timeMin" | "delay" => {
            "s"
        }
        "riseSlew" | "fallSlew" => return format!("{source}/s"),
        "frequency" => "Hz",
        "phase" => "°",
        "posDuty" | "negDuty" | "overshoot" | "preshoot" => "%",
        "rising" | "falling" | "posCount" | "negCount" => "",
        _ => source,
    }
    .into()
}

#[wasm_bindgen]
pub fn scope_region(signal: JsValue, zoom: &JsValue) -> JsValue {
    if signal.is_undefined() || zoom.is_undefined() {
        return signal;
    }
    let values: Array = get(&signal, "values").unchecked_into();
    let first = number(zoom, "0").ceil().max(0.0);
    let last = number(zoom, "1")
        .floor()
        .min(f64::from(values.length()) - 1.0);
    if last < first {
        return JsValue::UNDEFINED;
    }
    let result = Object::assign(&Object::new(), signal.unchecked_ref());
    let slice = |data: &Array| data.slice(first as u32, (last + 1.0) as u32);
    set(&result, "zero", number(&signal, "zero") - first);
    set(&result, "values", slice(&values));
    let times = get(&signal, "times");
    if !times.is_undefined() {
        set(&result, "times", slice(times.unchecked_ref()));
    }
    result.into()
}

fn interpolate(index: f64, value: impl Fn(u32) -> f64) -> f64 {
    let fraction = index.fract();
    // Round each weight independently as in the original sampled axis.
    let left = value(index.floor() as u32) * (1.0 - fraction);
    let right = value(index.ceil() as u32) * fraction;
    left + right
}

// Called inside the cursor search loop. Read only the two neighbours instead
// of repeatedly copying the entire trace across the boundary.
#[wasm_bindgen]
pub fn scope_sample(values: &JsValue, index: f64) -> Option<f64> {
    let array: &Array = values.unchecked_ref();
    (index >= 0.0 && index <= f64::from(array.length()) - 1.0)
        .then(|| interpolate(index, |i| array.get(i).as_f64().unwrap_or(f64::NAN)))
}

#[wasm_bindgen]
pub fn scope_time(signal: &JsValue, index: f64) -> Option<f64> {
    let times = get(signal, "times");
    if times.is_undefined() {
        Some((index - number(signal, "zero")) * number(signal, "step"))
    } else {
        scope_sample(&times, index)
    }
}

/// Invert the roll-mode axis, extrapolating outside the record.
#[wasm_bindgen]
pub fn scope_position(signal: &JsValue, seconds: f64) -> f64 {
    let times = get(signal, "times");
    let Some(axis) = times.dyn_ref::<Array>().filter(|axis| axis.length() >= 2) else {
        return seconds / number(signal, "step") + number(signal, "zero");
    };
    let value = |i| axis.get(i).as_f64().unwrap_or(f64::NAN);
    let mut low = 0;
    let mut high = axis.length() - 1;
    while low + 1 < high {
        let middle = low.midpoint(high);
        if value(middle) <= seconds {
            low = middle;
        } else {
            high = middle;
        }
    }
    f64::from(low) + (seconds - value(low)) / (value(high) - value(low))
}

// For bulk analysis copy the time axis once.
struct Axis {
    step: f64,
    zero: f64,
    times: Option<Vec<f64>>,
}

impl Axis {
    fn new(signal: &JsValue) -> Self {
        let times = get(signal, "times");
        Self {
            step: number(signal, "step"),
            zero: number(signal, "zero"),
            times: (!times.is_undefined()).then(|| Float64Array::new(&times).to_vec()),
        }
    }

    fn time(&self, index: f64) -> f64 {
        self.times
            .as_ref()
            .map_or((index - self.zero) * self.step, |times| {
                interpolate(index, |i| {
                    times.get(i as usize).copied().unwrap_or(f64::NAN)
                })
            })
    }
}

struct Summary {
    min: f64,
    max: f64,
    mean: f64,
    rms: f64,
    ac: f64,
}

impl Summary {
    fn compute(data: &[f64]) -> Option<Self> {
        let &first = data.first()?;
        let (mut min, mut max) = (first, first);
        for &v in data {
            if !v.is_finite() {
                return None;
            }
            min = min.min(v);
            max = max.max(v);
        }
        // Normalize before squaring and accumulate the variance directly, so
        // small ripple on a large DC bias is retained. Scaling by a power of
        // two preserves representable threshold equalities.
        let magnitude = min.abs().max(max.abs());
        let scale = if magnitude == 0.0 {
            1.0
        } else {
            magnitude.log2().floor().min(1023.0).exp2()
        };
        let (mut mean, mut variance, mut squares) = (0.0, 0.0, 0.0);
        for (i, &v) in data.iter().enumerate() {
            let x = v / scale;
            let delta = x - mean;
            mean += delta / (i + 1) as f64;
            let contribution = delta * (x - mean);
            let power = x * x;
            variance += contribution;
            squares += power;
        }
        let count = data.len() as f64;
        Some(Self {
            min,
            max,
            mean: mean * scale,
            rms: scale * (squares / count).sqrt(),
            ac: scale * (variance / count).max(0.0).sqrt(),
        })
    }

    fn object(&self) -> Object {
        numbers(&[
            ("min", self.min),
            ("max", self.max),
            ("mean", self.mean),
            ("rms", self.rms),
            ("ac", self.ac),
        ])
    }
}

#[wasm_bindgen]
pub fn scope_summary(data: &JsValue) -> JsValue {
    Summary::compute(&Float64Array::new(data).to_vec())
        .map_or(JsValue::UNDEFINED, |summary| summary.object().into())
}

#[wasm_bindgen]
pub fn scope_compare(first: Option<f64>, second: Option<f64>, period: Option<f64>) -> JsValue {
    let result = Object::new();
    if let (Some(a), Some(b)) = (first, second) {
        let delay = b - a;
        set(&result, "delay", delay);
        if let Some(duration) = period.filter(|p| *p != 0.0 && !p.is_nan()) {
            let angle = 360.0 * (delay / duration);
            let full_turns = 360.0 * ((angle + 180.0) / 360.0).floor();
            set(&result, "phase", angle - full_turns);
        }
    }
    result.into()
}
