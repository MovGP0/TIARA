//! TIARA-owned TSM geometry shared by the frontend and print adapter.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::OnceLock;

use serde::Deserialize;

use crate::schematic_document::Part;
use crate::schematic_drawing::Bounds;

#[derive(Debug, Deserialize)]
pub struct Definition {
    rail: Option<Rail>,
    pub instrument: Option<Instrument>,
    #[serde(default, rename = "nativeStock")]
    pub native_stock: bool,
    pub bounds: Bounds,
    pub pins: Vec<DraftPin>,
    pub elements: Vec<Element>,
}

#[derive(Debug, Deserialize)]
struct Rail {
    name: String,
    group: String,
    label: String,
}

#[derive(Debug, Deserialize)]
pub struct Instrument {
    pub name: String,
    pub designator: String,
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

#[derive(Default, Deserialize)]
struct Catalogue {
    symbols: BTreeMap<String, Definition>,
    #[serde(default)]
    placements: BTreeMap<String, Definition>,
    #[serde(default)]
    legacy: BTreeMap<String, Vec<Definition>>,
}

fn catalogue() -> &'static Catalogue {
    static SYMBOLS: OnceLock<Catalogue> = OnceLock::new();
    SYMBOLS.get_or_init(|| {
        [
            include_str!("../../../glyph/symbols/draft.json"),
            include_str!("../../../glyph/symbols/instruments.json"),
        ]
        .into_iter()
        .filter_map(|source| serde_json::from_str::<Catalogue>(source).ok())
        .fold(Catalogue::default(), |mut all, items| {
            all.symbols.extend(items.symbols);
            all.placements.extend(items.placements);
            all.legacy.extend(items.legacy);
            all
        })
    })
}

/// Original layout for older drafts and formats with implicit pin positions.
#[must_use]
pub fn definition(kind: &str) -> Option<&'static Definition> {
    catalogue().symbols.get(kind)
}

/// Use the current terminal layout when placing a new device.
#[must_use]
pub fn placement(kind: &str) -> Option<&'static Definition> {
    catalogue()
        .placements
        .get(kind)
        .or_else(|| definition(kind))
}

/// Resolve the drawing from the saved pin offsets, preserving inline meters.
#[must_use]
pub fn for_part(part: &Part) -> Option<&'static Definition> {
    catalogue()
        .placements
        .get(&part.kind)
        .into_iter()
        .chain(catalogue().legacy.get(&part.kind).into_iter().flatten())
        .chain(definition(&part.kind))
        .find(|d| d.matches(part))
}

/// The initial net label is shared by the palette and the editor.
#[must_use]
pub fn power_default(kind: &str) -> Option<&'static str> {
    Some(&definition(kind)?.rail.as_ref()?.label)
}

/// One entry per drawing, regardless of the labels used on a sheet.
pub fn power_symbols() -> impl Iterator<Item = (&'static str, &'static str)> {
    catalogue()
        .symbols
        .iter()
        .filter_map(|(kind, symbol)| Some((kind.as_str(), symbol.rail.as_ref()?.name.as_str())))
}

#[must_use]
pub fn power_group(kind: &str) -> Option<&'static str> {
    Some(&definition(kind)?.rail.as_ref()?.group)
}

/// Only TIARA's one-contact rail drawings act as built-in net markers.
#[must_use]
pub fn power_marker(part: &Part) -> bool {
    part.catalogue.is_none()
        && part.registry.is_none()
        && definition(&part.kind).is_some_and(|d| d.rail.is_some() && d.matches(part))
}

/// Instruments represented by dedicated functional blocks in a draft.
pub fn bench_instruments() -> impl Iterator<Item = (&'static str, &'static str)> {
    catalogue().symbols.iter().filter_map(|(kind, symbol)| {
        Some((kind.as_str(), symbol.instrument.as_ref()?.name.as_str()))
    })
}

/// Includes the original inline meter symbols for the instrument palette.
#[must_use]
pub fn is_instrument(kind: &str) -> bool {
    matches!(
        kind,
        "Voltmeter" | "Ammeter" | "Ohmmeter" | "ImpedanceMeter"
    ) || definition(kind).is_some_and(|symbol| symbol.instrument.is_some())
}

/// These symbols attach to existing nets. The acquisition session supplies
/// their active loads and generators, never a permanent SPICE component.
#[must_use]
pub fn is_bench_instrument(part: &Part) -> bool {
    part.catalogue.is_none()
        && part.registry.is_none()
        && for_part(part).is_some_and(|d| d.instrument.is_some())
}

impl Definition {
    #[must_use]
    pub fn matches(&self, part: &Part) -> bool {
        if self.instrument.is_some() {
            // Channel pairs must retain their order even when turned or mirrored.
            return self.pins.len() == part.pins.len()
                && self.pins.iter().zip(&part.pins).all(|(pin, saved)| {
                    saved.name == pin.name && saved.offset.x == pin.x && saved.offset.y == pin.y
                });
        }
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
        if self.instrument.is_some() {
            for pin in &self.pins {
                let (x, anchor) = if pin.x < 0 {
                    (-43, "start")
                } else {
                    (43, "end")
                };
                let _ = write!(
                    out,
                    "<text x=\"{x}\" y=\"{}\" text-anchor=\"{anchor}\" font-size=\"10\" stroke=\"none\" fill=\"currentColor\">{}</text>",
                    pin.y * 12 + 3,
                    crate::schematic_drawing::attribute(&pin.name)
                );
            }
        }
        out
    }
}

#[cfg(test)]
#[path = "draft_symbols_tests.rs"]
mod draft_symbols_tests;
