use super::Fields;
use js_sys::{Array, Math, WeakMap};
use wasm_bindgen::prelude::*;

thread_local! {
    // One immutable projection per raw series, including any sample gaps.
    static DECIBELS: WeakMap = WeakMap::new();
}

fn projection(points: &Array) -> Array {
    let output = Array::new_with_length(points.length());
    for i in 0..points.length() {
        let pair = points.get(i);
        let point = pair.dyn_ref::<Array>().and_then(|sample| {
            let magnitude = sample.get(1).as_f64().filter(|&value| value > 0.0)?;
            Some(Array::of2(
                &sample.get(0),
                &(20.0 * Math::log10(magnitude)).into(),
            ))
        });
        output.set(i, point.map_or(JsValue::NULL, JsValue::from));
    }
    output
}

#[wasm_bindgen]
pub fn result_axis_points(curve: &JsValue, scale: &str) -> JsValue {
    let raw = curve.field("amplitudePoints");
    if raw.is_falsy() {
        return curve.field("points");
    }
    if scale != "decibels" {
        return raw;
    }
    DECIBELS.with(|cache| {
        let key = raw.unchecked_ref();
        cache.get_checked(key).unwrap_or_else(|| {
            let points = projection(raw.unchecked_ref());
            cache.set(key, &points);
            points.into()
        })
    })
}

fn saved_row(plot: &JsValue, index: u32) -> Option<JsValue> {
    plot.items("savedRows")
        .iter()
        .find(|row| row.items("indexes").includes(&index.into(), 0))
}

fn row_axes(state: &JsValue, row: u32) -> JsValue {
    state.field("rows").field(&row.to_string()).field("axes")
}

#[wasm_bindgen]
pub fn result_curve_axes(state: &JsValue, index: u32) -> JsValue {
    let groups = state.items("groups");
    (0..groups.length())
        .find(|&row| {
            groups
                .get(row)
                .unchecked_ref::<Array>()
                .includes(&index.into(), 0)
        })
        .map(|row| row_axes(state, row))
        .filter(JsValue::is_truthy)
        .unwrap_or_else(|| state.field("axes"))
}

fn register_saved(plot: &JsValue, curves: &Array) -> bool {
    let mut has_amplitude = false;
    DECIBELS.with(|cache| {
        for index in 0..curves.length() {
            let curve = curves.get(index);
            let raw = curve.field("amplitudePoints");
            if raw.is_falsy() {
                continue;
            }
            has_amplitude = true;
            if cache.has(raw.unchecked_ref()) {
                continue;
            }
            let saved = saved_row(plot, index);
            if saved
                .as_ref()
                .unwrap_or(plot)
                .field("decibelsY")
                .is_truthy()
            {
                cache.set(raw.unchecked_ref(), &curve.field("points"));
            }
        }
    });
    has_amplitude
}

#[wasm_bindgen]
pub fn result_amplitude_plot(plot: &JsValue, state: &JsValue) -> JsValue {
    let curves = plot.items("curves");
    if !register_saved(plot, &curves) || state.is_falsy() {
        return plot.clone();
    }
    let scales = Array::new();
    let groups = state.items("groups");
    for row in 0..groups.length() {
        let axis = row_axes(state, row).field("y");
        if axis.is_truthy() {
            for index in groups.get(row).unchecked_ref::<Array>().iter() {
                let _ = js_sys::Reflect::set(&scales, &index, &axis.field("scale"));
            }
        }
    }
    let default = state
        .field("axes")
        .field("y")
        .field("scale")
        .as_string()
        .unwrap_or_default();
    let output = Array::new_with_length(curves.length());
    for index in 0..curves.length() {
        let curve = curves.get(index);
        if curve.field("amplitudePoints").is_falsy() {
            output.set(index, curve);
            continue;
        }
        let scale = scales.get(index).as_string();
        let projected = result_axis_points(&curve, scale.as_deref().unwrap_or(&default));
        let copy = curve.copy_fields();
        copy.put("points", &projected);
        output.set(index, copy);
    }
    let result = plot.copy_fields();
    result.put("curves", &output);
    result
}

#[wasm_bindgen]
pub fn result_amplitude_caption(plot: &JsValue, state: &JsValue, index: u32) -> JsValue {
    if plot
        .items("curves")
        .get(index)
        .field("amplitudePoints")
        .is_truthy()
    {
        if state.is_truthy() {
            return result_curve_axes(state, index).field("y").field("title");
        }
        if let Some(row) = saved_row(plot, index) {
            let label = row.field("yLabel");
            if label.is_string() {
                return label;
            }
        }
    }
    plot.field("yLabel")
}

fn eligible(curve: &JsValue) -> bool {
    let samples = curve.field("amplitudePoints");
    samples.is_truthy() && samples.field("length") == curve.field("points").field("length")
}

#[wasm_bindgen]
pub fn result_can_change_amplitude(plots: &Array, index: u32, row: &JsValue) -> bool {
    let plot = plots.get(index);
    let curves = plot.items("curves");
    if plot.field("digital").is_truthy() || curves.length() == 0 {
        return false;
    }
    if let Some(group) = row.dyn_ref::<Array>() {
        return group.length() > 0
            && group
                .iter()
                .all(|i| js_sys::Reflect::get(&curves, &i).is_ok_and(|curve| eligible(&curve)));
    }
    if !curves.iter().all(|curve| eligible(&curve)) {
        return false;
    }
    // Shared axes include hidden traces, digital lanes and horizontal bindings.
    let id = plot.field("yAxis");
    id.is_undefined()
        || plots.iter().all(|peer| {
            peer.field("xAxis") != id
                && !peer
                    .items("digital")
                    .iter()
                    .any(|lane| lane.field("yAxis") == id)
                && (peer.field("yAxis") != id
                    || (peer.field("digital").is_falsy()
                        && peer.items("curves").iter().all(|curve| eligible(&curve))))
        })
}

const fn space(c: char) -> bool {
    (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}'
}

fn without_unit(title: &str) -> Option<&str> {
    let trimmed = title.trim_end_matches(space);
    let (body, opening) = match trimmed.as_bytes().last() {
        Some(b']') => (
            trimmed[..trimmed.len() - 1].trim_end_matches(space),
            Some('['),
        ),
        Some(b')') => (
            trimmed[..trimmed.len() - 1].trim_end_matches(space),
            Some('('),
        ),
        _ => (trimmed, None),
    };
    let suffix = body.len().checked_sub(2)?;
    if !body.get(suffix..)?.eq_ignore_ascii_case("db") {
        return None;
    }
    let prefix = &body[..suffix];
    if let Some(bracket) = opening {
        Some(
            prefix
                .trim_end_matches(space)
                .strip_suffix(bracket)?
                .trim_end_matches(space),
        )
    } else if prefix.is_empty() || prefix.ends_with(space) {
        Some(prefix.trim_end_matches(space))
    } else {
        None
    }
}

#[wasm_bindgen]
pub fn result_amplitude_title(title: &str, scale: &str) -> String {
    let stripped = without_unit(title);
    let db = scale == "decibels";
    if db && stripped.is_some() {
        return title.to_owned();
    }
    let base = if db {
        title.trim_end_matches(space)
    } else {
        stripped.unwrap_or(title)
    };
    let label = if base.is_empty() { "Amplitude" } else { base };
    if db {
        format!("{label} [dB]")
    } else {
        label.to_owned()
    }
}
