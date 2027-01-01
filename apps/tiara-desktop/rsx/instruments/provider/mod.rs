//! Panel subscriptions share one stream per sheet. Only temporary panels own
//! their subscription; a schematic runtime can continue recording when hidden.
mod bench;
use super::stream_state::{Fields, StreamCommand};
use js_sys::{Function, Map, Object};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct InstrumentSessions {
    streams: Map,
    create: Function,
}

fn method(target: &JsValue, name: &str) -> Result<Function, JsValue> {
    target.field(name).dyn_into()
}

impl InstrumentSessions {
    fn stream(&self, owner: &JsValue) -> Result<JsValue, JsValue> {
        let stream = self.streams.get(owner);
        if !stream.is_undefined() {
            return Ok(stream);
        }
        let delete: Function<fn(JsValue) -> JsValue> = self.streams.field("delete").dyn_into()?;
        let release = delete.bind1(&self.streams, owner);
        let stream = self.create.call2(&JsValue::UNDEFINED, owner, &release)?;
        self.streams.set(owner, &stream);
        Ok(stream)
    }
}

#[wasm_bindgen]
impl InstrumentSessions {
    #[wasm_bindgen(constructor)]
    pub fn new(create: Function) -> Self {
        Self {
            streams: Map::new(),
            create,
        }
    }

    pub fn attach(
        &self,
        owner: &JsValue,
        runtime: &JsValue,
        key: &JsValue,
        settings: &JsValue,
        receive: &Function,
    ) -> Result<(), JsValue> {
        if owner.is_truthy() {
            let stream = self.stream(owner)?;
            if runtime.is_truthy() {
                method(runtime, "attach")?.call3(runtime, &stream, settings, receive)?;
            } else {
                method(&stream, "set")?.call3(&stream, key, settings, receive)?;
            }
        }
        Ok(())
    }

    pub fn detach(&self, owner: &JsValue, runtime: &JsValue, key: &JsValue) -> Result<(), JsValue> {
        if owner.is_truthy() {
            if runtime.is_truthy() {
                method(runtime, "detach")?.call0(runtime)?;
            } else {
                let stream = self.streams.get(owner);
                if !stream.is_undefined() {
                    method(&stream, "remove")?.call1(&stream, key)?;
                }
            }
        }
        Ok(())
    }

    pub fn control(&self, owner: &JsValue, command: StreamCommand) -> Result<JsValue, JsValue> {
        if !owner.is_truthy() {
            return Err(js_sys::Error::new(match command {
                StreamCommand::Scope => "Oscilloscope disconnected.",
                StreamCommand::Generator => "Function generator disconnected.",
                StreamCommand::Power | StreamCommand::Bench => "Instrument disconnected.",
                _ => "Meter disconnected.",
            })
            .into());
        }
        self.stream(owner)
    }

    pub fn select(owner: &JsValue, signature: &JsValue, current: &JsValue) -> JsValue {
        let state = if !owner.is_truthy() {
            "disconnected"
        } else if current.field("owner") == *owner && current.field("settings") == *signature {
            return current.field("view");
        } else {
            "connecting"
        };
        let view: JsValue = Object::new().into();
        view.put("state", state);
        view
    }
}
