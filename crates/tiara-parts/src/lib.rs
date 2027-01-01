//! Library assets independent of file syntax and UI. Symbol coordinates are
//! integer nanometres with Y up. Physical footprint dimensions are in mm.
#![forbid(unsafe_code)]
use serde::{Deserialize, Serialize};
pub mod database;
pub mod drawing;
mod functions;
pub mod mesh;
mod pad_check;
pub mod remote;
pub use functions::{PinFunction, select_function};
pub use pad_check::{PadCheck, PadGroup};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DrawingKind {
    Line,
    Rect,
    Circle,
    Poly,
    Arc,
    Curve,
}

impl DrawingKind {
    #[must_use]
    pub const fn token(self) -> &'static str {
        match self {
            Self::Line => "line",
            Self::Rect => "rect",
            Self::Circle => "circle",
            Self::Poly => "poly",
            Self::Arc => "arc",
            Self::Curve => "curve",
        }
    }
}

impl std::str::FromStr for DrawingKind {
    type Err = serde::de::value::Error;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        Self::deserialize(serde::de::value::StrDeserializer::new(name))
    }
}

/// One layer of package-local artwork. Dimensions are in millimetres.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FootprintGraphic {
    pub layer: String,
    pub drawing: FootprintDrawing,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FootprintDrawing {
    pub kind: DrawingKind,
    pub points: Vec<[f64; 2]>,
    /// Start indices of arc triples in polygon vertex order.
    pub arcs: Vec<usize>,
    pub width: f64,
    pub fill: bool,
    pub dash: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Field {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Terminal {
    pub number: String,
    /// Print all physical numbers at this endpoint instead of just the visible one.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub show_stack_numbers: bool,
    /// Available choices, beginning with the default. Empty for fixed pins.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub functions: Vec<PinFunction>,
    #[serde(default, skip_serializing_if = "functions::is_default")]
    pub function: u16,
    pub name: String,
    pub electrical: String,
    pub shape: String,
    pub hidden: bool,
    pub position_nm: drawing::Point,
    pub angle: u16,
    pub length_nm: i32,
    pub name_size_nm: i32,
    pub number_size_nm: i32,
    /// Zero means all units or all representations, respectively.
    pub unit: u16,
    pub style: u16,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Simulation {
    pub device: String,
    pub library: String,
    pub model: String,
    pub parameters: String,
    pub pins: String,
    pub kind: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Component {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power: Option<drawing::PowerScope>,
    /// Groups of pad numbers permanently connected inside the package.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bonds: Vec<Vec<String>>,
    /// Each pad is owned by a different, independently placed unit.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub package_bonds: drawing::PackageBonds,
    pub fields: Vec<Field>,
    pub pins: Vec<Terminal>,
    pub artwork: drawing::Artwork,
    /// Names indexed by the one-based body style number minus one.
    pub body_styles: Vec<String>,
    pub simulation: Option<Simulation>,
    pub include_in_bom: bool,
    pub on_board: bool,
    pub exclude_from_sim: bool,
}

impl Component {
    #[must_use]
    pub fn field(&self, name: &str) -> &str {
        self.fields
            .iter()
            .find(|f| f.name == name)
            .map_or("", |f| &f.value)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Model3d {
    pub path: String,
    pub offset_mm: [f64; 3],
    pub scale: [f64; 3],
    pub rotation_deg: [f64; 3],
    pub opacity: f64,
    pub visible: bool,
}

/// One layer's copper contour on a physical pad. Coordinates use the pad's
/// local axes before rotation. A custom shape describes its envelope only.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CopperFace {
    pub layer: String,
    pub shape: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub corner_radius_mm: Option<f64>,
    pub size_mm: [f64; 2],
    pub offset_mm: [f64; 2],
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Pad {
    pub number: String,
    pub kind: String,
    pub shape: String,
    pub position_mm: [f64; 2],
    pub angle: f64,
    pub size_mm: [f64; 2],
    pub drill_mm: Option<[f64; 2]>,
    /// Copper centre relative to the drill, before rotation, in pad-local axes.
    pub offset_mm: [f64; 2],
    pub corner_radius_mm: Option<f64>,
    /// Additional contours or layer-specific geometry override the basic pad.
    pub has_shape_overrides: bool,
    /// When copper varies by layer, all its faces share this pad's drill and
    /// number. Each offset is from `position_mm`, never from the other faces.
    /// The basic shape, size and offset then describe the front face.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub copper_faces: Vec<CopperFace>,
    pub layers: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Footprint {
    pub name: String,
    pub description: String,
    pub tags: String,
    pub layer: String,
    pub fields: Vec<Field>,
    pub pads: Vec<Pad>,
    pub models: Vec<Model3d>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LibrarySource {
    pub nickname: String,
    pub uri: String,
    pub plugin: String,
    pub description: String,
    pub options: String,
    pub enabled: bool,
    pub hidden: bool,
}

/// A resolved component, using the same pin, field, unit and drawing model
/// as a `KiCad` library, plus its lossless format-specific representation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LibrarySymbol {
    pub component: Component,
    pub source: SymbolSource,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context: Option<SymbolContext>,
}

/// Source outside a symbol, kept in file order. Only the final symbol owns
/// the library trailer. Older stores have no context and use a generated root.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SymbolContext {
    pub before: String,
    pub after: String,
}

/// A native record keeps its identity in a byte-preserving library archive.
///
/// The slot is zero-based among the library's imported symbols, excluding
/// opaque records. These records remain in the archive for native export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SymbolSource {
    KiCad { version: u32, definition: String },
    AltiumSchematic { archive: usize, slot: usize },
    AltiumIntegrated { archive: usize, slot: usize },
    TinaDevice { archive: usize, slot: usize },
    TinaCatalogue { archive: usize, slot: usize },
}
