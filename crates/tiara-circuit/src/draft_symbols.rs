//! TIARA-owned TSM geometry shared by the frontend and print adapter.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::OnceLock;

use serde::Deserialize;

use crate::schematic_document::Part;
use crate::schematic_drawing::Bounds;

#[derive(Debug, Deserialize)]
pub struct Definition {
    #[serde(default, rename = "nativeStock")]
    pub native_stock: bool,
    pub bounds: Bounds,
    pub pins: Vec<DraftPin>,
    pub elements: Vec<Element>,
}

#[derive(Debug, Deserialize)]
pub struct DraftPin {
    pub name: String,
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Element {
    Path { d: String },
    Circle { cx: f32, cy: f32, r: f32 },
}

#[derive(Deserialize)]
struct Catalogue {
    symbols: BTreeMap<String, Definition>,
}

#[must_use]
pub fn definition(kind: &str) -> Option<&'static Definition> {
    static SYMBOLS: OnceLock<BTreeMap<String, Definition>> = OnceLock::new();
    SYMBOLS
        .get_or_init(|| {
            serde_json::from_str::<Catalogue>(include_str!("../../../glyph/symbols/draft.json"))
                .map(|catalogue| catalogue.symbols)
                .unwrap_or_default()
        })
        .get(kind)
}

impl Definition {
    #[must_use]
    pub fn matches(&self, part: &Part) -> bool {
        part.pins.len() == self.pins.len()
            && self.pins.iter().all(|pin| {
                part.pins.iter().any(|saved| {
                    saved.name == pin.name && saved.offset.x == pin.x && saved.offset.y == pin.y
                })
            })
    }

    /// Owned vector elements, in twelve-unit grid cells. No installed data.
    #[must_use]
    pub fn svg(&self) -> String {
        let mut out = String::new();
        for element in &self.elements {
            match element {
                Element::Path { d } => {
                    let _ = write!(
                        out,
                        "<path d=\"{}\"/>",
                        crate::schematic_drawing::attribute(d)
                    );
                }
                Element::Circle { cx, cy, r } => {
                    let _ = write!(out, "<circle cx=\"{cx}\" cy=\"{cy}\" r=\"{r}\"/>");
                }
            }
        }
        out
    }
}

#[cfg(test)]
#[path = "draft_symbols_tests.rs"]
mod draft_symbols_tests;
