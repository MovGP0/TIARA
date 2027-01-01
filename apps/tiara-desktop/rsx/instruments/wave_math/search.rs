use super::{array, copy, get, number, set, text};
use crate::instruments::measure_math::{scope_crosses, scope_position, scope_sample, scope_time};
use js_sys::{Array, Float64Array, Math, Object};
use wasm_bindgen::prelude::*;

#[derive(Clone, Copy)]
enum Comparison {
    Less,
    Greater,
    Inside,
    Outside,
}

struct Timing {
    comparison: Comparison,
    lower: f64,
    upper: f64,
}

fn ps(seconds: f64) -> f64 {
    Math::round(seconds * 1e12)
}

impl Timing {
    fn parse(value: &JsValue) -> Option<Self> {
        let comparison = match text(value, "test").as_str() {
            "less" => Comparison::Less,
            "greater" => Comparison::Greater,
            "inside" => Comparison::Inside,
            "outside" => Comparison::Outside,
            _ => return None,
        };
        Some(Self {
            comparison,
            lower: number(value, "lower"),
            upper: number(value, "upper"),
        })
    }

    fn valid(&self, step: f64) -> bool {
        let valid_time = |seconds: f64| (1e-12..=10.).contains(&seconds) && ps(seconds) >= ps(step);
        match self.comparison {
            Comparison::Less => valid_time(self.upper),
            Comparison::Greater => valid_time(self.lower),
            Comparison::Inside | Comparison::Outside => {
                valid_time(self.lower) && valid_time(self.upper) && ps(self.lower) < ps(self.upper)
            }
        }
    }

    fn accepts(&self, seconds: f64) -> bool {
        // Native limits are quantized to picoseconds. An interpolated edge
        // may carry sub-ps detail, so tolerate roundoff at a strict bound.
        let less = |a: f64, b: f64| b - a > 8. * f64::EPSILON * a.abs().max(b.abs());
        let lower = ps(self.lower);
        let upper = ps(self.upper);
        let value = seconds * 1e12;
        match self.comparison {
            Comparison::Less => less(value, upper),
            Comparison::Greater => less(lower, value),
            Comparison::Inside => less(lower, value) && less(value, upper),
            Comparison::Outside => less(value, lower) || less(upper, value),
        }
    }
}

#[wasm_bindgen]
pub fn scope_valid_timing(value: &JsValue, step: f64) -> bool {
    Timing::parse(value).is_some_and(|timing| timing.valid(step))
}

fn hit(signal: &JsValue, index: f64, edge: &str) -> Object {
    let result = Object::new();
    set(&result, "index", index);
    set(&result, "edge", edge);
    set(&result, "seconds", scope_time(signal, index));
    result
}

/// Report a pulse at its qualifying trailing edge. A partial interval at
/// either end of the record does not count.
#[wasm_bindgen]
pub fn scope_find(signal: &JsValue, query: &JsValue) -> Array {
    let hits = Array::new();
    let slope = text(query, "slope");
    let step = number(signal, "step");
    let level = number(query, "level");
    let pulse = get(query, "pulse");
    let timing = Timing::parse(&pulse);
    if signal.is_undefined()
        || (pulse.is_truthy()
            && (slope == "either" || timing.as_ref().is_none_or(|t| !t.valid(step))))
    {
        return hits;
    }
    let roll = get(signal, "times").is_truthy();
    let samples = Float64Array::new(&get(signal, "values")).to_vec();
    let mut start = None;
    for (i, pair) in samples.windows(2).enumerate() {
        let (a, b) = (pair[0], pair[1]);
        let edge = if b > a { "rising" } else { "falling" };
        if !scope_crosses(a, b, level, edge) {
            continue;
        }
        let index = i as f64 + (level - a) / (b - a);
        if let Some(timing) = &timing {
            if slope == edge {
                start = Some(index);
            } else if let Some(begin) = start.take() {
                let width = if roll {
                    scope_time(signal, index).unwrap_or(f64::NAN)
                        - scope_time(signal, begin).unwrap_or(f64::NAN)
                } else {
                    (index - begin) * step
                };
                if timing.accepts(width) {
                    let result = hit(signal, index, edge);
                    set(&result, "start", begin);
                    set(&result, "width", width);
                    hits.push(&result);
                }
            }
        } else if slope == "either" || slope == edge {
            hits.push(&hit(signal, index, edge));
        }
    }
    hits
}

fn compatible(condition: &JsValue, pulse: bool) -> bool {
    match text(condition, "kind").as_str() {
        "edge" | "" => !pulse,
        "pulse" => pulse,
        _ => false,
    }
}

#[wasm_bindgen]
pub fn scope_from_trigger(trigger: &JsValue, pulse: bool) -> JsValue {
    let condition = get(trigger, "condition");
    if !compatible(&condition, pulse)
        || (pulse && text(trigger, "slope") == "either")
        || !matches!(text(trigger, "coupling").as_str(), "" | "dc")
        || get(trigger, "noiseReject").is_truthy()
    {
        return JsValue::UNDEFINED;
    }
    let output = Object::new();
    set(&output, "source", get(trigger, "source"));
    set(&output, "slope", get(trigger, "slope"));
    set(&output, "level", get(trigger, "levelVolts"));
    set(
        &output,
        "pulse",
        pulse.then(|| copy(&get(&condition, "timing"))),
    );
    output.into()
}

#[wasm_bindgen]
pub fn scope_to_trigger(query: &JsValue, trigger: &JsValue, step: f64) -> JsValue {
    let source = number(query, "source");
    let level = number(query, "level");
    let slope = text(query, "slope");
    let pulse = get(query, "pulse");
    if !compatible(&get(trigger, "condition"), pulse.is_truthy())
        || !(0.0..4.0).contains(&source)
        || !level.is_finite()
        || (pulse.is_truthy() && (slope == "either" || !scope_valid_timing(&pulse, step)))
    {
        return JsValue::UNDEFINED;
    }
    let output = copy(trigger);
    set(&output, "source", source);
    set(&output, "levelVolts", level);
    set(&output, "slope", slope);
    set(&output, "coupling", "dc");
    set(&output, "noiseReject", false);
    let condition = Object::new();
    if pulse.is_truthy() {
        set(&condition, "kind", "pulse");
        set(&condition, "timing", copy(&pulse));
    } else {
        set(&condition, "kind", "edge");
    }
    set(&output, "condition", condition);
    output.into()
}

#[wasm_bindgen]
pub fn scope_move_cursor(tracking: &JsValue, index: u32, value: f64) {
    let axis = text(tracking, "axis");
    if axis == "off" || index > 1 {
        return;
    }
    let cursors = array(&get(tracking, "cursors"));
    let current = cursors.get(index);
    if get(tracking, "linked").is_truthy() {
        let other = cursors.get(1 - index);
        let delta = value - number(&current, &axis);
        set(&other, &axis, number(&other, &axis) + delta);
    }
    set(&current, &axis, value);
}

// A flat segment has infinitely many solutions. Project the saved time
// onto it, preferring the earlier crossing on ties.
#[allow(
    clippy::float_cmp,
    reason = "identical samples define a horizontal segment"
)]
fn crossing(signal: &JsValue, anchor: f64, seconds: f64, target: f64) -> Option<f64> {
    let mut best = None;
    let mut nearest = f64::INFINITY;
    for (i, pair) in Float64Array::new(&get(signal, "values"))
        .to_vec()
        .windows(2)
        .enumerate()
    {
        let (a, b) = (pair[0], pair[1]);
        if target < a.min(b) || target > a.max(b) {
            continue;
        }
        let left = i as f64;
        let index = if a == b {
            anchor.clamp(left, left + 1.)
        } else {
            left + (target - a) / (b - a)
        };
        let distance = (scope_time(signal, index).unwrap_or(f64::NAN) - seconds).abs();
        if best.is_none() || distance < nearest {
            best = Some(index);
            nearest = distance;
        }
    }
    best
}

#[wasm_bindgen]
pub fn scope_track_cursor(signal: &JsValue, axis: &str, cursor: &JsValue) -> JsValue {
    if signal.is_undefined() || axis == "off" {
        return JsValue::UNDEFINED;
    }
    let seconds = number(cursor, "seconds");
    let anchor = scope_position(signal, seconds);
    let index = if axis == "value" {
        crossing(signal, anchor, seconds, number(cursor, "value"))
    } else {
        Some(anchor)
    };
    let Some(index) = index else {
        return JsValue::UNDEFINED;
    };
    let Some(value) = scope_sample(&get(signal, "values"), index) else {
        return JsValue::UNDEFINED;
    };
    let result = Object::new();
    set(&result, "index", index);
    set(&result, "value", value);
    set(&result, "seconds", scope_time(signal, index));
    set(&result, "unit", get(signal, "unit"));
    result.into()
}
