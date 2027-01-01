//! Scope analysis and storage. Preserve JS signal identity across frame replays
//! and keep numeric sample arrays out of JSON, including signed zero and gaps.
#![allow(
    clippy::suboptimal_flops,
    reason = "match independent sample and threshold rounding"
)]
#![allow(
    clippy::cast_precision_loss,
    reason = "wasm32 sample indices always fit in a double"
)]

mod monitor;
mod search;
mod session;
mod storage;
pub(super) mod trigger;

use js_sys::{Array, Object, Reflect};
use wasm_bindgen::prelude::*;

fn get(value: &JsValue, key: &str) -> JsValue {
    if value.is_null() || value.is_undefined() {
        return JsValue::UNDEFINED;
    }
    Reflect::get(value, &key.into()).unwrap_or_default()
}

fn number(value: &JsValue, key: &str) -> f64 {
    get(value, key).as_f64().unwrap_or(f64::NAN)
}

fn set(value: &JsValue, key: &str, item: impl Into<JsValue>) {
    let _ = Reflect::set(value, &key.into(), &item.into());
}

fn array(value: &JsValue) -> Array {
    value.dyn_ref::<Array>().cloned().unwrap_or_default()
}

fn text(value: &JsValue, key: &str) -> String {
    get(value, key).as_string().unwrap_or_default()
}

fn copy(value: &JsValue) -> Object {
    Object::assign(&Object::new(), value.unchecked_ref())
}

mod controller;
mod panels;

fn index(value: &JsValue, key: &str) -> u32 {
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "indices select JS arrays with unsigned 32-bit keys"
    )]
    let result = number(value, key) as u32;
    result
}

fn invoke(target: &JsValue, key: &str, args: &Array) -> Result<JsValue, JsValue> {
    let method = get(target, key).dyn_into::<js_sys::Function>()?;
    method.apply(target, args)
}
