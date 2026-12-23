//! What one device in a `.DDB` library holds.
//!
//! A library is an [`crate::obss`] container, and every record in it whose
//! tag is `0x0301` is a device: its name, the letter its instances are
//! labelled with, and the drawing that stands for it on the sheet. The
//! record's sub number is the version of that layout, and the reader turns
//! on it in two places.
//!
//! The layout was read out of the recovered reader rather than guessed:
//!
//! ```text
//! FUN_00c3ed30   the device        u32 kind, u8, u8 (version > 0x100),
//!                                  string name, string label, u16,
//!                                  u32 n and n numbers,
//!                                  u32 m and m elements
//! FUN_00c3c780   one element       u32, three rectangles of four i16,
//!                                  three u32, then two lists of primitives
//! FUN_00c3c330   one list          u32 count, then that many primitives
//! FUN_00c3bf30   one primitive     u32 kind, u32 version, u32 length,
//!                                  then that many bytes
//! ```
//!
//! and `FUN_017960f0` is the loop that walks a library reading every one.
//!
//! A primitive says how long it is, so the drawing can be carried whole and
//! walked without knowing what each kind means - which is the part still to
//! be worked out. What is decoded here is everything above it: the names,
//! the labels, and the rectangles each element covers.
//!
//! The decode checks itself. A device that has been read lands exactly on
//! the end of its record, and a test walks every `.DDB` the installation has
//! to make sure every one of them does.

use crate::obss::{Container, Error, Record};
use tiara_format_ddb as ddb;
pub use tiara_format_ddb::DEVICE_TAG;
use tiara_format_ports::{Export, ExportMapper, Import, ImportMapper};

/// A rectangle as a device draws one: four whole numbers, small enough that
/// the file keeps them in sixteen bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Bounds {
    pub left: i16,
    pub top: i16,
    pub right: i16,
    pub bottom: i16,
}

impl Bounds {
    /// How wide it is, which is what the palette needs to lay a symbol out.
    #[must_use]
    pub const fn width(&self) -> i32 {
        self.right as i32 - self.left as i32
    }

    /// How tall it is.
    #[must_use]
    pub const fn height(&self) -> i32 {
        self.bottom as i32 - self.top as i32
    }
}

/// One thing the drawing is made of.
///
/// What each kind means has not been worked out; what is certain is how long
/// one is, because it says so, which is enough to carry it whole and to walk
/// past it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Primitive {
    /// What kind of thing it is.
    pub kind: u32,
    /// Which version of that kind.
    pub version: u32,
    /// Its own bytes, without the twelve that describe it.
    pub body: Vec<u8>,
}

/// One part of a device's drawing.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Element {
    /// Recorded variant code: groups of three hold one orientation's styles.
    /// The reader normalizes the older two-style encoding to this form.
    pub count: u32,
    /// Three rectangles. The first is the one the element covers; what the
    /// other two are for has not been worked out.
    pub bounds: [Bounds; 3],
    /// Three numbers that follow them.
    pub numbers: [u32; 3],
    /// The two lists of primitives the element draws itself from.
    pub drawing: [Vec<Primitive>; 2],
}

/// One device in a library.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Device {
    /// The first number in the record.
    pub kind: u32,
    /// What the device is called. In the named libraries this is a part
    /// number - `CLC532`, `ADC128S102` - and in `DEVICES.DDB` it is a
    /// catalogue number, which is what the `.tld` files refer to.
    pub name: String,
    /// What an instance of it is labelled with: a designator such as `C` or
    /// `U` in `DEVICES.DDB`, and the word `Label` in the named libraries.
    pub label: String,
    /// The numbers the record lists before its drawing.
    pub numbers: Vec<u32>,
    /// What the device draws.
    pub elements: Vec<Element>,
}

impl Device {
    /// The unrotated symbol, preferring base style zero, then one or two.
    /// Variant order in the file does not identify the canonical orientation.
    #[must_use]
    pub fn canonical_element(&self) -> Option<&Element> {
        self.elements
            .iter()
            .filter(|element| element.count < 3)
            .min_by_key(|element| element.count)
    }

    /// The rectangle the whole device covers, where it covers one.
    #[must_use]
    pub fn bounds(&self) -> Option<Bounds> {
        let mut found: Option<Bounds> = None;
        for element in &self.elements {
            let first = element.bounds[0];
            found = Some(found.map_or(first, |so_far| Bounds {
                left: so_far.left.min(first.left),
                top: so_far.top.min(first.top),
                right: so_far.right.max(first.right),
                bottom: so_far.bottom.max(first.bottom),
            }));
        }
        found
    }
}

/// Every device in a library.
///
/// # Errors
///
/// Whatever [`crate::obss`] says went wrong walking the container, and
/// [`Error::RecordRunsPastTheEnd`] where a device does not land on the end
/// of its own record - which is the decode checking itself.
pub fn read_all<R: std::io::Read + std::io::Seek>(
    container: &mut Container<R>,
) -> Result<Vec<Device>, Error> {
    let records: Vec<Record> = container
        .records()?
        .into_iter()
        .filter(|record| record.tag == DEVICE_TAG)
        .collect();

    let mut devices = Vec::with_capacity(records.len());
    for record in records {
        let data = container.read(record)?;
        devices.push(read_device(&data, record.sub, record.data_at)?);
    }
    Ok(devices)
}

/// One device, out of the bytes of its record.
///
/// `version` is the record's sub number, which is what the recovered reader
/// turns on.
///
/// # Errors
///
/// [`Error::RecordRunsPastTheEnd`] if the record ends in the middle of
/// something, or if anything is left over once the device has been read.
pub fn read_device(data: &[u8], version: u16, at: u64) -> Result<Device, Error> {
    let device = ddb::read_device(data, version, at)?;
    DeviceMapper { version }.convert(&device, true)
}

/// Reads a DDB payload embedded at the start of a macro.
/// # Errors
/// Returns the same bounded decode errors as a standalone device.
pub fn read_device_prefix(data: &[u8], version: u16, at: u64) -> Result<(Device, usize), Error> {
    let (device, used) = ddb::read_device_prefix(data, version, at)?;
    Ok((DeviceMapper { version }.convert(&device, true)?, used))
}

/// The sub-number of the OBSS record determines the element style numbering.
pub struct DeviceMapper {
    pub version: u16,
}

fn invalid(message: &str) -> Error {
    Error::Io(message.to_owned())
}

impl DeviceMapper {
    fn convert(&self, device: &ddb::Device, legacy: bool) -> Result<Device, Error> {
        if device.extra.is_some() != (self.version > ddb::EXTRA_BYTE_ABOVE) {
            return Err(invalid("DDB header/version mismatch"));
        }
        let text = |field: &ddb::ShortString| -> Result<String, Error> {
            if legacy {
                return Ok(String::from_utf8_lossy(field.text()).into_owned());
            }
            std::str::from_utf8(field.text())
                .map(str::to_owned)
                .map_err(|_| invalid("Non-UTF-8 device text"))
        };
        let mut elements = Vec::with_capacity(device.elements.len());
        for e in &device.elements {
            let count = if self.version <= ddb::EXTRA_BYTE_ABOVE {
                (e.count / 2)
                    .checked_mul(3)
                    .and_then(|v| v.checked_add(e.count & 1))
                    .ok_or_else(|| invalid("DDB variant overflow"))?
            } else {
                e.count
            };
            elements.push(Element {
                count,
                bounds: e.bounds.map(|b| Bounds {
                    left: b.left,
                    top: b.top,
                    right: b.right,
                    bottom: b.bottom,
                }),
                numbers: e.numbers,
                drawing: e.drawing.each_ref().map(|list| {
                    list.iter()
                        .map(|p| Primitive {
                            kind: p.kind,
                            version: p.version,
                            body: p.body.clone(),
                        })
                        .collect()
                }),
            });
        }
        Ok(Device {
            kind: device.kind,
            name: text(&device.name)?,
            label: text(&device.label)?,
            numbers: device.numbers.clone(),
            elements,
        })
    }
}
impl ImportMapper<ddb::Device, Device> for DeviceMapper {
    type Error = Error;
    fn to_model(&self, device: &ddb::Device) -> Result<Device, Error> {
        self.convert(device, false)
    }
}
impl ExportMapper<Device, ddb::Device> for DeviceMapper {
    type Error = Error;
    fn to_record(&self, device: &Device) -> Result<ddb::Device, Error> {
        let mut elements = Vec::with_capacity(device.elements.len());
        for e in &device.elements {
            let count = if self.version <= ddb::EXTRA_BYTE_ABOVE {
                if e.count % 3 == 2 {
                    return Err(invalid("Legacy DDB cannot represent the third style"));
                }
                (e.count / 3) * 2 + e.count % 3
            } else {
                e.count
            };
            elements.push(ddb::Element {
                count,
                bounds: e.bounds.map(|b| ddb::Bounds {
                    left: b.left,
                    top: b.top,
                    right: b.right,
                    bottom: b.bottom,
                }),
                numbers: e.numbers,
                drawing: e.drawing.each_ref().map(|list| {
                    list.iter()
                        .map(|p| ddb::Primitive {
                            kind: p.kind,
                            version: p.version,
                            body: p.body.clone(),
                        })
                        .collect()
                }),
            });
        }
        Ok(ddb::Device {
            kind: device.kind,
            flags: 1,
            extra: (self.version > ddb::EXTRA_BYTE_ABOVE).then_some(0),
            name: ddb::ShortString::from_text(&device.name)?,
            label: ddb::ShortString::from_text(&device.label)?,
            reserved: 0,
            numbers: device.numbers.clone(),
            elements,
        })
    }
}

/// Whole-library conversion. Fresh libraries use the two-byte device header.
/// Edit a parsed DDB library directly to retain unmodeled records and flags.
pub struct Ddb;
impl ImportMapper<ddb::Library, Vec<Device>> for Ddb {
    type Error = Error;
    fn to_model(&self, library: &ddb::Library) -> Result<Vec<Device>, Error> {
        let mut devices = Vec::new();
        for record in &library.records {
            if let ddb::Record::Device { version, device } = record {
                devices.push(DeviceMapper { version: *version }.to_model(device)?);
            }
        }
        Ok(devices)
    }
}
impl ExportMapper<[Device], ddb::Library> for Ddb {
    type Error = Error;
    fn to_record(&self, devices: &[Device]) -> Result<ddb::Library, Error> {
        let mapper = DeviceMapper { version: 0x102 };
        let mut library = ddb::Library::default();
        for device in devices {
            library.records.push(ddb::Record::Device {
                version: mapper.version,
                device: mapper.to_record(device)?,
            });
        }
        Ok(library)
    }
}
impl Import<Vec<Device>> for Ddb {
    type Error = Error;
    fn import(&self, bytes: &[u8]) -> Result<Vec<Device>, Error> {
        self.to_model(&ddb::Library::parse(bytes)?)
    }
}
impl Export<[Device]> for Ddb {
    type Error = Error;
    fn export(&self, devices: &[Device], out: &mut dyn std::io::Write) -> Result<(), Error> {
        Ok(out.write_all(&self.to_record(devices)?.encode()?)?)
    }
}

/// What a primitive draws.
///
/// The kinds were told apart by what is in them and then checked against
/// every library the installation ships: every line and every box lands
/// inside the rectangle its element declares, and every polyline's count
/// accounts for its length exactly. A kind that has not been worked out is
/// carried as it stands rather than guessed at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Figure {
    /// A straight line between two places.
    Line { from: Place, to: Place },
    /// A verified native rectangle, ellipse, or quarter-ellipse arc.
    Shape(crate::ddb_graphics::Shape),
    /// A run of places joined up.
    Polyline { points: Vec<Place> },
    /// A native closed polygon, including its source paint and pen width.
    Polygon(crate::ddb_graphics::Polygon),
    /// Positioned native text, including its verified font and paint fields.
    Text(crate::ddb_graphics::Text),
    /// A place a wire can be joined to, what it is called, and which way
    /// it faces.
    Pin {
        name: String,
        at: Place,
        facing: Facing,
    },
    /// The first frame of a supported native bitmap strip.
    Picture(crate::ddb_picture::Picture),
    /// A kind that has not been worked out.
    Unknown { kind: u32 },
}

/// A place in a device's own units.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Place {
    pub x: i16,
    pub y: i16,
}

/// The kinds, as the file numbers them.
mod kind {
    /// A place a wire joins, carrying its name.
    pub const PIN: u32 = 100;
    /// A straight line. Always 28 bytes.
    pub const LINE: u32 = 101;
    /// A box or an ellipse. Always 19 bytes.
    pub const BOX: u32 = 102;
    /// Writing, which begins with what it says and the font it says it in.
    pub const TEXT: u32 = 103;
    /// A run of places, counted.
    pub const POLYLINE: u32 = 104;
    /// A picture.
    pub const PICTURE: u32 = 106;
}

impl Primitive {
    /// What this primitive draws.
    #[must_use]
    pub fn figure(&self) -> Figure {
        match self.kind {
            kind::LINE => two_places(&self.body, 0)
                .map_or(Figure::Unknown { kind: self.kind }, |(from, to)| {
                    Figure::Line { from, to }
                }),
            kind::BOX => crate::ddb_graphics::Shape::decode(&self.body)
                .map_or(Figure::Unknown { kind: self.kind }, Figure::Shape),
            kind::POLYLINE => crate::ddb_graphics::Polygon::decode(&self.body)
                .map_or(Figure::Unknown { kind: self.kind }, Figure::Polygon),
            kind::TEXT => crate::ddb_graphics::Text::decode(&self.body)
                .map_or(Figure::Unknown { kind: self.kind }, Figure::Text),
            kind::PIN => pin(&self.body).unwrap_or(Figure::Unknown { kind: self.kind }),
            kind::PICTURE => crate::ddb_picture::Picture::decode(&self.body, self.version)
                .map_or(Figure::Unknown { kind: self.kind }, Figure::Picture),
            other => Figure::Unknown { kind: other },
        }
    }
}

impl Element {
    /// Everything this element draws, in the order it draws it.
    #[must_use]
    pub fn figures(&self) -> Vec<Figure> {
        self.drawing
            .iter()
            .flatten()
            .flat_map(|primitive| {
                std::iter::once(primitive.figure()).chain(
                    (primitive.kind == kind::PIN)
                        .then(|| pin_graphics(&primitive.body))
                        .flatten()
                        .unwrap_or_default(),
                )
            })
            .collect()
    }
}

impl Device {
    /// Everything the device draws.
    #[must_use]
    pub fn figures(&self) -> Vec<Figure> {
        self.elements.iter().flat_map(Element::figures).collect()
    }

    /// What the device's pins are called, in the order they are drawn.
    #[must_use]
    pub fn pins(&self) -> Vec<String> {
        self.figures()
            .into_iter()
            .filter_map(|figure| match figure {
                Figure::Pin { name, .. } => Some(name),
                _ => None,
            })
            .collect()
    }

    /// Where the device's pins are, and which way each faces.
    ///
    /// This is what a sheet needs to join a part to a net per pin rather
    /// than at the part's own place.
    #[must_use]
    pub fn pin_places(&self) -> Vec<(String, Place, Facing)> {
        self.figures()
            .into_iter()
            .filter_map(|figure| match figure {
                Figure::Pin { name, at, facing } => Some((name, at, facing)),
                _ => None,
            })
            .collect()
    }
}

/// Which way a pin faces, which is the way it points away from the symbol.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Facing {
    /// Out of the left-hand side.
    #[default]
    Left,
    /// Out of the top.
    Up,
    /// Out of the right-hand side.
    Right,
    /// Out of the bottom.
    Down,
}

impl Place {
    /// Where this is on the sheet's grid, in whole squares.
    ///
    /// A pin always lands on a square exactly, so nothing is rounded away.
    #[must_use]
    pub const fn in_squares(self) -> (i16, i16) {
        (self.x / UNITS_PER_SQUARE, self.y / UNITS_PER_SQUARE)
    }
}

impl Facing {
    /// The byte the file writes, which is the four of them in this order.
    #[must_use]
    pub const fn from_byte(byte: u8) -> Option<Self> {
        match byte {
            0 => Some(Self::Left),
            1 => Some(Self::Up),
            2 => Some(Self::Right),
            3 => Some(Self::Down),
            _ => None,
        }
    }

    /// One step in the direction it faces.
    #[must_use]
    pub const fn step(self) -> (i16, i16) {
        match self {
            Self::Left => (-1, 0),
            Self::Up => (0, -1),
            Self::Right => (1, 0),
            Self::Down => (0, 1),
        }
    }
}

/// How many of a device's own units make one square of the sheet's grid.
///
/// Every one of the 97,111 pins in the installed libraries sits on a
/// multiple of this, and it is the largest step of which that is true: at
/// sixteen only 14% of them do. Everything else about the format agrees -
/// [`PIN_STANDOFF`] is exactly one square, neighbouring pins on a chip are
/// two apart, and a two-terminal part spans five.
pub const UNITS_PER_SQUARE: i16 = 8;

/// How far a pin that leaves the symbol's rectangle stands off it.
///
/// Every pin in every installed library is either inside its element's
/// rectangle or exactly this far outside it - 97,111 of 97,111, with no
/// exception - so it is a constant of the format and not a guess.
pub const PIN_STANDOFF: i16 = 8;

/// How many bytes a pin's name is given, whatever it uses.
///
/// The name is a Delphi short string in a fixed buffer: a count and then
/// sixteen bytes that are not cleared between writes, so what follows the
/// count is often a piece of an older, longer name. Every one of the
/// 97,111 pins read has a count that fits.
const PIN_NAME_BUFFER: usize = 16;

/// Where the fixed part of a pin begins, past that buffer.
const PIN_FIELDS: usize = 1 + PIN_NAME_BUFFER;

/// A pin, out of its body.
///
/// The body is a fixed length for its version - 42 bytes at version 259 and
/// 46 at version 261, with the four extra on the end - so everything after
/// the name buffer sits at a known offset:
///
/// ```text
///   0       how long the name is
///   1..17   the name, in a buffer of sixteen that is not cleared
///   17      a flag, 0 or 1
///   18      a number
///   19      how long the pin is drawn, almost always 32
///   20      which way it faces: 0 left, 1 up, 2 right, 3 down
///   21..23  where it is, across
///   23..25  and down
/// ```
///
/// Two things hold this to the standard the rest of the format was held to.
/// Every pin lands either inside its element's rectangle or exactly
/// [`PIN_STANDOFF`] outside it, 97,111 out of 97,111; and the facing byte
/// never disagrees with the side it leaves by.
fn pin(body: &[u8]) -> Option<Figure> {
    let count = *body.first()? as usize;
    if count > PIN_NAME_BUFFER {
        return None;
    }
    // The count is how many bytes the name takes, and a name that fills
    // the buffer has no terminator at all - `GPMC_A0` is seven bytes and a
    // count of seven. Anything after a NUL inside them is the tail of an
    // older name, which is why this cuts at one.
    let letters = body.get(1..1 + count)?;
    let letters = letters.split(|byte| *byte == 0).next().unwrap_or_default();
    let name: String = letters.iter().map(|byte| char::from(*byte)).collect();

    let facing = Facing::from_byte(*body.get(PIN_FIELDS + 3)?)?;
    let at = place_at(body, PIN_FIELDS + 4)?;
    Some(Figure::Pin { name, at, facing })
}

/// `FUN_01a9ac70` draws the lead, clock mark and inversion bubble from the
/// pin flags. They are visual only; terminal coordinates stay unchanged.
fn pin_graphics(body: &[u8]) -> Option<Vec<Figure>> {
    let Figure::Pin { at, facing, .. } = pin(body)? else {
        return None;
    };
    let flags = *body.get(PIN_FIELDS + 2)?;
    let length = i16::from(flags / 16) * 4;
    if length == 0 {
        return Some(Vec::new());
    }
    let (out_x, out_y) = facing.step();
    let local = |x: i16, y: i16| -> Option<Place> {
        Some(Place {
            x: at.x.checked_add((-out_x * x).checked_add(out_y * y)?)?,
            y: at.y.checked_add((-out_y * x).checked_sub(out_x * y)?)?,
        })
    };
    let width = if flags & 4 == 0 { 1 } else { 2 };
    let shape = |mode, from, to| {
        Figure::Shape(crate::ddb_graphics::Shape {
            mode,
            from,
            to,
            stroke: [0; 3],
            fill: None,
            width,
        })
    };
    let mut figures = Vec::new();
    if flags & 2 != 0 {
        figures.push(Figure::Polyline {
            points: vec![local(length, -3)?, local(length + 3, 0)?, local(length, 3)?],
        });
    }
    if flags & 15 < 8 {
        let line_length = if flags & 1 == 0 {
            length
        } else {
            (length - 4).max(0)
        };
        figures.push(shape(
            crate::ddb_graphics::ShapeMode::Rectangle,
            at,
            local(line_length, 0)?,
        ));
        if flags & 1 != 0 {
            figures.push(shape(
                crate::ddb_graphics::ShapeMode::Ellipse,
                local(line_length, -2)?,
                local(line_length + 4, 2)?,
            ));
        }
    }
    Some(figures)
}

/// One place, read from an offset.
fn place_at(body: &[u8], at: usize) -> Option<Place> {
    let bytes = body.get(at..at + 4)?;
    Some(Place {
        x: i16::from_le_bytes([bytes[0], bytes[1]]),
        y: i16::from_le_bytes([bytes[2], bytes[3]]),
    })
}

/// Two places, read from a fixed offset.
fn two_places(body: &[u8], at: usize) -> Option<(Place, Place)> {
    let bytes = body.get(at..at + 8)?;
    let number = |from: usize| i16::from_le_bytes([bytes[from], bytes[from + 1]]);
    Some((
        Place {
            x: number(0),
            y: number(2),
        },
        Place {
            x: number(4),
            y: number(6),
        },
    ))
}

#[cfg(test)]
#[path = "ddb_device_tests.rs"]
mod ddb_device_tests;
