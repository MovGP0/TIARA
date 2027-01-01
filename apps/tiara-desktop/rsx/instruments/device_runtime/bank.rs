//! Registry ownership stays in the webview so the JS garbage collector can
//! reclaim the bank, devices, and subscriptions together on document close.
use super::Host;
use js_sys::{Array, Function, Map};
use std::collections::HashSet;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(typescript_type = "object")]
    type Part;
    #[wasm_bindgen(method, getter)]
    fn id(this: &Part) -> u32;
    #[wasm_bindgen(method, getter)]
    fn kind(this: &Part) -> String;
    #[wasm_bindgen(method, getter)]
    fn slot(this: &Host) -> u32;
    #[wasm_bindgen(method, getter)]
    fn device(this: &Host) -> String;
    #[wasm_bindgen(method)]
    fn invalidate(this: &Host);
}

#[wasm_bindgen]
pub fn schematic_device(
    entries: &Map,
    id: u32,
    kind: &str,
    device: &str,
    requested: Option<u32>,
    create: &Function,
) -> Result<JsValue, JsValue> {
    let key = JsValue::from_str(&format!("{id}/{kind}/{device}"));
    if entries.has(&key) {
        return Ok(entries.get(&key));
    }
    let mut taken = HashSet::new();
    entries.for_each(&mut |entry, _| {
        let host = entry.unchecked_ref::<Host>();
        if host.device() == device {
            taken.insert(host.slot());
        }
    });
    // Slots one and two belong to the temporary T&M instruments unless
    // the caller explicitly restores a saved slot.
    let mut slot = requested.unwrap_or(3);
    while taken.contains(&slot) {
        slot = slot
            .checked_add(1)
            .ok_or_else(|| js_sys::RangeError::new("No available device slot"))?;
    }
    let entry = create.call1(&JsValue::UNDEFINED, &slot.into())?;
    entries.set(&key, &entry);
    Ok(entry)
}

#[wasm_bindgen]
pub fn reconcile_devices(entries: &Map, parts: &JsValue) {
    let present: HashSet<_> = parts
        .unchecked_ref::<Array>()
        .iter()
        .map(|part| {
            let part = part.unchecked_ref::<Part>();
            (part.id(), part.kind())
        })
        .collect();
    entries.for_each(&mut |entry, key| {
        let part = entry.unchecked_ref::<Part>();
        let identity = (part.id(), part.kind());
        let host = entry.unchecked_ref::<Host>();
        if present.contains(&identity) {
            host.invalidate();
        } else {
            entries.delete(&key);
            host.disconnect();
        }
    });
}
