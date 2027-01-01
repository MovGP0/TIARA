//! Detached tools share a projected subtree, keeping the instrument and its
//! hardware in the owner window. Keys identify DOM nodes across snapshots.

mod controls;
mod display;
mod layout;
mod projection;

use std::collections::BTreeMap;

use js_sys::WeakMap;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use wasm_bindgen::{JsCast, JsValue, convert::TryFromJsValue};
use web_sys::{Element, HtmlInputElement, HtmlSelectElement, HtmlTextAreaElement};

fn decode<T: DeserializeOwned>(json: &str) -> Result<T, JsValue> {
    serde_json::from_str(json).map_err(|error| JsValue::from_str(&error.to_string()))
}

fn encode<T: Serialize>(value: &T) -> Result<String, JsValue> {
    serde_json::to_string(value).map_err(|error| JsValue::from_str(&error.to_string()))
}

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum NodeView {
    Text(String),
    Element(ElementView),
}

#[derive(Serialize, Deserialize)]
struct ElementView {
    key: u32,
    tag: String,
    svg: bool,
    attrs: BTreeMap<String, String>,
    children: Vec<NodeView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    value: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    checked: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pixels: Option<String>,
}

type Keys = WeakMap<Element, JsValue>;

fn lookup(keys: &Keys, element: &Element) -> Option<u32> {
    u32::try_from_js_value_ref(&keys.get_checked(element)?)
}

fn field_value(element: &Element) -> Option<String> {
    element
        .dyn_ref::<HtmlInputElement>()
        .map(HtmlInputElement::value)
        .or_else(|| {
            element
                .dyn_ref::<HtmlTextAreaElement>()
                .map(HtmlTextAreaElement::value)
        })
        .or_else(|| {
            element
                .dyn_ref::<HtmlSelectElement>()
                .map(HtmlSelectElement::value)
        })
}
