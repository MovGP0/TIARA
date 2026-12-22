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
    read(&decode(&bytes))
}

/// Reads a schematic from the text of one.
///
/// # Errors
///
/// [`Error::NotAnLtspiceSchematic`] if the text does not begin with a version
/// line, which every one of these does.
pub fn read(text: &str) -> Result<Document, Error> {
    let mut lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    let first = lines.next().unwrap_or_default();
    if !first.split_whitespace().next().is_some_and(is_version) {
        return Err(Error::NotAnLtspiceSchematic);
    }

    let mut sheet = Sheet::default();
    // A symbol and the attributes that follow it are one part, and the part
    // is only put down once the next thing starts.
    let mut pending: Option<PendingPart> = None;

    for line in lines {
        read_line(line, &mut pending, &mut sheet);
    }

    if let Some(part) = pending.take() {
        part.put_down(&mut sheet);
    }

    // What was read was not drawn by anyone, so there is nothing to save yet
    // and nothing is picked out.
    sheet.clear_selection();
    sheet.mark_saved();
    Ok(sheet.document().clone())
}

fn read_line(line: &str, pending: &mut Option<PendingPart>, sheet: &mut Sheet) {
    let mut words = line.split_whitespace();
    let Some(word) = words.next() else {
        return;
    };
    if word == "SYMATTR" {
        if let Some(part) = pending.as_mut() {
            part.attribute(words.next().unwrap_or_default(), line);
        }
        return;
    }
    if matches!(
        word,
        "WINDOW" | "LINE" | "RECTANGLE" | "CIRCLE" | "ARC" | "DATAFLAG"
    ) {
        return;
    }

    if let Some(part) = pending.take() {
        part.put_down(sheet);
    }
    match word {
        "WIRE" => read_wire(&mut words, sheet),
        "FLAG" => read_flag(&mut words, sheet),
        "SYMBOL" => *pending = read_symbol(&mut words),
        _ => {}
    }
}

fn read_wire(words: &mut std::str::SplitWhitespace<'_>, sheet: &mut Sheet) {
    let numbers = read_numbers(words, 4);
    if let [x1, y1, x2, y2] = numbers[..] {
        sheet.draw_wire(square(x1, y1), square(x2, y2), WireKind::Wire);
    }
}

fn read_flag(words: &mut std::str::SplitWhitespace<'_>, sheet: &mut Sheet) {
    let numbers = read_numbers(words, 2);
    let name = words.next().unwrap_or_default();
    if let [x, y] = numbers[..]
        && name == GROUND_FLAG
    {
        // Ground is a part here rather than a name on a wire.
        sheet.place_as(
            GROUND_PART,
            square(x, y),
            Rotation::default(),
            false,
            GROUND_PART,
        );
    }
}

fn read_symbol(words: &mut std::str::SplitWhitespace<'_>) -> Option<PendingPart> {
    let kind = words.next().unwrap_or_default().to_owned();
    let numbers = read_numbers(words, 2);
    let turn = words.next().unwrap_or("R0");
    let [x, y] = numbers[..] else {
        return None;
    };
    let (rotation, mirrored) = orientation(turn);
    Some(PendingPart {
        kind: kind_of(&kind),
        at: square(x, y),
        rotation,
        mirrored,
        name: None,
        value: String::new(),
    })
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
    fn attribute(&mut self, which: &str, line: &str) {
        // Attribute text can contain spaces, for example a PULSE source.
        let value = line
            .split_once(which)
            .map_or_default(|(_, rest)| rest.trim());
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

/// Whether a word is the version keyword, which starts every one of these.
const fn is_version(word: &str) -> bool {
    word.eq_ignore_ascii_case("Version")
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

/// The next few words, as numbers, stopping at the first that is not one.
fn read_numbers<'a>(words: &mut impl Iterator<Item = &'a str>, how_many: usize) -> Vec<i32> {
    let mut found = Vec::with_capacity(how_many);
    for _ in 0..how_many {
        match words.next().and_then(|word| word.parse().ok()) {
            Some(number) => found.push(number),
            None => break,
        }
    }
    found
}

/// The text of a file, whichever way it was written.
fn decode(bytes: &[u8]) -> String {
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        let units: Vec<u16> = rest
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    String::from_utf8_lossy(bytes).into_owned()
}

#[cfg(test)]
#[path = "ltspice_schematic_tests.rs"]
mod ltspice_schematic_tests;
