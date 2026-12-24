//! Proteus 8 electrical records. Coordinates are signed multiples of 10 nm.
//! Zero wire offsets denote open connections.

pub type Point = [i32; 2];

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Schematic {
    pub sheet: String,
    pub components: Vec<Component>,
    pub wires: Vec<Wire>,
    pub junctions: Vec<Junction>,
    pub terminals: Vec<Terminal>,
    pub drawings: Vec<Drawing>,
    pub default_drawings: Vec<Drawing>,
    pub generators: Vec<Generator>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Label {
    pub text: String,
    pub position: Point,
    pub visible: bool,
    pub font: String,
    pub kind: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Component {
    pub offset: u32,
    pub reference: Label,
    pub value: Label,
    pub subcircuit: Label,
    pub properties: Label,
    pub property_block: Option<String>,
    pub device: String,
    pub position: Point,
    pub angle_tenths: i32,
    pub index: u32,
    pub pins: Vec<Pin>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Pin {
    pub wire: u32,
    /// Absent if the cache has no pin labels for this instance.
    pub name: Option<String>,
    pub number: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Wire {
    pub offset: u32,
    pub label: Option<Label>,
    pub points: Vec<Point>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Junction {
    pub position: Point,
    pub wires: [u32; 4],
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Terminal {
    pub offset: u32,
    pub position: Point,
    pub angle_tenths: i32,
    pub symbol: String,
    pub label: Label,
    pub wire: u32,
}

/// A length-framed graphic. Its body includes both original length fields.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Drawing {
    pub position: Point,
    pub angle_tenths: i32,
    pub body: Vec<u8>,
}

/// A generator has a wire connection but no component cache entry.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Generator {
    pub offset: u32,
    pub position: Point,
    pub angle_tenths: i32,
    pub id: u16,
    pub name: String,
    pub symbol: String,
    pub label: Label,
    pub properties: Label,
    pub property_block: Option<String>,
    pub wires: [u32; 2],
    pub tail: Vec<u8>,
}
