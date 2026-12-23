//! Library assets in millimetres and degrees, independent of file syntax and UI.
#![forbid(unsafe_code)]
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Field {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Terminal {
    pub number: String,
    pub name: String,
    pub electrical: String,
    pub shape: String,
    pub hidden: bool,
    pub position_mm: [f64; 2],
    pub angle: f64,
    pub length_mm: f64,
    /// Zero means all units or all representations, respectively.
    pub unit: u16,
    pub style: u16,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Simulation {
    pub device: String,
    pub library: String,
    pub model: String,
    pub parameters: String,
    pub pins: String,
    pub kind: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Component {
    pub name: String,
    pub fields: Vec<Field>,
    pub pins: Vec<Terminal>,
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

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Pad {
    pub number: String,
    pub kind: String,
    pub shape: String,
    pub position_mm: [f64; 2],
    pub angle: f64,
    pub size_mm: [f64; 2],
    pub drill_mm: Option<[f64; 2]>,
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
