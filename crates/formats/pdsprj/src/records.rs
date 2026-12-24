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

/// The exact, source-owned fields of a packaged ISIS primitive. Unknown or
/// repeated fields preclude this projection. The original block stays intact.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Primitive<'a> {
    pub primitive: &'a str,
    pub prim_type: Option<&'a str>,
    pub package: &'a str,
}

impl Component {
    /// Only a complete, unambiguous single property block can define a
    /// primitive. Package names are metadata and never paths to read.
    #[must_use]
    pub fn primitive(&self) -> Option<Primitive<'_>> {
        if !self.properties.text.is_empty()
            || self.device.is_empty()
            || self.subcircuit.text != self.device
        {
            return None;
        }
        let (mut primitive, mut prim_type, mut package) = (None, None, None);
        for line in self
            .property_block
            .as_deref()?
            .lines()
            .filter(|s| !s.is_empty())
        {
            let (key, value) = line.strip_prefix('{')?.strip_suffix('}')?.split_once('=')?;
            if value.is_empty()
                || value.contains(['{', '}', '='])
                || value.chars().any(char::is_control)
            {
                return None;
            }
            let slot = match key {
                "PRIMITIVE" => &mut primitive,
                "PRIMTYPE" => &mut prim_type,
                "PACKAGE" => &mut package,
                _ => return None,
            };
            if slot.replace(value).is_some() {
                return None;
            }
        }
        Some(Primitive {
            primitive: primitive?,
            prim_type,
            package: package?,
        })
    }
}

/// A digital primitive declaration from the inline DSN label. State is
/// metadata on a probe, and an initial drive level on a logic source.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DigitalPrimitive<'a> {
    pub name: &'a str,
    pub state: Option<bool>,
}

impl Component {
    /// Reject ambiguous declarations, secondary blocks and model overrides.
    #[must_use]
    pub fn digital_primitive(&self) -> Option<DigitalPrimitive<'_>> {
        if self.property_block.is_some()
            || self.device.is_empty()
            || self.subcircuit.text != self.device
        {
            return None;
        }
        let mut lines = self.properties.text.lines();
        let name = lines
            .next()?
            .strip_prefix("{PRIMITIVE=DIGITAL,")?
            .strip_suffix('}')?;
        if name.is_empty()
            || !name
                .bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
        {
            return None;
        }
        let state = match lines.next() {
            None => None,
            Some("{STATE=0}") => Some(false),
            Some("{STATE=1}") => Some(true),
            _ => return None,
        };
        lines
            .next()
            .is_none()
            .then_some(DigitalPrimitive { name, state })
    }
}

const SUFFIXES: [char; 10] = ['f', 'p', 'n', 'u', 'm', 'k', 'K', 'M', 'G', 'T'];

fn is_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

/// A positive decimal with at most one SI suffix letter with no sign or exponent.
pub fn is_resistance(value: &str) -> bool {
    let number = value.strip_suffix(SUFFIXES).unwrap_or(value);
    let (whole, fraction) = number
        .split_once('.')
        .map_or((number, None), |(w, f)| (w, Some(f)));
    is_digits(whole)
        && fraction.is_none_or(is_digits)
        && number
            .parse::<f64>()
            .is_ok_and(|v| v.is_finite() && v > 0.0)
}
