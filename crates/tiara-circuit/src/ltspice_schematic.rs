//! Reading a schematic written by `LTspice`.
//!
//! `File > Import > LTSpice File (*.asc)` had a window and no reader. An
//! `.asc` file is plain text, one thing per line, and the lines that matter
//! are few:
//!
//! ```text
//! Version 4
//! SHEET 1 880 680
//! WIRE 176 80 96 80
//! FLAG 96 160 0
//! SYMBOL res 176 64 R0
//! SYMATTR InstName R1
//! SYMATTR Value 1k
//! TEXT -48 216 Left 2 !.tran 1m
//! ```
//!
//! A `SYMBOL` starts a part and the `SYMATTR` lines after it say what that
//! part is called and what it is worth, until the next thing begins. `FLAG`
//! is a net name, and the one called `0` is ground - which is a part in this
//! editor, not a label, so it is read as one.
//!
//! Positions. `LTspice` counts in sixteenths of what it draws as one grid
//! square, and this editor counts in whole squares, so everything is divided
//! by sixteen. Rounding is to the nearest square rather than towards zero, so
//! a part that sat on a line stays on it.
//!
//! What is not read: the drawing furniture - `WINDOW`, `LINE`, `RECTANGLE`,
//! `CIRCLE`, `ARC` - which says where a label sits or draws a box round a
//! group, and carries no circuit. Reading them would put shapes on the sheet
//! that the original's own importer does not put there.

use crate::schematic_document::{Document, Point, Rotation, Sheet, WireKind};
use tiara_format_asc::{self as asc, Record, Schematic};
use tiara_format_ports::{Export, ExportMapper, Import, ImportMapper};

/// How many of `LTspice`'s units make one of this editor's grid squares.
pub const UNITS_PER_SQUARE: i32 = 16;

/// What the ground flag is called in an `.asc` file.
pub const GROUND_FLAG: &str = "0";

/// What this editor calls the ground part.
pub const GROUND_PART: &str = "GND";

/// What went wrong reading one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The file does not begin with a version line, so it is not one of
    /// these.
    NotAnLtspiceSchematic,
    /// The file could not be read. The text is the system's own.
    Io(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotAnLtspiceSchematic => {
                write!(f, "this is not an LTspice schematic")
            }
            Self::Io(what) => write!(f, "{what}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error.to_string())
    }
}

/// Reads a schematic from a file.
///
/// # Errors
///
/// [`Error::Io`] if the file cannot be read and
/// [`Error::NotAnLtspiceSchematic`] if it is not one.
pub fn read_file(path: &std::path::Path) -> Result<Document, Error> {
    // LTspice writes these as UTF-16 when the sheet holds anything outside
    // Latin-1, and as plain bytes otherwise, so the mark decides.
    let bytes = std::fs::read(path)?;
    Asc.import(&bytes)
}

/// Reads a schematic from the text of one.
///
/// # Errors
///
/// [`Error::NotAnLtspiceSchematic`] if the text does not begin with a version
/// line, which every one of these does.
pub fn read(text: &str) -> Result<Document, Error> {
    Asc.to_model(&asc::parse(text).map_err(|_| Error::NotAnLtspiceSchematic)?)
}

pub struct Asc;

impl Import<Document> for Asc {
    type Error = Error;

    fn import(&self, bytes: &[u8]) -> Result<Document, Error> {
        self.to_model(&asc::decode(bytes).map_err(|_| Error::NotAnLtspiceSchematic)?)
    }
}

impl ImportMapper<Schematic, Document> for Asc {
    type Error = Error;

    fn to_model(&self, source: &Schematic) -> Result<Document, Error> {
        source
            .validate()
            .map_err(|_| Error::NotAnLtspiceSchematic)?;
        let mut sheet = Sheet::default();
        let mut pending: Option<PendingPart> = None;
        for line in &source.lines {
            match &line.record {
                Record::Attribute { key, value } => {
                    if let Some(part) = pending.as_mut() {
                        part.attribute(key, value);
                    }
                    continue;
                }
                Record::Other(text)
                    if matches!(
                        text.split_whitespace().next(),
                        None | Some(
                            "WINDOW" | "LINE" | "RECTANGLE" | "CIRCLE" | "ARC" | "DATAFLAG"
                        )
                    ) =>
                {
                    continue;
                }
                _ => {}
            }
            if let Some(part) = pending.take() {
                part.put_down(&mut sheet);
            }
            match &line.record {
                Record::Wire { x1, y1, x2, y2 } => {
                    sheet.draw_wire(square(*x1, *y1), square(*x2, *y2), WireKind::Wire);
                }
                Record::Flag { x, y, name } if name == GROUND_FLAG => {
                    sheet.place_as(
                        GROUND_PART,
                        square(*x, *y),
                        Rotation::default(),
                        false,
                        GROUND_PART,
                    );
                }
                Record::Symbol { kind, x, y, turn } => {
                    let (rotation, mirrored) = orientation(turn);
                    pending = Some(PendingPart {
                        kind: kind_of(kind),
                        at: square(*x, *y),
                        rotation,
                        mirrored,
                        name: None,
                        value: String::new(),
                    });
                }
                _ => {}
            }
        }
        if let Some(part) = pending {
            part.put_down(&mut sheet);
        }
        sheet.clear_selection();
        sheet.mark_saved();
        Ok(sheet.document().clone())
    }
}

/// Build a new ASC from a draft. The document has no representation for
/// original drawing commands. Use the source schematic for lossless edits.
impl ExportMapper<Document, Schematic> for Asc {
    type Error = std::io::Error;

    fn to_record(&self, document: &Document) -> std::io::Result<Schematic> {
        let invalid = || {
            std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "The draft cannot be represented without loss as an LTspice schematic.",
            )
        };
        if document.native_source().is_some() {
            return Err(invalid());
        }
        let coordinate = |n: i32| n.checked_mul(UNITS_PER_SQUARE).ok_or_else(invalid);
        let mut elements = Vec::new();
        for wire in document.wires() {
            elements.push((
                wire.id,
                vec![Record::Wire {
                    x1: coordinate(wire.from.x)?,
                    y1: coordinate(wire.from.y)?,
                    x2: coordinate(wire.to.x)?,
                    y2: coordinate(wire.to.y)?,
                }],
            ));
        }
        for part in document.parts() {
            let x = coordinate(part.at.x)?;
            let y = coordinate(part.at.y)?;
            if part.kind == GROUND_PART {
                elements.push((
                    part.id,
                    vec![Record::Flag {
                        x,
                        y,
                        name: GROUND_FLAG.into(),
                    }],
                ));
                continue;
            }
            let kind = match part.kind.as_str() {
                "R" => "res",
                "C" => "cap",
                "L" => "ind",
                "D" => "diode",
                "V" => "voltage",
                "I" => "current",
                name => name,
            };
            let prefix = if part.mirrored { 'M' } else { 'R' };
            let mut records = vec![
                Record::Symbol {
                    kind: kind.into(),
                    x,
                    y,
                    turn: format!("{prefix}{}", part.rotation.degrees()),
                },
                Record::Attribute {
                    key: "InstName".into(),
                    value: part.label.clone(),
                },
            ];
            if !part.value.is_empty() {
                records.push(Record::Attribute {
                    key: "Value".into(),
                    value: part.value.clone(),
                });
            }
            elements.push((part.id, records));
        }
        elements.sort_unstable_by_key(|(id, _)| *id);
        let mut lines = vec![
            asc::Line::new(Record::Version {
                major: 4,
                minor: None,
            }),
            asc::Line::new(Record::Sheet {
                number: 1,
                width: 880,
                height: 680,
            }),
        ];
        for (_, records) in elements {
            lines.extend(records.into_iter().map(asc::Line::new));
        }
        let encoding = if lines.iter().any(|line| match &line.record {
            Record::Attribute { value, .. } => !value.is_ascii(),
            Record::Symbol { kind, .. } => !kind.is_ascii(),
            _ => false,
        }) {
            asc::Encoding::Utf16Le
        } else {
            asc::Encoding::Utf8
        };
        let file = Schematic { encoding, lines };
        let bytes = asc::encode(&file)?;
        let reopened = self.import(&bytes).map_err(|_| invalid())?;
        if !document.same_contents(&reopened) {
            return Err(invalid());
        }
        Ok(file)
    }
}

impl Export<Document> for Asc {
    type Error = std::io::Error;

    fn export(&self, model: &Document, output: &mut dyn std::io::Write) -> std::io::Result<()> {
        output.write_all(&asc::encode(&self.to_record(model)?)?)
    }
}

/// A symbol whose attributes have not all been read yet.
struct PendingPart {
    kind: String,
    at: Point,
    rotation: Rotation,
    mirrored: bool,
    name: Option<String>,
    value: String,
}

impl PendingPart {
    /// One `SYMATTR` line.
    fn attribute(&mut self, which: &str, value: &str) {
        if which.eq_ignore_ascii_case("InstName") {
            if !value.is_empty() {
                self.name = Some(value.to_owned());
            }
        } else if which.eq_ignore_ascii_case("Value") {
            value.clone_into(&mut self.value);
        }
    }

    /// Puts the part on the sheet.
    fn put_down(self, sheet: &mut Sheet) {
        let label = self.name.unwrap_or_else(|| self.kind.clone());
        let id = sheet.place_as(self.kind, self.at, self.rotation, self.mirrored, label);
        sheet.set_value(id, self.value);
    }
}

/// What this editor calls a symbol `LTspice` calls something else.
///
/// Only the handful whose names differ: everything else keeps the name the
/// file gives it, so a part the port has never heard of still arrives with
/// its own name rather than being dropped.
fn kind_of(name: &str) -> String {
    match name.to_lowercase().as_str() {
        "res" => "R".to_owned(),
        "cap" => "C".to_owned(),
        "ind" => "L".to_owned(),
        "diode" => "D".to_owned(),
        "voltage" => "V".to_owned(),
        "current" => "I".to_owned(),
        _ => name.to_owned(),
    }
}

/// The way round a symbol sits.
///
/// `R0` to `R270` are quarter turns, and `M0` to `M270` are the same turns
/// mirrored.
fn orientation(turn: &str) -> (Rotation, bool) {
    let mirrored = turn.starts_with('M') || turn.starts_with('m');
    let degrees: u32 = turn
        .trim_start_matches(['R', 'r', 'M', 'm'])
        .parse()
        .unwrap_or(0);
    (Rotation::from_degrees(degrees), mirrored)
}

/// A place on the sheet, in whole grid squares.
const fn square(x: i32, y: i32) -> Point {
    Point::new(nearest_square(x), nearest_square(y))
}

/// One coordinate, rounded to the nearest square rather than towards zero.
const fn nearest_square(value: i32) -> i32 {
    let half = UNITS_PER_SQUARE / 2;
    let whole = value / UNITS_PER_SQUARE;
    let remainder = value % UNITS_PER_SQUARE;
    if remainder >= half {
        whole + 1
    } else if remainder <= -half {
        whole - 1
    } else {
        whole
    }
}

#[cfg(test)]
#[path = "ltspice_schematic_tests.rs"]
mod ltspice_schematic_tests;
