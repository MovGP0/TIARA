//! Keep draft settings by identity until the last queued dial edit is acknowledged.
use js_sys::Reflect;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
#[derive(Default)]
pub struct ScopePanelState {
    pending: u32,
    draft: Option<JsValue>,
    error: String,
    pub retry: u32,
    pub selected: u32,
}

#[wasm_bindgen]
impl ScopePanelState {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    #[wasm_bindgen(getter)]
    pub fn draft(&self) -> JsValue {
        self.draft.clone().unwrap_or(JsValue::UNDEFINED)
    }

    #[wasm_bindgen(getter)]
    pub fn error(&self) -> String {
        self.error.clone()
    }

    pub fn clear(&mut self) {
        self.error.clear();
    }

    pub fn begin(&mut self, command: &JsValue) -> bool {
        if let Some(settings) = edit(command) {
            self.pending += 1;
            self.draft = Some(settings);
            true
        } else {
            command == "autoSetup"
        }
    }

    pub fn finish(&mut self, command: &JsValue, error: String) {
        self.error = error;
        if edit(command).is_some() {
            self.pending = self.pending.saturating_sub(1);
            if self.pending == 0 {
                self.draft = None;
            }
        }
    }
}

fn edit(command: &JsValue) -> Option<JsValue> {
    if !command.is_object() {
        return None;
    }
    Reflect::get(command, &"settings".into())
        .ok()
        .filter(|v| !v.is_undefined())
}

use js_sys::{Array, Object};

fn field(source: &JsValue, key: &str) -> JsValue {
    Reflect::get(source, &key.into()).unwrap_or_default()
}

fn override_field(source: &JsValue, key: &str, value: &JsValue) -> JsValue {
    let next = Object::assign(&Object::new(), &Object::from(source.clone()));
    let _ = Reflect::set(&next, &key.into(), value);
    next.into()
}

/// Roll and segmented acquisition use the time axis without overwriting the user's saved XY settings.
#[wasm_bindgen]
pub fn scope_active_view(view: &JsValue, mode: Option<String>) -> JsValue {
    let roll = mode.as_deref() == Some("roll");
    let segments = mode.is_some_and(|name| name == "segments");
    let active = if roll || segments {
        let xy = override_field(&field(view, "xy"), "enabled", &JsValue::FALSE);
        let screen = override_field(&field(view, "screen"), "sideXY", &JsValue::FALSE);
        override_field(&override_field(view, "xy", &xy), "screen", &screen)
    } else {
        view.clone()
    };
    let result = Object::new();
    let _ = Reflect::set(&result, &"activeView".into(), &active);
    let _ = Reflect::set(&result, &"roll".into(), &roll.into());
    let _ = Reflect::set(&result, &"segments".into(), &segments.into());
    result.into()
}

/// Keep disabled sample arrays out of JSON snapshots and preserve gaps in enabled traces.
#[wasm_bindgen]
pub fn scope_display_traces(view: &JsValue, results: &Array) -> JsValue {
    let references = Array::new();
    for reference in Array::from(&field(view, "references")).iter() {
        if !reference.is_null() && field(&reference, "enabled").is_truthy() {
            references.push(&reference);
        } else {
            references.push(&JsValue::NULL);
        }
    }
    let math = Array::new();
    for (index, curve) in (0..).zip(Array::from(&field(view, "math")).iter()) {
        if !field(&curve, "enabled").is_truthy() {
            math.push(&JsValue::NULL);
            continue;
        }
        let trace = Object::new();
        let result = results.get(index);
        for (src, keys) in [
            (&curve, ["label", "scale", "offset"]),
            (&result, ["values", "unit", "error"]),
        ] {
            for key in keys {
                let _ = Reflect::set(&trace, &key.into(), &field(src, key));
            }
        }
        math.push(&trace);
    }
    let group = Object::new();
    let _ = Reflect::set(&group, &"references".into(), &references);
    let _ = Reflect::set(&group, &"math".into(), &math);
    group.into()
}
