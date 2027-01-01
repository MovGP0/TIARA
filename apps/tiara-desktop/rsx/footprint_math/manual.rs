use super::encode;
use crate::manual_footprint::{Item, Tool};
use crate::manual_tools::{draw, free_number, moved};
use serde::Deserialize;
use serde_json::Value;
use wasm_bindgen::prelude::*;

type InputPoint = [Option<f64>; 2];

#[wasm_bindgen]
pub fn manual_draw(input: &str) -> Result<String, JsError> {
    let (kind, start, to, items): (Tool, InputPoint, InputPoint, Vec<Item>) =
        serde_json::from_str(input)?;
    encode(&draw(
        kind,
        start.map(|n| n.unwrap_or(f64::NAN)),
        to.map(|n| n.unwrap_or(f64::NAN)),
        &items,
    ))
}

#[wasm_bindgen]
pub fn manual_duplicate(input: &str, distance: f64) -> Result<String, JsError> {
    let (item, items): (Item, Vec<Item>) = serde_json::from_str(input)?;
    let mut patch = moved(&item, [distance; 2]).fields;
    patch.retain(|key, _| matches!(key.as_str(), "at" | "center" | "start" | "mid" | "end"));
    if item.kind == Tool::Pad {
        patch.insert("number".into(), Value::String(free_number(&items)));
    }
    encode(&patch)
}

#[derive(Deserialize)]
struct ManualQuery {
    name: String,
    origin: InputPoint,
    items: Vec<Item>,
}

#[wasm_bindgen]
pub fn manual_local_error(input: &str) -> Result<Option<String>, JsError> {
    let spec: ManualQuery = serde_json::from_str(input)?;
    if spec.name.trim().is_empty() {
        return Ok(Some("Enter a footprint name.".into()));
    }
    if spec.origin.contains(&None) {
        return Ok(Some("Enter both origin coordinates.".into()));
    }
    for (index, item) in spec.items.iter().enumerate() {
        let n = index + 1;
        if item.fields.values().any(|field| {
            field.is_null()
                || field
                    .as_array()
                    .is_some_and(|a| a.iter().any(Value::is_null))
        }) {
            return Ok(Some(format!("Complete the dimensions of item {n}.")));
        }
        if item
            .fields
            .get("layers")
            .and_then(Value::as_array)
            .is_some_and(Vec::is_empty)
        {
            return Ok(Some(format!("Select at least one layer for item {n}.")));
        }
    }
    Ok(None)
}
