use super::{Device, Fields, part_by_id, tag};
use js_sys::{Array, Function, Map, Object};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn instrument_probe(part: &JsValue, devices: &JsValue) -> JsValue {
    if !part.is_truthy()
        || ["hidden", "catalogue", "registry"]
            .iter()
            .any(|key| part.field(key).is_truthy())
    {
        return JsValue::UNDEFINED;
    }
    let device = devices.field(&part.text("kind"));
    if tag::<Device>(&device).is_some_and(|kind| !kind.quick()) {
        device
    } else {
        JsValue::UNDEFINED
    }
}

fn details(sheet: &JsValue, picked: &JsValue, palette: &Array) -> JsValue {
    let kind = picked.field("kind");
    let id = picked.field("id");
    let name = palette
        .iter()
        .find(|entry| entry.field("kind") == kind)
        .map_or(kind, |entry| entry.field("name"));
    let pins = sheet
        .field("instrumentTerminals")
        .field(&id.as_f64().unwrap_or_default().to_string());
    record! {
        "id":id,
        "name":picked.field("label"),
        "model":name,
        "pins":pins,
    }
}

fn request(owner: &JsValue, part: &JsValue) -> JsValue {
    record! {
        "owner":owner.clone(),
        "kind":part.field("kind"),
        "id":part.field("id"),
    }
}

#[wasm_bindgen]
pub fn instrument_rack(
    sheet: &JsValue,
    entries: &Array,
    devices: &JsValue,
    palette: &Array,
    log_snapshot: &Function,
) -> Result<JsValue, JsValue> {
    let owner = sheet.field("interactiveOwner");
    if !owner.is_truthy() {
        return Ok(JsValue::UNDEFINED);
    }
    let selected = sheet.items("selected");
    let picked = if selected.length() == 1 {
        part_by_id(sheet, &selected.get(0))
    } else {
        JsValue::UNDEFINED
    };
    let open = Map::new();
    let rows = Map::new();
    let logs = Array::new();
    let panel = if instrument_probe(&picked, devices).is_truthy() {
        open.set(&picked.field("id"), &request(&owner, &picked));
        details(sheet, &picked, palette)
    } else if entries.length() == 0 {
        return Ok(JsValue::UNDEFINED);
    } else {
        JsValue::NULL
    };
    let parts = sheet.items("parts");
    for entry in entries.iter() {
        let id = entry.field("id");
        let kind = entry.field("kind");
        let Some(part) = parts
            .iter()
            .find(|part| part.field("id") == id && part.field("kind") == kind)
        else {
            continue;
        };
        let key = JsValue::from_str(&format!(
            "{}/{}",
            entry.text("device"),
            id.as_f64().unwrap_or_default()
        ));
        let label = part.field("label");
        let log = log_snapshot.call2(&JsValue::UNDEFINED, &entry, &label)?;
        let status = entry.field("scopeStatus");
        let view = entry.field("view");
        let error = if view.field("state") == "error" {
            view.field("message")
        } else {
            JsValue::NULL
        };
        let show = part != picked && instrument_probe(&part, devices).is_truthy();
        rows.set(&key, &record! {"entry":entry,"name":label});
        open.set(&id, &request(&owner, &part));
        logs.push(&record! {
            "key":key,
            "id":id,
            "log":log,
            "status":if status.is_truthy(){status}else{JsValue::NULL},
            "error":error,
            "show":show,
        });
    }
    Ok(record! {
        "snapshot":record!{"picked":panel,"logs":logs},
        "open":open,
        "rows":rows,
    })
}
