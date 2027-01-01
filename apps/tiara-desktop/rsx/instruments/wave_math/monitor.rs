use super::{array, get, number, set, text};
use crate::instruments::measure_math::{scope_crosses, scope_summary};
use js_sys::{Array, Float64Array, Math, Object};
use wasm_bindgen::prelude::*;

fn inputs(batch: &JsValue, config: &JsValue) -> Option<(Array, Array)> {
    let axis = array(&get(batch, "atPs"));
    let samples = Reflect::get(&get(batch, "channels"), &get(config, "source"))
        .ok()?
        .dyn_into::<Array>()
        .ok()?;
    (axis.length() == samples.length() && axis.length() > 0).then_some((axis, samples))
}
use js_sys::Reflect;

#[wasm_bindgen]
pub fn monitor_voltage(batch: &JsValue, config: &JsValue) -> JsValue {
    let Some((_, samples)) = inputs(batch, config) else {
        return JsValue::UNDEFINED;
    };
    let summary = scope_summary(&samples);
    let Some(value) = get(&summary, &text(config, "mode")).as_f64() else {
        return JsValue::UNDEFINED;
    };
    let inside = number(config, "low") <= value && value <= number(config, "high");
    let alert = match text(config, "limits").as_str() {
        "inside" => inside,
        "outside" => !inside,
        _ => false,
    };
    let result = Object::new();
    set(&result, "value", value);
    set(&result, "alert", alert);
    result.into()
}

// The simulator uses 1, 10, 100 and 1000 ms gates.
#[wasm_bindgen]
pub fn monitor_gate_seconds(digits: f64) -> f64 {
    Math::pow(10., digits - 6.)
}

#[derive(Clone, Copy)]
struct Sample {
    ps: f64,
    value: f64,
}

#[derive(Default)]
struct Edges {
    count: u32,
    first: Option<f64>,
    last: f64,
}

#[wasm_bindgen]
#[derive(Default)]
pub struct ScopeCounterGate {
    previous: Option<Sample>,
    ignore_through: Option<f64>,
    start: Option<f64>,
    edges: Edges,
    #[wasm_bindgen(readonly)]
    pub period: Option<f64>,
    #[wasm_bindgen(readonly)]
    pub count: f64,
    #[wasm_bindgen(readonly)]
    pub elapsed: f64,
}

impl ScopeCounterGate {
    /// Gates are half-open. Average only whole intervals inside one gate.
    fn advance(&mut self, ps: f64, duration: f64) {
        let start = self.start.get_or_insert(ps);
        let completed = ((ps - *start) / duration).floor();
        if completed > 0. {
            self.period = if completed <= 1. && self.edges.count > 1 {
                self.edges.first.map(|first| {
                    (self.edges.last - first) * 1e-12 / f64::from(self.edges.count - 1)
                })
            } else {
                None
            };
            self.edges = Edges::default();
            *start += completed * duration;
        }
        self.elapsed = (ps - *start) * 1e-12;
    }
}

#[wasm_bindgen]
impl ScopeCounterGate {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset(&mut self, batch: &JsValue) {
        let axis = array(&get(batch, "atPs"));
        *self = Self {
            ignore_through: axis
                .length()
                .checked_sub(1)
                .and_then(|i| axis.get(i).as_f64()),
            ..Self::default()
        };
    }

    pub fn feed(&mut self, batch: &JsValue, config: &JsValue) {
        let Some((axis, values)) = inputs(batch, config) else {
            return;
        };
        let duration = Math::round(monitor_gate_seconds(number(config, "digits")) * 1e12);
        let edge = text(config, "edge");
        let level = number(config, "level");
        if axis.get(axis.length() - 1).as_f64().unwrap_or_default()
            < self
                .previous
                .map(|sample| sample.ps)
                .or(self.ignore_through)
                .unwrap_or_default()
        {
            *self = Self::default();
        }
        let times = Float64Array::new(&axis).to_vec();
        let data = Float64Array::new(&values).to_vec();
        for (ps, value) in times.into_iter().zip(data) {
            if ps <= self.ignore_through.unwrap_or(-1.)
                || self.previous.is_some_and(|prior| ps <= prior.ps)
            {
                continue;
            }
            if let Some(prior) = self.previous
                && scope_crosses(prior.value, value, level, &edge)
            {
                let crossing =
                    prior.ps + (ps - prior.ps) * ((level - prior.value) / (value - prior.value));
                self.advance(crossing, duration);
                self.count += 1.;
                self.edges.count += 1;
                self.edges.first.get_or_insert(crossing);
                self.edges.last = crossing;
            }
            self.advance(ps, duration);
            self.previous = Some(Sample { ps, value });
        }
    }
}
