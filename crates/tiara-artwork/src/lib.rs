// SPDX-License-Identifier: MIT
// Portions adapted with the author's permission from Johann Dirry's
// crates/signex-gerber/src/geometry.rs in MovGP0/signex at 27cbe4b36190.
// Copyright (c) 2026 Johann Dirry.
//! Ordered planar artwork, in millimetres with positive Y upwards.
#![forbid(unsafe_code)]
use serde::{Deserialize, Serialize};

/// Ordered fabrication files, independent of their storage container.
#[derive(Debug, PartialEq, Eq)]
pub struct FabricationBundle {
    pub files: Vec<FabricationFile>,
}

/// A regular file in the bundle. Paths are relative and use forward slashes.
#[derive(Debug, PartialEq, Eq)]
pub struct FabricationFile {
    pub path: String,
    pub bytes: Vec<u8>,
}

/// Files to overlay in the order specified by a fabrication job.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayerManifest {
    pub layers: Vec<LayerSource>,
}

/// Relative reference, resolved only by the application opening the job.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayerSource {
    pub path: String,
    pub function: Option<String>,
    pub polarity: Option<LayerPolarity>,
    pub kind: Option<LayerKind>,
}

/// A negative film depicts openings rather than material.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LayerPolarity {
    Positive,
    Negative,
}

/// Selects the artwork or hole reader when file names are ambiguous.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LayerKind {
    Artwork,
    Drill,
}

/// A point in Cartesian space, expressed in millimetres.
#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize, Serialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// Axis-aligned ink bounds in millimetres.
#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize, Serialize)]
pub struct Bounds {
    pub min: Point,
    pub max: Point,
}

/// Dark artwork adds material. Clear artwork removes it from the current layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PrimitivePolarity {
    Dark,
    Clear,
}

/// Standard RS-274X aperture shapes used by flashed items.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum ApertureShape {
    Circle {
        diameter: f64,
    },
    Rectangle {
        width: f64,
        height: f64,
    },
    Obround {
        width: f64,
        height: f64,
    },
    Polygon {
        diameter: f64,
        vertices: u8,
        rotation_degrees: f64,
    },
}

/// Renderer-independent drawing primitive.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Primitive {
    Stroke {
        start: Point,
        end: Point,
        width: f64,
        polarity: PrimitivePolarity,
    },
    Flash {
        position: Point,
        aperture: ApertureShape,
        polarity: PrimitivePolarity,
    },
    Region {
        points: Vec<Point>,
        polarity: PrimitivePolarity,
    },
}

/// One layer, composited independently in primitive order.
#[derive(Debug, PartialEq, Serialize)]
pub struct Artwork {
    pub primitives: Vec<Primitive>,
    pub bounds: Bounds,
}

impl Bounds {
    fn include(&mut self, p: Point, half_width: f64, half_height: f64) {
        self.min.x = self.min.x.min(p.x - half_width);
        self.min.y = self.min.y.min(p.y - half_height);
        self.max.x = self.max.x.max(p.x + half_width);
        self.max.y = self.max.y.max(p.y + half_height);
    }
}

impl Artwork {
    /// Returns no layer for an empty set of marks.
    #[must_use]
    pub fn from_primitives(primitives: Vec<Primitive>) -> Option<Self> {
        let mut bounds = Bounds {
            min: Point {
                x: f64::INFINITY,
                y: f64::INFINITY,
            },
            max: Point {
                x: f64::NEG_INFINITY,
                y: f64::NEG_INFINITY,
            },
        };
        for mark in &primitives {
            match mark {
                Primitive::Stroke {
                    start, end, width, ..
                } => {
                    for p in [start, end] {
                        bounds.include(*p, width * 0.5, width * 0.5);
                    }
                }
                Primitive::Flash {
                    position, aperture, ..
                } => {
                    let (width, height) = match *aperture {
                        ApertureShape::Circle { diameter }
                        | ApertureShape::Polygon { diameter, .. } => (diameter, diameter),
                        ApertureShape::Rectangle { width, height }
                        | ApertureShape::Obround { width, height } => (width, height),
                    };
                    bounds.include(*position, width * 0.5, height * 0.5);
                }
                Primitive::Region { points, .. } => {
                    for p in points {
                        bounds.include(*p, 0.0, 0.0);
                    }
                }
            }
        }
        (bounds.max.x > bounds.min.x && bounds.max.y > bounds.min.y)
            .then_some(Self { primitives, bounds })
    }
}
