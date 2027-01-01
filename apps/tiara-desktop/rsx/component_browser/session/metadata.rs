use super::{ComponentBrowserSession, Entry};
use crate::component_browser::Basic;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub type Rows = Vec<(&'static str, String)>;

#[derive(Deserialize)]
pub struct Definitions {
    palette: Vec<Basic>,
    symbols: BTreeMap<String, Symbol>,
}

#[derive(Deserialize)]
struct Symbol {
    rail: Option<serde_json::Value>,
    pins: Vec<Pin>,
}

#[derive(Deserialize)]
struct Pin {
    name: String,
    x: f64,
    y: f64,
}

#[derive(Serialize)]
pub struct BasicPart<'a> {
    kind: &'a str,
    value: &'a str,
    pins: Vec<BasicPin<'a>>,
}

#[derive(Serialize)]
struct BasicPin<'a> {
    name: &'a str,
    offset: Offset,
}

#[derive(Serialize)]
struct Offset {
    x: f64,
    y: f64,
}

impl Definitions {
    pub fn part<'a>(&'a self, entry: &'a Entry) -> Option<BasicPart<'a>> {
        let kind = entry.kind.as_deref()?;
        let symbol = self.symbols.get(kind)?;
        let item = self.palette.iter().find(|item| item.kind == kind);
        Some(BasicPart {
            kind,
            value: item.map_or("", |item| &item.value),
            pins: symbol
                .pins
                .iter()
                .map(|pin| BasicPin {
                    name: &pin.name,
                    offset: Offset { x: pin.x, y: pin.y },
                })
                .collect(),
        })
    }

    fn fields(&self, entry: &Entry, kind: &str) -> Rows {
        let item = self.palette.iter().find(|item| item.kind == kind);
        let definition = self.symbols.get(kind);
        let rail = definition.is_some_and(|symbol| symbol.rail.is_some());
        let measurement = item.and_then(|item| item.measurement.as_ref());
        let mut rows = vec![("Library", "Built-in".into()), ("Name", entry.name.clone())];
        if let Some(item) = item.filter(|item| !item.value.is_empty()) {
            rows.push((if rail { "Net label" } else { "Value" }, item.value.clone()));
        }
        if let Some(detail) = measurement {
            rows.push(("Measurement", detail.clone()));
        }
        if let Some(symbol) = definition.filter(|symbol| !symbol.pins.is_empty()) {
            rows.push((
                "Pins",
                symbol
                    .pins
                    .iter()
                    .map(|pin| pin.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", "),
            ));
        }
        rows.push((
            "Footprint",
            if rail || measurement.is_some() {
                "Schematic only"
            } else {
                "Unassigned"
            }
            .into(),
        ));
        rows
    }
}

#[derive(Deserialize)]
pub struct ModelDrawing {
    pub symbol: SymbolStatus,
    part: Part,
}

#[derive(Deserialize)]
pub struct SymbolStatus {
    #[serde(default)]
    pub available: bool,
    #[serde(default)]
    pub notices: Vec<String>,
}

#[derive(Deserialize)]
struct Part {
    catalogue: Option<Catalogue>,
    registry: Option<Registry>,
    #[serde(default)]
    value: String,
    #[serde(default)]
    pins: Vec<PinName>,
}

#[derive(Deserialize)]
struct Catalogue {
    #[serde(default)]
    catalogue: String,
}

#[derive(Deserialize)]
struct Registry {
    #[serde(default)]
    library: String,
}

#[derive(Deserialize)]
struct PinName {
    name: String,
}

impl ComponentBrowserSession {
    pub(super) fn metadata(&self) -> Rows {
        let part = self.drawing.as_ref().map(|drawing| &drawing.part);
        if let Some(model) = &self.model {
            let library = part
                .and_then(|part| part.catalogue.as_ref())
                .map(|source| source.catalogue.as_str())
                .filter(|name| !name.is_empty())
                .unwrap_or("Model catalogue");
            let pins = model.pins.join(", ");
            return vec![
                ("Library", library.into()),
                ("Name", model.name.clone()),
                ("Manufacturer", model.maker.clone()),
                ("Category", model.category.clone()),
                ("Type", model.kind.clone()),
                (
                    "Pins",
                    if pins.is_empty() {
                        "Not specified".into()
                    } else {
                        pins
                    },
                ),
            ];
        }
        let Some(entry) = &self.component else {
            return Vec::new();
        };
        if let Some(kind) = &entry.kind {
            return self.definitions.fields(entry, kind);
        }
        let Some(part) = part else { return Vec::new() };
        let library = part
            .registry
            .as_ref()
            .map(|registry| registry.library.as_str())
            .filter(|name| !name.is_empty())
            .unwrap_or("Component registry");
        let name = self.family.as_ref().unwrap_or(entry);
        vec![
            ("Library", library.into()),
            ("Name", name.name.clone()),
            (
                "Variant",
                if self.family.is_some() {
                    entry.name.clone()
                } else {
                    String::new()
                },
            ),
            ("Value", part.value.clone()),
            (
                "Pins",
                part.pins
                    .iter()
                    .map(|pin| pin.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", "),
            ),
        ]
    }
}
