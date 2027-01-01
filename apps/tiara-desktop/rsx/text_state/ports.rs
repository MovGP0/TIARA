//! Native operations are supplied per request. A pending action keeps its
//! captured memo identity, but idle sessions hold no React callbacks.
use js_sys::{JsString, Promise};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(typescript_type = "object")]
    pub type Ports;
    #[wasm_bindgen(typescript_type = "object")]
    pub type Memo;
    #[wasm_bindgen(typescript_type = "object")]
    pub type Snapshot;

    #[wasm_bindgen(method, getter)]
    pub fn memo(this: &Ports) -> Memo;
    #[wasm_bindgen(method, getter)]
    pub fn body(this: &Ports) -> JsString;
    #[wasm_bindgen(method, getter)]
    pub fn range(this: &Ports) -> JsValue;

    #[wasm_bindgen(method)]
    pub fn busy(this: &Ports, value: bool);
    #[wasm_bindgen(method)]
    pub fn error(this: &Ports, reason: &JsValue);
    #[wasm_bindgen(method)]
    pub fn close(this: &Ports, accepted: bool);
    #[wasm_bindgen(method, catch)]
    pub fn selected(this: &Ports, body: &JsString, range: &JsValue) -> Result<JsString, JsValue>;
    #[wasm_bindgen(method, catch)]
    pub fn source(this: &Ports, raw: &JsValue) -> Result<JsString, JsValue>;
    #[wasm_bindgen(method, catch)]
    pub fn replacement(
        this: &Ports,
        snapshot: &Snapshot,
        raw: &JsValue,
    ) -> Result<JsString, JsValue>;
    #[wasm_bindgen(method)]
    pub fn invalid(this: &Ports, body: &JsString) -> JsValue;
    #[wasm_bindgen(method, catch)]
    pub fn validate(this: &Ports, body: &JsString) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch)]
    pub fn read(this: &Ports, session: &str) -> Result<Promise, JsValue>;
    #[wasm_bindgen(method, catch)]
    pub fn write(this: &Ports, session: &str, text: &JsValue) -> Result<Promise, JsValue>;
    #[wasm_bindgen(method, catch)]
    pub fn choose(this: &Ports, session: &str, body: &JsString) -> Result<Promise, JsValue>;
    #[wasm_bindgen(method, catch)]
    pub fn preview(
        this: &Ports,
        session: &str,
        body: &JsString,
        format: &JsValue,
    ) -> Result<Promise, JsValue>;
    #[wasm_bindgen(method, catch)]
    pub fn show(this: &Ports, content: &JsValue) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch)]
    pub fn submit(this: &Ports, session: &str) -> Result<Promise, JsValue>;
    #[wasm_bindgen(method, catch)]
    pub fn insert(this: &Ports) -> Result<bool, JsValue>;

    #[wasm_bindgen(method, js_name = getSnapshot)]
    pub fn snapshot(this: &Memo) -> Snapshot;
    #[wasm_bindgen(method, getter, js_name = body)]
    pub fn text(this: &Snapshot) -> JsString;
    #[wasm_bindgen(method, getter, js_name = range)]
    pub fn selection(this: &Snapshot) -> JsValue;
    #[wasm_bindgen(method, getter, js_name = textFormat)]
    pub fn format(this: &Snapshot) -> JsValue;
    #[wasm_bindgen(method, getter)]
    pub fn mode(this: &Snapshot) -> JsValue;

    #[wasm_bindgen(method, catch, js_name = assertCurrent)]
    pub fn current(this: &Memo, captured: &Snapshot) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch, js_name = assertUnchanged)]
    pub fn unchanged(this: &Memo, captured: &Snapshot) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch, js_name = changeMode)]
    pub fn change_mode(this: &Memo, mode: &str) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch, js_name = loadFile)]
    pub fn load(
        this: &Memo,
        captured: &Snapshot,
        body: &JsString,
        mode: &JsValue,
    ) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch)]
    pub fn replace(this: &Memo, captured: &Snapshot, text: &JsString) -> Result<(), JsValue>;
}
