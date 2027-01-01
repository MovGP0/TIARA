//! Shared workbench navigation and document commands.
mod bar;
mod keys;
mod menus;
mod navigation;
mod panels;
mod syntax;

use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

fn encode(value: &impl Serialize) -> Result<String, JsError> {
    Ok(serde_json::to_string(value)?)
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Context {
    inside_macro: bool,
    interactive_running: bool,
}
