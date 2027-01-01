//! Keep the latest draft visible until every overlapping edit has settled.
//! Native readings and transient instrument commands do not update preferences.
use super::Fields;
use js_sys::Promise;
use std::{cell::Cell, rc::Rc};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, future_to_promise};

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(typescript_type = "object")]
    pub type BenchPort;

    #[wasm_bindgen(method, catch)]
    fn bench(this: &BenchPort, command: &JsValue) -> Result<Promise, JsValue>;
    #[wasm_bindgen(method, catch)]
    fn save(this: &BenchPort, settings: &JsValue) -> Result<(), JsValue>;
    #[wasm_bindgen(method, js_name = setDraft)]
    fn set_draft(this: &BenchPort, settings: &JsValue);
    #[wasm_bindgen(method)]
    fn report(this: &BenchPort, message: &JsValue);
}

#[derive(Default)]
#[wasm_bindgen]
pub struct BenchEdits {
    pending: Rc<Cell<usize>>,
}

#[wasm_bindgen]
impl BenchEdits {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn send(&self, port: BenchPort, command: &JsValue) -> Promise {
        let settings = command.field("settings");
        let editing = !settings.is_undefined();
        let persist = editing || command.field("scan") == "single";
        let pending = Rc::clone(&self.pending);
        if editing {
            pending.set(pending.get() + 1);
            port.set_draft(&settings);
        }
        let request = port.bench(command);
        future_to_promise(async move {
            let response = match request {
                Ok(promise) => JsFuture::from(promise).await,
                Err(reason) => Err(reason),
            };
            let result = response.and_then(|panel| {
                if persist {
                    port.save(&panel.field("settings"))?;
                }
                Ok(())
            });
            match result {
                Ok(()) => port.report(&JsValue::from_str("")),
                Err(reason) => {
                    let message = reason.dyn_ref::<js_sys::Error>().map_or_else(
                        || js_sys::JsString::from(reason.clone()),
                        js_sys::Error::message,
                    );
                    port.report(&message);
                }
            }
            if editing {
                pending.set(pending.get() - 1);
                if pending.get() == 0 {
                    port.set_draft(&JsValue::UNDEFINED);
                }
            }
            Ok(JsValue::UNDEFINED)
        })
    }
}
