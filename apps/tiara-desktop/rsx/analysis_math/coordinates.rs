//! Coordinate identities are local to the result archive. Only derived ranges
//! are copied. Source state, selection sets and curve buffers stay shared.
use super::Fields;
use js_sys::{Array, Function, Map, Math, Object, Set};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn result_coordinate_groups(plots: &Array) -> Array {
    let groups = Array::new();
    let by_id = Map::new();
    for index in 0..plots.length() {
        let plot = plots.get(index);
        let id = plot.field("nativeGroup");
        let grouped = !id.is_undefined()
            && plot.field("digital").is_falsy()
            && plot.items("savedRows").length() == 0;
        if grouped && let Some(previous) = by_id.get_checked(&id) {
            previous.unchecked_ref::<Array>().push(&index.into());
            continue;
        }
        let group = Array::of1(&index.into());
        groups.push(&group);
        if grouped {
            by_id.set(&id, &group);
        }
    }
    groups
}

const DIMENSIONS: [(&str, &str, u32); 2] = [("xAxis", "x", 0), ("yAxis", "y", 2)];

fn number(range: &Array, index: u32) -> f64 {
    range.get(index).as_f64().unwrap_or(f64::NAN)
}

struct Limits {
    ranges: Vec<Option<Array>>,
    shared: Map,
}

impl Limits {
    fn new(
        bindings: &Array,
        mut measure: impl FnMut(&JsValue, &JsValue) -> Result<JsValue, JsValue>,
    ) -> Result<Self, JsValue> {
        let shared = Map::new();
        let mut ranges = Vec::with_capacity(bindings.length() as usize);
        for binding in bindings.iter() {
            let plot = binding.field("plot");
            let range = measure(&plot, &binding.field("state"))?
                .dyn_into::<Array>()
                .ok();
            if let Some(bounds) = &range {
                for (field, _, i) in DIMENSIONS {
                    let id = plot.field(field);
                    if id.is_undefined() {
                        continue;
                    }
                    let mut low = number(bounds, i);
                    let mut high = number(bounds, i + 1);
                    if let Some(previous) = shared.get_checked(&id) {
                        let span = previous.unchecked_ref::<Array>();
                        low = Math::min(number(span, 0), low);
                        high = Math::max(number(span, 1), high);
                    }
                    shared.set(&id, &Array::of2(&low.into(), &high.into()));
                }
            }
            ranges.push(range);
        }
        Ok(Self { ranges, shared })
    }

    fn combined(&self, plot: &JsValue, source: &Array) -> Array {
        let range = source.slice(0, 4);
        for (field, _, i) in DIMENSIONS {
            if let Some(bounds) = self.shared.get_checked(&plot.field(field)) {
                let span = bounds.unchecked_ref::<Array>();
                range.set(i, span.get(0));
                range.set(i + 1, span.get(1));
            }
        }
        range
    }
}

#[wasm_bindgen]
pub fn result_shared_ranges(bindings: &Array, plot_range: &Function) -> Result<Array, JsValue> {
    if bindings.length() < 2 {
        return Ok(bindings.clone());
    }
    let limits = Limits::new(bindings, |plot, state| {
        plot_range.call2(&JsValue::UNDEFINED, plot, state)
    })?;
    let display = Array::new();
    for (binding, range) in bindings.iter().zip(&limits.ranges) {
        let plot = binding.field("plot");
        let state = binding.field("state");
        let source = if let Some(source) = range {
            source.clone()
        } else {
            // Recover a private fallback from hidden curves without adding
            // them to the shared automatic extent.
            let fallback = state.copy_fields();
            let visible = Set::new(&JsValue::UNDEFINED);
            for index in 0..plot.items("curves").length() {
                visible.add(&index.into());
            }
            fallback.put("visible", &visible);
            let Ok(source) = plot_range
                .call2(&JsValue::UNDEFINED, &plot, &fallback)?
                .dyn_into::<Array>()
            else {
                display.push(&binding);
                continue;
            };
            source
        };
        let next = state.copy_fields();
        next.put("range", &limits.combined(&plot, &source));
        let copy = binding.copy_fields();
        copy.put("state", &next);
        display.push(&copy);
    }
    Ok(display)
}

fn change(binding: &JsValue, next: &JsValue, validate: &Function) -> Result<JsValue, JsValue> {
    validate.call2(&JsValue::UNDEFINED, &binding.field("plot"), next)?;
    let result: JsValue = Object::new().into();
    result.put("index", &binding.field("index"));
    result.put("next", next);
    Ok(result)
}

#[wasm_bindgen]
pub fn result_zoom_bindings(
    display: &Array,
    extent: &Function,
    zoom_out: &Function,
    validate: &Function,
) -> Result<Array, JsValue> {
    let limits = Limits::new(display, |plot, state| {
        extent.call3(
            &JsValue::UNDEFINED,
            plot,
            &state.field("visible"),
            &state.field("axes"),
        )
    })?;
    let changes = Array::new();
    for (binding, data) in display.iter().zip(&limits.ranges) {
        let state = binding.field("state");
        let Ok(current) = state.field("range").dyn_into::<Array>() else {
            continue;
        };
        let bounds = limits.combined(&binding.field("plot"), data.as_ref().unwrap_or(&current));
        let range = zoom_out.call3(&JsValue::UNDEFINED, &current, &bounds, &state)?;
        if Object::is(&range, &current) {
            continue;
        }
        let next = state.copy_fields();
        next.put("range", &range);
        changes.push(&change(&binding, &next, validate)?);
    }
    Ok(changes)
}

struct LinkedView {
    plot: JsValue,
    axes: JsValue,
    previous: Option<Array>,
    range: Option<Array>,
}

impl LinkedView {
    // Transfer the rectangle in screen fractions. Each independent axis can
    // use its own units, including already projected logarithmic limits.
    #[allow(
        clippy::suboptimal_flops,
        reason = "Match separate multiply and add rounding in saved zoom fractions"
    )]
    fn apply(&self, plot: &JsValue, state: &JsValue, original: &JsValue) -> Result<(), JsValue> {
        let axes = state.field("axes").copy_fields();
        let transfer = self
            .range
            .as_ref()
            .zip(self.previous.as_ref())
            .zip(original.dyn_ref::<Array>());
        let next = Array::new();
        for (field, key, i) in DIMENSIONS {
            let id = plot.field(field);
            let shared = !id.is_undefined() && id == self.plot.field(field);
            if shared {
                axes.put(key, &self.axes.field(key));
            }
            let Some(((range, previous), before)) = transfer else {
                continue;
            };
            for bound in [i, i + 1] {
                let value = if shared {
                    number(range, bound)
                } else {
                    let low = number(previous, i);
                    let fraction = (number(range, bound) - low) / (number(previous, i + 1) - low);
                    let start = number(before, i);
                    start + fraction * (number(before, i + 1) - start)
                };
                if !value.is_finite() {
                    return Err(
                        js_sys::Error::new("The shared zoom exceeds the diagram range.").into(),
                    );
                }
                next.push(&value.into());
            }
        }
        state.put("axes", &axes);
        if transfer.is_some() {
            state.put("range", &next);
        } else {
            state.put("range", &JsValue::NULL);
        }
        Ok(())
    }
}

#[wasm_bindgen]
pub fn result_linked_views(
    bindings: &Array,
    active: u32,
    view: &JsValue,
    plot_range: &Function,
    validate: &Function,
) -> Result<Array, JsValue> {
    let display = result_shared_ranges(bindings, plot_range)?;
    let selected = JsValue::from(active);
    let source = display
        .iter()
        .find(|binding| binding.field("index") == selected)
        .ok_or_else(|| js_sys::Error::new("The active diagram is unavailable."))?;
    let link = LinkedView {
        plot: source.field("plot"),
        axes: view.field("axes"),
        previous: source.field("state").field("range").dyn_into().ok(),
        range: view.field("range").dyn_into().ok(),
    };
    let changes = Array::new();
    for (binding, visible) in bindings.iter().zip(display.iter()) {
        let next = binding.field("state").copy_fields();
        if binding.field("index") == selected {
            Object::assign(next.unchecked_ref::<Object>(), view.unchecked_ref());
        } else {
            link.apply(
                &binding.field("plot"),
                &next,
                &visible.field("state").field("range"),
            )?;
        }
        changes.push(&change(&binding, &next, validate)?);
    }
    Ok(changes)
}
