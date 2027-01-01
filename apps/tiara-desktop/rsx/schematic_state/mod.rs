//! Shared schematic interaction and drawing layers. Screen coordinates are
//! measured in CSS pixels. All edits, previews and markers use sheet units.
mod controls;
mod gestures;
mod keys;
mod layers;
mod wires;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Default, Deserialize, Serialize, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub fn snap(self) -> Self {
        Self {
            x: js_sys::Math::round(self.x),
            y: js_sys::Math::round(self.y),
        }
    }

    // Marker endpoints round negative half-grid values away from zero.
    const fn marker(self) -> Self {
        Self {
            x: self.x.round(),
            y: self.y.round(),
        }
    }

    pub const fn offset(self, origin: Self) -> Self {
        Self {
            x: self.x - origin.x,
            y: self.y - origin.y,
        }
    }
}

#[derive(Clone, Copy, Deserialize, PartialEq)]
pub struct Camera {
    pub x: f64,
    pub y: f64,
    pub scale: f64,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
struct Rectangle {
    from: Point,
    to: Point,
}
