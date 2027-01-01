//! Result export and clipboard operations. Keep samples in their native arrays
//! so comparisons retain identity, gaps and the original floating-point values.
mod audio;
mod clipboard;
mod export;
mod image;
mod selection;

use js_sys::{Array, Function, Number, Object, Reflect};
use wasm_bindgen::prelude::*;

type Reply<T> = Result<T, JsValue>;

fn error(message: &str) -> JsValue {
    js_sys::Error::new(message).into()
}

fn decimal(value: f64) -> String {
    Number::from(value)
        .to_string_with_radix(10)
        .map_or_else(|_| value.to_string(), String::from)
}

fn row(cells: impl IntoIterator<Item = String>) -> String {
    cells.into_iter().collect::<Vec<_>>().join("\t")
}

const fn space(c: char) -> bool {
    c == '\u{feff}' || (c != '\u{85}' && c.is_whitespace())
}

/// Guard spreadsheet labels against formulas. Never quote numeric samples.
#[wasm_bindgen]
pub fn result_cell_label(value: &str) -> String {
    let mut cell = value.replace(['\t', '\r', '\n', '\0'], " ");
    if cell
        .trim_start_matches(space)
        .starts_with(['=', '+', '-', '@'])
    {
        cell.insert(0, '\'');
    }
    cell
}

trait Fields {
    fn field(&self, name: &str) -> JsValue;
    fn at(&self, index: u32) -> JsValue;
    fn text(&self, name: &str) -> String;
    fn items(&self, name: &str) -> Array;
    fn put(&self, key: &str, value: impl Into<JsValue>) -> Reply<()>;
    fn invoke(&self, name: &str, args: &[&JsValue]) -> Reply<JsValue>;
    fn sample(&self) -> String;
}

impl Fields for JsValue {
    fn field(&self, name: &str) -> Self {
        if self.is_object() {
            Reflect::get(self, &name.into()).unwrap_or_default()
        } else {
            Self::UNDEFINED
        }
    }

    fn at(&self, index: u32) -> Self {
        if Array::is_array(self) {
            self.unchecked_ref::<Array>().get(index)
        } else if self.is_object() {
            Reflect::get(self, &index.into()).unwrap_or_default()
        } else {
            Self::UNDEFINED
        }
    }

    fn items(&self, name: &str) -> Array {
        self.field(name).dyn_into().unwrap_or_else(|_| Array::new())
    }

    fn text(&self, name: &str) -> String {
        self.field(name).as_string().unwrap_or_default()
    }

    fn put(&self, key: &str, value: impl Into<Self>) -> Reply<()> {
        Reflect::set(self, &key.into(), &value.into())?;
        Ok(())
    }

    fn invoke(&self, name: &str, args: &[&Self]) -> Reply<Self> {
        let callback = self.field(name).dyn_into::<Function>()?;
        let values = Array::new();
        for arg in args {
            values.push(arg);
        }
        callback.apply(self, &values)
    }

    fn sample(&self) -> String {
        self.as_f64()
            .map_or_else(|| self.as_string().unwrap_or_default(), decimal)
    }
}

fn object() -> JsValue {
    Object::new().into()
}

struct Trace {
    title: String,
    samples: Array,
    amplitude: Array,
    display: JsValue,
    members: u32,
}

impl Trace {
    fn read(plot: &JsValue, state: &JsValue, index: u32, helpers: &JsValue) -> Reply<Self> {
        let curve = plot.field("curves").at(index);
        let digital = plot.field("digital");
        let (trace, display, samples) = if digital.is_truthy() {
            let lane = digital.at(index);
            let display = helpers.invoke("digitalBus", &[&lane, state, &index.into()])?;
            let samples = lane.items("events");
            (lane, display, samples)
        } else {
            (curve.clone(), JsValue::UNDEFINED, curve.items("points"))
        };
        let mut title = state
            .field("styles")
            .at(index)
            .field("title")
            .as_string()
            .unwrap_or_else(|| trace.text("name"));
        if curve.field("amplitudePoints").is_truthy() {
            let axes = helpers.invoke("curveAxes", &[state, &index.into()])?;
            let scale = axes.field("y").field("scale");
            if scale.as_string().as_deref() == Some("decibels") {
                title = helpers
                    .invoke("amplitudeTitle", &[&title.into(), &scale])?
                    .as_string()
                    .unwrap_or_default();
            }
        }
        Ok(Self {
            title,
            samples,
            amplitude: curve.items("amplitudePoints"),
            display,
            members: trace.items("members").length(),
        })
    }

    fn grid(&self, index: u32) -> JsValue {
        if self.amplitude.length() > 0 {
            self.amplitude.get(index).at(0)
        } else {
            self.samples.get(index).at(0)
        }
    }
}

fn traces(plot: &JsValue) -> Array {
    if plot.field("digital").is_truthy() {
        plot.items("digital")
    } else {
        plot.items("curves")
    }
}

fn selected(state: &JsValue, index: u32) -> bool {
    state
        .field("selected")
        .unchecked_ref::<js_sys::Set>()
        .has(&index.into())
}
