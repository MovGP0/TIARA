use super::Mapping;
use js_sys::{Array, Function};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

#[wasm_bindgen(js_name = liveFrequencySamples)]
pub fn frequency_samples(domain: &str, column: &str, read: &Function) -> Result<JsValue, JsValue> {
    if domain != "frequency" {
        return Ok(JsValue::UNDEFINED);
    }
    if !column.eq_ignore_ascii_case("frequency") {
        return Ok(JsValue::NULL);
    }
    read.call0(&JsValue::NULL)
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub(super) struct Cursor {
    pub curve: usize,
    pub sample: u32,
}

#[derive(Deserialize)]
struct Axis {
    scale: String,
}

#[derive(Deserialize)]
pub(super) struct Axes {
    x: Axis,
    y: Axis,
}

struct Trace {
    points: Array,
    keys: Array,
}

impl Trace {
    fn load(read: &Function, next: bool, plot: usize, curve: usize) -> Option<Self> {
        let data = read
            .call3(&JsValue::NULL, &next.into(), &plot.into(), &curve.into())
            .ok()?
            .dyn_into::<Array>()
            .ok()?;
        let points = data.get(0).dyn_into::<Array>().ok()?;
        let keys = data.get(1).dyn_into::<Array>().ok()?;
        (points.length() == keys.length()).then_some(Self { points, keys })
    }

    fn valid(&self, sample: u32, axes: Option<&Axes>) -> bool {
        let Ok(point) = self.points.get(sample).dyn_into::<Array>() else {
            return false;
        };
        let allowed = |index, axis: Option<&Axis>| {
            point.get(index).as_f64().is_some_and(|value| {
                value.is_finite() && (value > 0.0 || axis.is_none_or(|a| a.scale != "logarithmic"))
            })
        };
        allowed(0, axes.map(|a| &a.x)) && allowed(1, axes.map(|a| &a.y))
    }

    fn unique(&self, key: &JsValue) -> Option<u32> {
        let first = self.keys.index_of(key, 0);
        if first != self.keys.last_index_of(key, -1) {
            return None;
        }
        u32::try_from(first).ok()
    }
}

impl Mapping {
    // In Nyquist plots the displayed x coordinate may be repeated or change
    // with each solve. The independent key is the AC frequency in that case.
    pub(super) fn cursor(
        &self,
        old: Cursor,
        axes: Option<&Axes>,
        frequency: bool,
        read: &Function,
    ) -> Option<Cursor> {
        let curve = *self.curves.get(&old.curve)?;
        let before = Trace::load(read, false, self.from, old.curve)?;
        if !before.valid(old.sample, axes) {
            return None;
        }
        let key = before.keys.get(old.sample);
        let value = key.as_f64()?;
        if !value.is_finite() || (frequency && value <= 0.0) || before.unique(&key)? != old.sample {
            return None;
        }
        let after = Trace::load(read, true, self.to, curve)?;
        let sample = after.unique(&key)?;
        after
            .valid(sample, axes)
            .then_some(Cursor { curve, sample })
    }
}
