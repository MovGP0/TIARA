//! Symbol-local drawing data shared by the library preview and saved units.
use crate::Terminal;
use serde::{Deserialize, Serialize};

pub type Point = [i32; 2];
pub type Color = [u8; 4];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Artwork {
    pub graphics: Vec<Graphic>,
    pub show_names: bool,
    pub show_numbers: bool,
    pub name_offset_nm: i32,
}

impl Default for Artwork {
    fn default() -> Self {
        Self {
            graphics: Vec::new(),
            show_names: true,
            show_numbers: true,
            name_offset_nm: 508_000,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Graphic {
    pub unit: u16,
    pub style: u16,
    pub stroke: Stroke,
    pub fill: Fill,
    pub geometry: Geometry,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stroke {
    pub width_nm: i32,
    pub pattern: String,
    pub color: Option<Color>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Fill {
    None,
    Outline,
    Background,
    Color { rgba: Color },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Geometry {
    Rectangle {
        start: Point,
        end: Point,
    },
    Circle {
        center: Point,
        radius_nm: i32,
    },
    Arc {
        start: Point,
        mid: Point,
        end: Point,
    },
    Polyline {
        points: Vec<Point>,
    },
    Bezier {
        points: [Point; 4],
    },
    Text {
        label: Box<Label>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Label {
    pub value: String,
    pub at: Point,
    pub angle: i32,
    pub size_nm: Point,
    pub face: Option<String>,
    pub bold: bool,
    pub italic: bool,
    pub justify: Vec<String>,
    pub color: Option<Color>,
    pub box_size: Option<Point>,
    pub margins: [i32; 4],
}

/// Self-contained unit. No references to the original library are needed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Drawing {
    pub style: u16,
    pub grid_nm: i32,
    pub pins: Vec<Terminal>,
    pub artwork: Artwork,
}
