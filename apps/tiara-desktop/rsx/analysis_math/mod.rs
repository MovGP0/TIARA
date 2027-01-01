//! Shared result-display algorithms. Only the small metadata objects are
//! copied, so unchanged traces, event lists and zoom history retain identity.
mod amplitude;
mod bus;
mod coordinates;
mod markers;

use js_sys::{Array, Object, Reflect};
use wasm_bindgen::{JsCast, JsValue};

trait Fields {
    fn field(&self, name: &str) -> JsValue;
    fn items(&self, name: &str) -> Array;
    fn copy_fields(&self) -> JsValue;
    fn put(&self, name: &str, value: &JsValue);
}

impl Fields for JsValue {
    fn field(&self, name: &str) -> Self {
        if self.is_object() {
            Reflect::get(self, &name.into()).unwrap_or_default()
        } else {
            Self::UNDEFINED
        }
    }

    fn items(&self, name: &str) -> Array {
        self.field(name).dyn_into().unwrap_or_else(|_| Array::new())
    }

    fn copy_fields(&self) -> Self {
        Object::assign(&Object::new(), self.unchecked_ref()).into()
    }

    fn put(&self, name: &str, value: &Self) {
        // Only used on newly allocated display objects.
        let _ = Reflect::set(self, &name.into(), value);
    }
}
