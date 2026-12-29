//! A millimetre PCB layout with front and optional back routing.
//! Coordinates grow downwards. Rotations are clockwise about the package origin.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

mod annotation;
mod checks;
mod fpl;
mod geometry;
mod graphics;
mod handoff;
mod kicad;
mod legend;
mod placement;
mod routing;
mod rules;
#[cfg(test)]
mod tests;
mod topola;

pub use annotation::{FieldChange, ForwardChanges, NetRename, PadChange};
pub use checks::{DrcIssue, DrcKind, DrcTarget};
pub use fpl::{Face, FplSource, Stack, fpl_footprint};
pub use graphics::{MAX_GRAPHIC_POINTS, MAX_GRAPHICS};
pub use legend::{Legend, LegendLayer};
pub use rules::{BoardTemplate, Layer, NetClass, NetRule, Rules};
pub use topola::Topola;

pub type Point = [f64; 2];
pub const TRACK_WIDTH: f64 = 0.25;
pub const CLEARANCE: f64 = 0.2;
const LIMIT: f64 = 2000.0;
const MAX_SHAPES: usize = 20_000;
const EPS: f64 = 1e-8;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Layout {
    pub width: f64,
    pub height: f64,
    pub rules: Rules,
    pub parts: Vec<Package>,
    pub tracks: Vec<Track>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub legends: Vec<Legend>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Package {
    pub reference: String,
    pub value: String,
    pub footprint: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fpl: Option<FplSource>,
    pub at: Option<Point>,
    pub rotation: u16,
    pub pads: Vec<Land>,
    /// Artwork in the same footprint-local axes as the pads.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub graphics: Vec<tiara_parts::FootprintGraphic>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Land {
    pub number: String,
    pub at: Point,
    pub size: Point,
    pub angle: f64,
    pub kind: String,
    pub shape: String,
    pub drill: Option<Point>,
    /// Actual radius in millimetres, not the footprint file's ratio.
    pub radius: Option<f64>,
    pub net: Option<String>,
    pub layers: Vec<String>,
    /// Alternate copper around the same plated hole. Front routing uses
    /// the ordinary dimensions and position above.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stack: Option<Stack>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Track {
    pub net: String,
    pub layer: Layer,
    pub width: f64,
    pub points: Vec<Point>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Edit {
    Place {
        reference: String,
        at: Option<Point>,
        rotation: u16,
    },
    #[serde(deserialize_with = "empty_edit")]
    AutoPlace,
    #[serde(deserialize_with = "empty_edit")]
    AutoRoute,
    Route {
        net: String,
        points: Vec<Point>,
    },
    RouteOn {
        net: String,
        points: Vec<Point>,
        layer: Layer,
    },
    Rules {
        rules: Rules,
        resize: bool,
    },
    RemoveTrack {
        index: usize,
    },
    Reshape {
        index: usize,
        points: Vec<Point>,
    },
    Legend {
        index: Option<usize>,
        legend: Legend,
    },
    RemoveLegend {
        index: usize,
    },
    #[serde(deserialize_with = "empty_edit")]
    ClearTracks,
    Resize {
        width: f64,
        height: f64,
    },
}

// Serde otherwise ignores extra fields on internally tagged unit variants.
fn empty_edit<'de, D: serde::Deserializer<'de>>(input: D) -> Result<(), D::Error> {
    if BTreeMap::<String, Option<serde::de::IgnoredAny>>::deserialize(input)?.is_empty() {
        Ok(())
    } else {
        Err(serde::de::Error::custom(
            "This PCB command takes no arguments.",
        ))
    }
}

fn dimensions(size: Point) -> bool {
    size.into_iter().all(|mm| mm > EPS && mm <= LIMIT)
}

fn location(at: Point) -> bool {
    at.into_iter().all(|v| v.abs() <= LIMIT)
}

fn text(value: &str) -> bool {
    value.len() <= 4096 && !value.chars().any(char::is_control)
}

fn name(value: &str) -> bool {
    text(value) && !value.is_empty() && value.trim() == value
}

impl Land {
    fn validate(&self) -> Result<(), String> {
        if !location(self.at) || !dimensions(self.size) || !self.angle.is_finite() {
            return Err("Invalid pad size, angle or location.".into());
        }
        let [w, h] = self.size;
        match (self.shape.as_str(), self.radius) {
            ("rect" | "oval", None) => {}
            ("circle", None) if (w - h).abs() < EPS => {}
            ("roundrect", Some(r)) if r >= 0.0 && r <= w.min(h) * 0.5 => {}
            _ => {
                return Err(format!(
                    "Unsupported {} pad shape, dimensions or radius.",
                    self.shape
                ));
            }
        }
        if !text(&self.number)
            || self.number.trim() != self.number
            || self.net.as_deref().is_some_and(|net| {
                !name(net) || self.number.is_empty() || self.kind == "np_thru_hole"
            })
        {
            return Err("Invalid pad number or net assignment.".into());
        }
        let layers: BTreeSet<_> = self.layers.iter().map(String::as_str).collect();
        let correct = match (self.kind.as_str(), self.drill) {
            ("smd", None) => {
                layers.contains("F.Cu")
                    && layers
                        .iter()
                        .all(|&s| matches!(s, "F.Cu" | "F.Mask" | "F.Paste"))
            }
            ("thru_hole" | "np_thru_hole", Some([dx, dy])) => {
                dimensions([dx, dy])
                    && dx <= w
                    && dy <= h
                    && layers.contains("*.Cu")
                    && layers.iter().all(|&s| {
                        matches!(s, "*.Cu" | "*.Mask" | "F.Mask" | "B.Mask")
                            || self.stack.is_some() && matches!(s, "F.Paste" | "B.Paste")
                    })
                    && !(layers.contains("*.Mask")
                        && (layers.contains("F.Mask") || layers.contains("B.Mask")))
            }
            _ => false,
        };
        if !correct || layers.len() != self.layers.len() {
            return Err(format!(
                "Unsupported {} pad layers or drill. Use front SMD or through holes.",
                self.kind
            ));
        }
        if let Some(stack) = &self.stack {
            stack.validate(self)?;
        }
        Ok(())
    }
}

impl Track {
    fn validate(&self) -> Result<(), String> {
        if !(name(&self.net) && self.width > EPS && self.width <= LIMIT)
            || self.points.len() < 2
            || self.points.len() > MAX_SHAPES
            || !self.points.iter().copied().all(location)
            || self
                .points
                .windows(2)
                .any(|p| geometry::length(p[0], p[1]) < EPS)
        {
            return Err(
                "A track needs a net, positive width and distinct consecutive points.".into(),
            );
        }
        Ok(())
    }
}

impl Layout {
    /// Check supported geometry and ownership, leaving incomplete placements,
    /// disconnected pads and manufacturing conflicts available for editing.
    ///
    /// # Errors
    /// Returns the first invalid field or inconsistent assignment.
    pub fn validate(&self) -> Result<(), String> {
        if !dimensions([self.width, self.height]) {
            return Err("Board dimensions must be positive and at most 2000 mm.".into());
        }
        self.validate_legends([self.width, self.height])?;
        let mut refs = BTreeSet::new();
        let mut nets = BTreeSet::new();
        let mut shapes = 0;
        let mut artwork = graphics::Counts::default();
        for package in &self.parts {
            if let Some(source) = &package.fpl {
                source.validate()?;
            }
            if !name(&package.reference)
                || !refs.insert(package.reference.to_ascii_lowercase())
                || !name(&package.footprint)
                || !text(&package.value)
                || package.pads.is_empty()
                || package.at.is_some_and(|p| !location(p))
                || !matches!(package.rotation, 0 | 90 | 180 | 270)
            {
                return Err(format!(
                    "Check the reference, footprint, position and rotation of {}.",
                    package.reference
                ));
            }
            shapes += package.pads.len();
            if shapes > MAX_SHAPES {
                return Err("Too many pads for this PCB editor.".into());
            }
            artwork.validate(package)?;
            let mut owners = BTreeMap::new();
            for pad in &package.pads {
                pad.validate()
                    .map_err(|why| format!("{} pad {}: {why}", package.reference, pad.number))?;
                if !pad.number.is_empty()
                    && owners
                        .insert(&pad.number, &pad.net)
                        .is_some_and(|net| net != &pad.net)
                {
                    return Err(format!(
                        "{} pad {} has conflicting nets.",
                        package.reference, pad.number
                    ));
                }
                if let Some(net) = &pad.net {
                    nets.insert(net.as_str());
                }
            }
        }
        self.rules.validate(&nets)?;
        for track in &self.tracks {
            track.validate()?;
            self.rules.check_layer(track.layer)?;
            shapes += track.points.len() - 1;
            if shapes > MAX_SHAPES {
                return Err("Too many copper segments for this PCB editor.".into());
            }
            if !nets.contains(track.net.as_str()) {
                return Err(format!("Track belongs to an unknown net {}.", track.net));
            }
        }
        Ok(())
    }

    /// Check actual copper connectivity and design rules on each face.
    #[must_use]
    pub fn issues(&self) -> Vec<String> {
        match self.validate() {
            Ok(()) => checks::issues(self),
            Err(error) => vec![error],
        }
    }

    /// Apply one editing command. Existing tracks remain at their drawn locations
    /// when a package moves, so dangling connections can be inspected and rerouted.
    ///
    /// # Errors
    /// Rejects invalid edits, unsupported geometry, blocked tracks and unknown owners.
    pub fn apply(&mut self, edit: &Edit) -> Result<(), String> {
        self.validate()?;
        match edit {
            Edit::Place {
                reference,
                at,
                rotation,
            } => {
                if at.is_some_and(|point| !location(point))
                    || !matches!(*rotation, 0 | 90 | 180 | 270)
                {
                    return Err("Use a valid placement and a multiple of 90 degrees.".into());
                }
                let part = self
                    .parts
                    .iter_mut()
                    .find(|p| &p.reference == reference)
                    .ok_or("Unknown PCB component.")?;
                part.at = *at;
                part.rotation = *rotation;
            }
            Edit::Resize { width, height } => {
                if !dimensions([*width, *height]) {
                    return Err("Board dimensions must be positive and at most 2000 mm.".into());
                }
                self.validate_legends([*width, *height])?;
                self.width = *width;
                self.height = *height;
            }
            Edit::AutoPlace => placement::place(self)?,
            Edit::AutoRoute => routing::auto(self)?,
            Edit::Route { net, points } => routing::manual(self, net, points)?,
            Edit::RouteOn { net, points, layer } => {
                self.rules.check_layer(*layer)?;
                routing::manual_on(self, net, points, *layer)?;
            }
            Edit::Rules { rules, resize } => self.apply_rules(rules, *resize)?,
            Edit::Reshape { index, points } => routing::reshape(self, *index, points)?,
            Edit::Legend { index, legend } => self.set_legend(*index, legend)?,
            Edit::RemoveLegend { index } => self.remove_legend(*index)?,
            Edit::RemoveTrack { index } => {
                if *index >= self.tracks.len() {
                    return Err("Unknown PCB track.".into());
                }
                self.tracks.remove(*index);
            }
            Edit::ClearTracks => self.tracks.clear(),
        }
        Ok(())
    }
}
