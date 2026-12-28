//! Author a new, unlinked library footprint. These types never accept
//! imported records, board identifiers, connections or raw S-expressions.
use crate::generate::validate_name;
use serde::Deserialize;
use std::io::Result;
use tiara_kicad_sexpr::invalid;

mod check;
mod encode;
mod overlap;
#[cfg(test)]
mod tests;

type Point = [f64; 2];

/// Positions are absolute top-view millimetres, X right and Y down.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spec {
    pub name: String,
    pub origin: Point,
    pub items: Vec<Item>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Mount {
    ThroughHole,
    Front,
    Back,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Shape {
    Circle,
    Rect,
    Oval,
    Roundrect,
}

/// Each drawing may appear on several named layers. Pads have one logical
/// number, one placement and an optional inner copper size on a shared bore.
#[derive(Clone, Debug, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Item {
    Pad {
        number: String,
        mount: Mount,
        shape: Shape,
        at: Point,
        size: Point,
        rotation: f64,
        drill: Option<Point>,
        inner_size: Option<Point>,
        mask: bool,
        paste: bool,
    },
    Line {
        start: Point,
        end: Point,
        width: f64,
        layers: Vec<String>,
    },
    Rect {
        start: Point,
        end: Point,
        width: f64,
        layers: Vec<String>,
    },
    Circle {
        center: Point,
        end: Point,
        width: f64,
        layers: Vec<String>,
    },
    Arc {
        start: Point,
        mid: Point,
        end: Point,
        width: f64,
        layers: Vec<String>,
    },
    Text {
        at: Point,
        rotation: f64,
        size: f64,
        width: f64,
        text: String,
        layers: Vec<String>,
    },
}

impl Spec {
    /// Suggest a portable new library member name.
    ///
    /// # Errors
    /// Rejects names unsuitable as a filename or quoted footprint identifier.
    pub fn filename(&self) -> Result<String> {
        validate_name(&self.name)?;
        Ok(format!("{}.kicad_mod", self.name))
    }
}

/// Render a new library member, including unfinished drawings without pads
/// so the same path can be used for a live preview.
///
/// # Errors
/// Rejects invalid dimensions or drawing commands, duplicate terminals,
/// unsuitable drill geometry and overlapping pads.
pub fn footprint(spec: &Spec) -> Result<String> {
    validate_name(&spec.name)?;
    let (items, bounds) = check::normalize(spec)?;
    overlap::check(&items)?;
    encode::write(&spec.name, &items, bounds)
}
