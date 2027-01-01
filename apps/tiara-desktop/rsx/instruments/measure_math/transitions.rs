use super::{Axis, Summary, get, number, numbers, samples, set};
use js_sys::{Array, Float64Array, Object};
use wasm_bindgen::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Edge {
    Rising,
    Falling,
}

impl Edge {
    fn new(edge: &str) -> Self {
        if edge == "rising" {
            Self::Rising
        } else {
            Self::Falling
        }
    }

    // Equality completes a crossing once. A trace starting at the threshold
    // has unknown direction.
    const fn crosses(self, a: f64, b: f64, level: f64) -> bool {
        match self {
            Self::Rising => a < level && b >= level,
            Self::Falling => a > level && b <= level,
        }
    }

    const fn key(self) -> &'static str {
        match self {
            Self::Rising => "rising",
            Self::Falling => "falling",
        }
    }
}

#[wasm_bindgen]
pub fn scope_crosses(a: f64, b: f64, level: f64, edge: &str) -> bool {
    Edge::new(edge).crosses(a, b, level)
}

#[wasm_bindgen]
pub fn scope_crossings(data: &JsValue, level: f64, edge: &str) -> JsValue {
    let edge = Edge::new(edge);
    let result = Array::new();
    for (i, pair) in Float64Array::new(data).to_vec().windows(2).enumerate() {
        let (a, b) = (pair[0], pair[1]);
        if edge.crosses(a, b, level) {
            result.push(&(i as f64 + (level - a) / (b - a)).into());
        }
    }
    result.into()
}

#[wasm_bindgen]
pub fn scope_ordered(settings: &JsValue) -> bool {
    let lower = number(settings, "lower");
    let middle = number(settings, "middle");
    let upper = number(settings, "upper");
    lower < middle
        && middle < upper
        && (!get(settings, "percent").is_truthy() || (lower >= 0.0 && upper <= 100.0))
        && (get(settings, "method") != "manual"
            || number(settings, "top") > number(settings, "base"))
}

// Estimate both plateaus from the most populated bin in each half of
// the range. Singletons (ramps or sparse data) fall back to extrema.
fn plateaus(values: &[f64], min: f64, max: f64) -> (f64, f64) {
    let mut counts = [0_u32; 64];
    let mut means = [0.0; 64];
    for &value in values {
        let bin = (64.0 * ((value - min) / (max - min))).min(63.0) as usize;
        counts[bin] += 1;
        means[bin] += (value - means[bin]) / f64::from(counts[bin]);
    }
    let (mut low, mut high) = (0, 63);
    for i in 1..32 {
        if counts[i] > counts[low] {
            low = i;
        }
        if counts[63 - i] > counts[high] {
            high = 63 - i;
        }
    }
    (
        if counts[low] > 1 { means[low] } else { min },
        if counts[high] > 1 { means[high] } else { max },
    )
}

struct Transition {
    edge: Edge,
    at: f64,
    span: f64,
}

struct Levels {
    lower: f64,
    middle: f64,
    upper: f64,
}

impl Levels {
    fn transitions(&self, values: &[f64], axis: &Axis) -> Vec<Transition> {
        let mut complete = Vec::new();
        if self.upper.partial_cmp(&self.lower) != Some(std::cmp::Ordering::Greater) {
            return complete;
        }
        let mut pending = None;
        for (i, pair) in values.windows(2).enumerate() {
            let (a, b) = (pair[0], pair[1]);
            let index = |level| i as f64 + (level - a) / (b - a);
            if a <= self.lower && b > self.lower {
                pending = Some((Edge::Rising, index(self.lower), None));
            } else if a >= self.upper && b < self.upper {
                pending = Some((Edge::Falling, index(self.upper), None));
            }
            let Some((edge, start, at)) = &mut pending else {
                continue;
            };
            if edge.crosses(a, b, self.middle) {
                *at = Some(index(self.middle));
            }
            let Some(at) = *at else { continue };
            let end = match edge {
                Edge::Rising if b >= self.upper => self.upper,
                Edge::Falling if b <= self.lower => self.lower,
                _ => continue,
            };
            complete.push(Transition {
                edge: *edge,
                at,
                span: axis.time(index(end)) - axis.time(*start),
            });
            pending = None;
        }
        complete
    }

    fn edges(&self, transitions: &[Transition], values: &Object, result: &Object) {
        for (edge, duration, slew, delta) in [
            (Edge::Rising, "rise", "riseSlew", self.upper - self.lower),
            (Edge::Falling, "fall", "fallSlew", self.lower - self.upper),
        ] {
            let entries = Array::new();
            for t in transitions.iter().filter(|t| t.edge == edge) {
                if entries.length() == 0 {
                    set(values, duration, t.span);
                    set(values, slew, delta / t.span);
                }
                let item = numbers(&[("at", t.at), ("span", t.span)]);
                set(&item, "edge", edge.key());
                entries.push(&item);
            }
            set(values, edge.key(), entries.length());
            set(result, edge.key(), entries);
        }
    }
}

fn pulses(edges: &[Transition], axis: &Axis, data: &[f64], values: &Object) {
    // Only fully bounded pulses count. Do not invent a width for the last edge.
    for (edge, count_key, width_key) in [
        (Edge::Falling, "posCount", "posWidth"),
        (Edge::Rising, "negCount", "negWidth"),
    ] {
        let mut count = 0_u32;
        for pair in edges.windows(2).filter(|pair| pair[1].edge == edge) {
            if count == 0 {
                set(
                    values,
                    width_key,
                    axis.time(pair[1].at) - axis.time(pair[0].at),
                );
            }
            count += 1;
        }
        set(values, count_key, count);
    }
    if edges.len() >= 3 {
        let (a, b) = (edges[0].at, edges[2].at);
        let period = axis.time(b) - axis.time(a);
        set(values, "period", period);
        set(values, "frequency", 1.0 / period);
        set(
            values,
            "posDuty",
            100.0 * (number(values, "posWidth") / period),
        );
        set(
            values,
            "negDuty",
            100.0 * (number(values, "negWidth") / period),
        );
        // Samples inside the first complete, half-open cycle.
        if let Some(stats) = data
            .get(a.ceil() as usize..b.ceil() as usize)
            .and_then(Summary::compute)
        {
            set(values, "cycle", stats.rms);
        }
    }
}

#[wasm_bindgen]
pub fn scope_measure(signal: &JsValue, settings: &JsValue) -> JsValue {
    if signal.is_undefined() || !scope_ordered(settings) {
        return JsValue::UNDEFINED;
    }
    let axis = Axis::new(signal);
    let data = samples(signal);
    let Some(stats) = Summary::compute(&data).filter(|_| axis.step > 0.0) else {
        return JsValue::UNDEFINED;
    };
    let (min, max) = (stats.min, stats.max);
    let method = get(settings, "method");
    let (base, top) = if method == "manual" {
        (number(settings, "base"), number(settings, "top"))
    } else if method == "auto" && min < max {
        plateaus(&data, min, max)
    } else {
        (min, max)
    };
    let amplitude = top - base;
    let percent = get(settings, "percent").is_truthy();
    let level = |key| {
        let value = number(settings, key);
        if percent {
            // Preserve exact sample equality at the rounded threshold.
            let offset = amplitude * (value / 100.0);
            base + offset
        } else {
            value
        }
    };
    let levels = Levels {
        lower: level("lower"),
        middle: level("middle"),
        upper: level("upper"),
    };
    let instant = |value| {
        data.iter()
            .position(|&x| x == value)
            .map_or(f64::NAN, |i| axis.time(i as f64))
    };
    let values = stats.object();
    for (key, value) in [
        ("peak", max - min),
        ("top", top),
        ("base", base),
        ("amplitude", amplitude),
        ("lower", levels.lower),
        ("middle", levels.middle),
        ("upper", levels.upper),
        ("timeMin", instant(min)),
        ("timeMax", instant(max)),
    ] {
        set(&values, key, value);
    }
    if amplitude > 0.0 {
        set(&values, "overshoot", 100.0 * ((max - top) / amplitude));
        set(&values, "preshoot", 100.0 * ((min - base) / amplitude));
    }
    let edges = levels.transitions(&data, &axis);
    let result = Object::new();
    levels.edges(&edges, &values, &result);
    pulses(&edges, &axis, &data, &values);
    set(&result, "values", values);
    set(&result, "signal", signal);
    result.into()
}
