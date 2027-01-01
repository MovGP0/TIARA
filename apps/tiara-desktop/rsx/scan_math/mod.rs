//! Match saved schematic pins to current or historical symbol geometry.
//! Return an index into the shared drawing catalogue so the renderer can reuse
//! the original paths without copying them across the Wasm boundary per part.
use serde::Deserialize;
use std::collections::BTreeMap;
use wasm_bindgen::prelude::*;

#[derive(Deserialize, PartialEq)]
struct Offset {
    x: f64,
    y: f64,
}

#[derive(Deserialize)]
struct SavedPin {
    name: String,
    offset: Offset,
}

#[derive(Deserialize)]
struct Pin {
    name: String,
    #[serde(flatten)]
    offset: Offset,
}

#[derive(Deserialize)]
struct Bounds {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}

#[derive(Deserialize)]
struct Symbol {
    pins: Vec<Pin>,
    bounds: Bounds,
    instrument: Option<serde::de::IgnoredAny>,
    rail: Option<serde::de::IgnoredAny>,
    #[serde(default, rename = "nativeStock")]
    native_stock: bool,
}

impl Symbol {
    fn matches(&self, saved: &[SavedPin]) -> bool {
        self.pins.len() == saved.len()
            && self.pins.iter().enumerate().all(|(index, pin)| {
                let candidate = if self.instrument.is_some() {
                    saved.get(index)
                } else {
                    saved.iter().find(|item| item.name == pin.name)
                };
                candidate.is_some_and(|item| item.name == pin.name && item.offset == pin.offset)
            })
    }
}

#[wasm_bindgen]
pub struct DraftCatalogue(BTreeMap<String, Vec<Symbol>>);

#[wasm_bindgen]
impl DraftCatalogue {
    #[wasm_bindgen(constructor)]
    pub fn new(variants: &str) -> Result<Self, JsError> {
        Ok(Self(serde_json::from_str(variants)?))
    }

    pub fn definition(&self, kind: &str, pins: &str) -> Option<usize> {
        let variants = self.0.get(kind)?;
        let saved: Vec<SavedPin> = serde_json::from_str(pins).ok()?;
        variants.iter().position(|variant| variant.matches(&saved))
    }

    pub fn view_box(&self, kind: &str) -> String {
        let Some(symbol) = self
            .0
            .get(kind)
            .and_then(|items| items.first())
            .filter(|item| item.instrument.is_some() || item.rail.is_some())
        else {
            return "-44 -44 88 88".into();
        };
        let bounds = &symbol.bounds;
        format!(
            "{} {} {} {}",
            bounds.left - 6.0,
            bounds.top - 6.0,
            bounds.right - bounds.left + 12.0,
            bounds.bottom - bounds.top + 12.0
        )
    }

    pub fn placement_reason(&self, kind: &str, native: bool) -> Option<String> {
        let symbol = self.0.get(kind)?.first()?;
        (native && !symbol.native_stock)
            .then(|| format!("Native TSC placement is not supported for {kind}."))
    }
}
