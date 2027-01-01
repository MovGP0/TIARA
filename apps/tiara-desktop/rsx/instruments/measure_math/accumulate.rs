use super::{Axis, Summary, get, interpolate, number, samples, set};
use js_sys::{Array, Float64Array, Object};
use std::collections::VecDeque;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
#[derive(Default)]
pub struct ScopeStatistics {
    data: Vec<f64>,
    index: usize,
    last: Option<f64>,
}

#[wasm_bindgen]
impl ScopeStatistics {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset(&mut self, skip: Option<f64>) {
        self.data.clear();
        self.index = 0;
        self.last = skip;
    }

    pub fn push(&mut self, stamp: f64, value: Option<f64>, limit: usize) {
        let Some(value) = value.filter(|v| v.is_finite()) else {
            return;
        };
        if self.last == Some(stamp) || limit == 0 {
            return;
        }
        self.last = Some(stamp);
        if let Some(slot) = self.data.get_mut(self.index) {
            *slot = value;
        } else {
            self.data.push(value);
        }
        self.index = (self.index + 1) % limit;
    }

    #[wasm_bindgen(getter)]
    pub fn result(&self) -> JsValue {
        let Some(summary) = Summary::compute(&self.data) else {
            return JsValue::UNDEFINED;
        };
        let object = summary.object();
        set(&object, "count", self.data.len() as f64);
        object.into()
    }
}

struct Area {
    left: f64,
    right: f64,
    low: f64,
    high: f64,
    horizontal: bool,
}

#[wasm_bindgen]
pub struct ScopeHistogram {
    area: Area,
    snapshot: Object,
    bins: Vec<f64>,
    #[wasm_bindgen(readonly)]
    pub width: f64,
    #[wasm_bindgen(readonly)]
    pub start: f64,
    #[wasm_bindgen(readonly)]
    pub count: f64,
    #[wasm_bindgen(readonly)]
    pub peak: f64,
    #[wasm_bindgen(readonly)]
    pub mean: f64,
    #[wasm_bindgen(readonly)]
    pub min: f64,
    #[wasm_bindgen(readonly)]
    pub max: f64,
    variance: f64,
    last: Option<f64>,
}

impl ScopeHistogram {
    fn add(&mut self, value: f64) {
        let index = ((value - self.start) / self.width) as usize;
        let bin = index.min(self.bins.len() - 1);
        self.bins[bin] += 1.0;
        self.peak = self.peak.max(self.bins[bin]);
        self.min = self.min.min(value);
        self.max = self.max.max(value);
        self.count += 1.0;
        let delta = value - self.mean;
        self.mean += delta / self.count;
        let contribution = delta * (value - self.mean);
        self.variance += contribution;
    }
}

#[wasm_bindgen]
impl ScopeHistogram {
    #[wasm_bindgen(constructor)]
    pub fn new(input: &JsValue, skip: Option<f64>) -> Self {
        let area = Area {
            left: number(input, "left"),
            right: number(input, "right"),
            low: number(input, "low"),
            high: number(input, "high"),
            horizontal: get(input, "direction") == "horizontal",
        };
        let (start, end) = if area.horizontal {
            (area.left, area.right)
        } else {
            (area.low, area.high)
        };
        let count = number(input, "bins");
        Self {
            area,
            snapshot: Object::assign(&Object::new(), input.unchecked_ref()),
            bins: vec![0.0; count as usize],
            width: (end - start) / count,
            start,
            count: 0.0,
            peak: 0.0,
            mean: 0.0,
            min: f64::INFINITY,
            max: f64::NEG_INFINITY,
            variance: 0.0,
            last: skip,
        }
    }

    #[wasm_bindgen(getter)]
    pub fn area(&self) -> Object {
        self.snapshot.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn bins(&self) -> JsValue {
        array(&self.bins).into()
    }

    #[wasm_bindgen(getter)]
    pub fn deviation(&self) -> f64 {
        if self.count > 0.0 {
            (self.variance / self.count).sqrt()
        } else {
            0.0
        }
    }

    pub fn push(&mut self, stamp: f64, signal: &JsValue) {
        if self.last == Some(stamp) || signal.is_undefined() || self.bins.is_empty() {
            return;
        }
        self.last = Some(stamp);
        let axis = Axis::new(signal);
        let values = samples(signal);
        let Area {
            left,
            right,
            low,
            high,
            horizontal,
        } = self.area;
        if horizontal {
            // Centre crossings preserve sub-sample jitter.
            let level = low + (high - low) / 2.0;
            for (i, pair) in values.windows(2).enumerate() {
                let (a, b) = (pair[0], pair[1]);
                if (a < level && b >= level) || (a > level && b <= level) {
                    let hit = axis.time(i as f64 + (level - a) / (b - a));
                    if (left..=right).contains(&hit) {
                        self.add(hit);
                    }
                }
            }
        } else {
            for (i, &v) in values.iter().enumerate() {
                if (left..=right).contains(&axis.time(i as f64)) && (low..=high).contains(&v) {
                    self.add(v);
                }
            }
        }
    }
}

fn array(values: &[f64]) -> Array {
    Array::from(&Float64Array::from(values))
}

struct Band {
    low: Vec<f64>,
    high: Vec<f64>,
}

impl Band {
    // Sliding extrema queues bound the piecewise-linear reference in O(n).
    fn new(values: &[f64], radius: f64, margin: f64) -> Self {
        let side = |direction: f64| {
            let mut queue: VecDeque<usize> = VecDeque::new();
            let mut next = 0;
            let at = |i: u32| values[i as usize];
            let mut output = Vec::with_capacity(values.len());
            for i in 0..values.len() {
                let left = (i as f64 - radius).max(0.0);
                let right = (i as f64 + radius).min((values.len() - 1) as f64);
                while queue.front().is_some_and(|&j| (j as f64) < left) {
                    queue.pop_front();
                }
                let end = (right.floor() + 1.0) as usize;
                while next < end {
                    while queue
                        .back()
                        .is_some_and(|&j| (values[j] - values[next]) * direction <= 0.0)
                    {
                        queue.pop_back();
                    }
                    queue.push_back(next);
                    next += 1;
                }
                let candidate = queue.front().map_or(f64::NAN, |&j| direction * values[j]);
                let a = direction * interpolate(left, at);
                let b = direction * interpolate(right, at);
                let bound = if candidate.is_nan() || a.is_nan() || b.is_nan() {
                    f64::NAN
                } else {
                    candidate.max(a).max(b)
                };
                output.push(direction * (margin + bound));
            }
            output
        };
        Self {
            low: side(-1.0),
            high: side(1.0),
        }
    }

    fn object(&self) -> Object {
        let object = Object::new();
        set(&object, "low", array(&self.low));
        set(&object, "high", array(&self.high));
        object
    }
}

#[wasm_bindgen]
pub fn scope_envelope(values: &JsValue, radius: f64, margin: f64) -> JsValue {
    Band::new(&Float64Array::new(values).to_vec(), radius, margin)
        .object()
        .into()
}

fn snapshot(signal: &JsValue) -> Object {
    let result = Object::assign(&Object::new(), signal.unchecked_ref());
    let values: Array = get(signal, "values").unchecked_into();
    set(&result, "values", values.slice(0, values.length()));
    result
}

#[derive(Clone, Copy)]
enum Outcome {
    Pass,
    Fail,
    Mismatch,
}

#[wasm_bindgen]
pub struct ScopeMask {
    #[wasm_bindgen(readonly)]
    pub source: usize,
    pub running: bool,
    #[wasm_bindgen(readonly)]
    pub passed: f64,
    #[wasm_bindgen(readonly)]
    pub failed: f64,
    reference: Object,
    band: Band,
    failure: Option<Object>,
    outcome: Option<Outcome>,
    last: f64,
}

#[wasm_bindgen]
impl ScopeMask {
    #[wasm_bindgen(constructor)]
    pub fn new(source: usize, signal: &JsValue, seconds: f64, margin: f64, stamp: f64) -> Self {
        Self {
            source,
            running: false,
            passed: 0.0,
            failed: 0.0,
            reference: snapshot(signal),
            band: Band::new(&samples(signal), seconds / number(signal, "step"), margin),
            failure: None,
            outcome: None,
            last: stamp,
        }
    }

    #[wasm_bindgen(getter)]
    pub fn reference(&self) -> Object {
        self.reference.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn band(&self) -> Object {
        self.band.object()
    }

    #[wasm_bindgen(getter)]
    pub fn failure(&self) -> Option<Object> {
        self.failure.clone()
    }

    #[wasm_bindgen(getter,js_name=lastResult)]
    pub fn last_result(&self) -> Option<String> {
        self.outcome.map(|state| {
            match state {
                Outcome::Pass => "Pass",
                Outcome::Fail => "Fail",
                Outcome::Mismatch => "No matching trace",
            }
            .into()
        })
    }

    pub fn reset(&mut self, stamp: f64) {
        self.last = stamp;
        self.running = false;
        self.passed = 0.0;
        self.failed = 0.0;
        self.failure = None;
        self.outcome = None;
    }

    pub fn push(&mut self, stamp: f64, signal: &JsValue, stop: bool) -> bool {
        if stamp == self.last {
            return false;
        }
        self.last = stamp;
        if !self.running {
            return false;
        }
        if signal.is_undefined()
            || number(signal, "step") != number(&self.reference, "step")
            || get(signal, "unit") != get(&self.reference, "unit")
        {
            self.outcome = Some(Outcome::Mismatch);
            return false;
        }
        let values = samples(signal);
        if values.len() != self.band.low.len() || values.iter().any(|v| !v.is_finite()) {
            self.outcome = Some(Outcome::Mismatch);
            return false;
        }
        if values
            .iter()
            .enumerate()
            .any(|(i, &v)| v < self.band.low[i] || v > self.band.high[i])
        {
            self.failed += 1.0;
            self.outcome = Some(Outcome::Fail);
            self.failure = Some(snapshot(signal));
            self.running = !stop;
            return stop;
        }
        self.passed += 1.0;
        self.outcome = Some(Outcome::Pass);
        false
    }
}
