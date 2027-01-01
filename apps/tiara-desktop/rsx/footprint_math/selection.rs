use super::encode;
use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn symbol_read_only_format(format: &str) -> Option<String> {
    Some(
        match format {
            "ddb" => "TINA DDB",
            "tld" => "TINA TLD",
            "schlib" => "Altium SchLib",
            "intlib" => "Altium IntLib",
            _ => return None,
        }
        .into(),
    )
}

#[wasm_bindgen]
pub fn symbol_library_label(name: &str, format: &str) -> String {
    symbol_read_only_format(format).map_or_else(|| name.into(), |label| format!("{name} ({label})"))
}

type Bonds = Vec<Vec<(u32, IgnoredAny)>>;

#[derive(Deserialize)]
struct BondQuery {
    bonds: Option<Bonds>,
    disjoint: Option<Vec<u32>>,
}

#[wasm_bindgen]
pub fn symbol_has_bonds(input: &str, unit: u32) -> Result<bool, JsError> {
    let query: BondQuery = serde_json::from_str(input)?;
    if let Some(bonds) = query.bonds.filter(|groups| !groups.is_empty()) {
        return Ok(bonds.iter().flatten().any(|(owner, _)| *owner == unit));
    }
    Ok(query.disjoint.is_some_and(|units| units.contains(&unit)))
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Owner {
    unit: u32,
    style: u32,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Pin {
    #[serde(flatten)]
    owner: Owner,
    hidden: bool,
    electrical: String,
    number: String,
    functions: Option<Vec<IgnoredAny>>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Artwork {
    graphics: Vec<Owner>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Symbol {
    pins: Vec<Pin>,
    artwork: Artwork,
    body_styles: Vec<String>,
    power: Option<String>,
    bonds: Option<Vec<IgnoredAny>>,
    package_bonds: Option<Bonds>,
    include_in_bom: bool,
    on_board: bool,
    exclude_from_sim: bool,
}

impl Symbol {
    fn owners(&self) -> impl Iterator<Item = &Owner> {
        self.pins
            .iter()
            .map(|pin| &pin.owner)
            .chain(&self.artwork.graphics)
    }

    // Inspect the entire source. Filtering by style can hide electrical pins.
    fn mechanical(&self, unit: u32, style: u32) -> bool {
        if self.pins.iter().any(|pin| {
            pin.owner.unit == 0
                || pin.owner.unit == unit
                || pin.hidden
                || pin.electrical != "passive"
        }) || self.power.is_some()
            || self.bonds.as_ref().is_some_and(|b| !b.is_empty())
            || self.package_bonds.as_ref().is_some_and(|b| !b.is_empty())
            || !self.include_in_bom
            || !self.on_board
            || !self.exclude_from_sim
            || unit == 0
            || style == 0
            || self
                .body_styles
                .get(style as usize - 1)
                .is_none_or(|name| name.trim().is_empty())
        {
            return false;
        }
        let graphics = &self.artwork.graphics;
        let owner = if unit == 1 && self.pins.is_empty() && graphics.iter().all(|g| g.unit == 0) {
            0
        } else {
            unit
        };
        graphics
            .iter()
            .any(|g| g.unit == owner && (g.style == 0 || g.style == style))
    }
}

#[wasm_bindgen]
pub fn symbol_units(input: &str) -> Result<Vec<u32>, JsError> {
    let symbol: Symbol = serde_json::from_str(input)?;
    let units: BTreeSet<_> = symbol
        .owners()
        .map(|p| p.unit)
        .filter(|u| *u != 0)
        .collect();
    Ok(if units.is_empty() {
        vec![1]
    } else {
        units.into_iter().collect()
    })
}

#[wasm_bindgen]
pub fn symbol_unit_styles(input: &str, unit: u32) -> Result<Vec<u32>, JsError> {
    let symbol: Symbol = serde_json::from_str(input)?;
    let styles: BTreeSet<_> = symbol
        .owners()
        .filter(|p| p.unit == unit)
        .map(|p| p.style)
        .collect();
    let all = styles.is_empty() || styles.contains(&0);
    Ok((1..=u32::try_from(symbol.body_styles.len())?)
        .filter(|id| all || styles.contains(id))
        .collect())
}

#[derive(Deserialize)]
struct PlacementQuery {
    symbol: Option<Symbol>,
    pins: Vec<Pin>,
    supplies: Vec<Pin>,
    stacked: bool,
    valid_supplies: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PlacementResponse {
    valid_power: bool,
    mechanical: bool,
    supported: bool,
}

#[wasm_bindgen]
pub fn symbol_placement(input: &str, unit: u32, style: u32) -> Result<String, JsError> {
    let query: PlacementQuery = serde_json::from_str(input)?;
    let valid_power = query.symbol.as_ref().is_none_or(|s| s.power.is_none())
        || matches!(query.pins.as_slice(), [pin] if pin.functions.as_ref().is_none_or(Vec::is_empty)
            && matches!(pin.electrical.as_str(), "power_in" | "power_out"));
    let mechanical = query
        .symbol
        .as_ref()
        .is_some_and(|s| s.mechanical(unit, style));
    let mut numbers = BTreeSet::new();
    let supported = mechanical
        || valid_power
            && query.valid_supplies
            && query.stacked
            && !query.pins.is_empty()
            && query.pins.len() + query.supplies.len() <= 512
            && query
                .pins
                .iter()
                .chain(&query.supplies)
                .all(|p| !p.number.trim().is_empty() && numbers.insert(&p.number));
    encode(&PlacementResponse {
        valid_power,
        mechanical,
        supported,
    })
}
