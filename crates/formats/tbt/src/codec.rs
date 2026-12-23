//! Format-native TBT 1.0, 1.1 and 1.2 records.
//!
//! A template is a list of `key=value` lines: `VER=1.2`, then zero-based,
//! contiguous `FontN`, `RectN`, `TextN` and `FieldN` records in any order.
//! Keys, colour names and flags are matched without regard to ASCII case.
//! Blank lines are ignored. Unknown records are refused.
use std::collections::BTreeMap;
use std::io;

use crate::invalid;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Version {
    V10,
    V11,
    V12,
}
pub const MAX_FONTS: u16 = 64;
pub const MAX_RECTS: u16 = 256;
pub const MAX_TEXTS: u16 = 256;
pub const MAX_FIELDS: u16 = 256;
/// Largest coordinate in template units.
pub const MAX_COORDINATE: u16 = 2000;
pub const MAX_POINT_SIZE: u16 = 999;
pub const MAX_PEN_WEIGHT: u16 = 100;
/// Longest caption, family name or field, in characters.
pub const MAX_TEXT_CHARS: u16 = 1024;
const MAX_FAMILY_CHARS: usize = 64;

/// Delphi colour identifiers allowed in font records.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Colour {
    Black,
    White,
    Red,
}

impl Colour {
    fn parse(text: &str) -> io::Result<Self> {
        match text.to_ascii_lowercase().as_str() {
            "clblack" => Ok(Self::Black),
            "clwhite" => Ok(Self::White),
            "clred" => Ok(Self::Red),
            _ => Err(invalid(format!(
                "Unsupported title block font colour \"{text}\"."
            ))),
        }
    }

    /// The `#rrggbb` form of the colour.
    #[must_use]
    pub const fn css(self) -> &'static str {
        match self {
            Self::Black => "#000000",
            Self::White => "#ffffff",
            Self::Red => "#ff0000",
        }
    }
}

/// `FontN=family,pointSize,colour[,B][,I][,U]`
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FontRecord {
    pub family: String,
    pub point_size: u16,
    pub colour: Option<Colour>,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
}

/// `RectN=penWeight,left,top,right,bottom`
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RectRecord {
    pub pen_weight: u16,
    pub left: u16,
    pub top: u16,
    pub right: u16,
    pub bottom: u16,
}

/// `TextN=fontIndex,x,y,caption`; the caption may contain commas.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TextRecord {
    pub font: usize,
    pub x: u16,
    pub y: u16,
    pub caption: String,
}

/// Field kind letters `T`, `S`, `R`, `D`, `P` and `A`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FieldCode {
    Text,
    Size,
    Revision,
    Date,
    Page,
    Pages,
}

impl FieldCode {
    fn parse(text: &str) -> io::Result<Self> {
        match text.to_ascii_uppercase().as_str() {
            "T" => Ok(Self::Text),
            "S" => Ok(Self::Size),
            "R" => Ok(Self::Revision),
            "D" => Ok(Self::Date),
            "P" => Ok(Self::Page),
            "A" => Ok(Self::Pages),
            _ => Err(invalid(format!(
                "Unsupported title block field kind \"{text}\"."
            ))),
        }
    }

    /// The letter written in the template.
    #[must_use]
    pub const fn letter(self) -> char {
        match self {
            Self::Text => 'T',
            Self::Size => 'S',
            Self::Revision => 'R',
            Self::Date => 'D',
            Self::Page => 'P',
            Self::Pages => 'A',
        }
    }
}

/// `FieldN=fontIndex,kind,x,y,maxCharacters`
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FieldRecord {
    pub font: usize,
    pub code: FieldCode,
    pub x: u16,
    pub y: u16,
    pub max_characters: u16,
}

/// A syntactically valid TBT template. Relationships between records are
/// checked when mapping to the model.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Template {
    pub version: Version,
    pub fonts: Vec<FontRecord>,
    pub rects: Vec<RectRecord>,
    pub texts: Vec<TextRecord>,
    pub fields: Vec<FieldRecord>,
}

enum Key {
    Version,
    Font(usize),
    Rect(usize),
    Text(usize),
    Field(usize),
}

impl Template {
    /// Parse decoded template lines.
    ///
    /// # Errors
    /// Refuses lines that are not records, unknown keys, a missing,
    /// repeated or unsupported version, duplicate or non-contiguous indexes,
    /// too many records and malformed values.
    pub fn parse(lines: &[String]) -> io::Result<Self> {
        if lines.len() > crate::text::MAX_LINES || lines.iter().any(|line| line.contains('\0')) {
            return Err(invalid(
                "Too many title block lines or an embedded NUL in a template record.",
            ));
        }
        let mut version = None;
        let mut fonts = BTreeMap::new();
        let mut rects = BTreeMap::new();
        let mut texts = BTreeMap::new();
        let mut fields = BTreeMap::new();
        for line in lines {
            if line.trim().is_empty() {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                return Err(invalid(format!(
                    "Title block line \"{line}\" is not a key=value record."
                )));
            };
            match parse_key(key.trim())? {
                Key::Version => {
                    if version.replace(value.trim()).is_some() {
                        return Err(invalid("The title block version is given twice."));
                    }
                }
                Key::Font(i) => insert(&mut fonts, i, value, MAX_FONTS, "Font")?,
                Key::Rect(i) => insert(&mut rects, i, parse_rect(value)?, MAX_RECTS, "Rect")?,
                Key::Text(i) => insert(&mut texts, i, parse_text(value)?, MAX_TEXTS, "Text")?,
                Key::Field(i) => {
                    insert(&mut fields, i, parse_field(value)?, MAX_FIELDS, "Field")?;
                }
            }
        }
        let version = match version {
            Some("1.0") => Version::V10,
            Some("1.1") => Version::V11,
            Some("1.2") => Version::V12,
            Some(other) => {
                return Err(invalid(format!("Unsupported title block version {other}.")));
            }
            None => return Err(invalid("The title block template has no VER record.")),
        };
        Ok(Self {
            version,
            fonts: contiguous(fonts, "Font")?
                .into_iter()
                .map(|value| parse_font(value, version))
                .collect::<io::Result<_>>()?,
            rects: contiguous(rects, "Rect")?,
            texts: contiguous(texts, "Text")?,
            fields: contiguous(fields, "Field")?,
        })
    }
}

fn parse_key(key: &str) -> io::Result<Key> {
    if key.eq_ignore_ascii_case("VER") {
        return Ok(Key::Version);
    }
    let split = key.find(|c: char| c.is_ascii_digit()).unwrap_or(key.len());
    let (name, digits) = key.split_at(split);
    let well_formed = !digits.is_empty()
        && digits.len() <= 4
        && digits.bytes().all(|b| b.is_ascii_digit())
        && (digits == "0" || !digits.starts_with('0'));
    let index = if well_formed {
        digits.parse::<usize>().ok()
    } else {
        None
    };
    let make: fn(usize) -> Key = match name.to_ascii_uppercase().as_str() {
        "FONT" => Key::Font,
        "RECT" => Key::Rect,
        "TEXT" => Key::Text,
        "FIELD" => Key::Field,
        _ => return Err(invalid(format!("Unknown title block key \"{key}\"."))),
    };
    index
        .map(make)
        .ok_or_else(|| invalid(format!("Title block key \"{key}\" has a malformed index.")))
}

fn insert<T>(
    map: &mut BTreeMap<usize, T>,
    index: usize,
    record: T,
    limit: u16,
    kind: &str,
) -> io::Result<()> {
    if index >= usize::from(limit) {
        return Err(invalid(format!(
            "{kind}{index} exceeds the limit of {limit} {kind} records."
        )));
    }
    if map.insert(index, record).is_some() {
        return Err(invalid(format!("{kind}{index} is given twice.")));
    }
    Ok(())
}

fn contiguous<T>(map: BTreeMap<usize, T>, kind: &str) -> io::Result<Vec<T>> {
    map.into_iter()
        .enumerate()
        .map(|(expected, (index, record))| {
            if index == expected {
                Ok(record)
            } else {
                Err(invalid(format!(
                    "{kind} records must be numbered from 0 without gaps; {kind}{expected} is missing."
                )))
            }
        })
        .collect()
}

fn number(text: &str, min: u16, max: u16, what: &str) -> io::Result<u16> {
    let text = text.trim();
    let value = if !text.is_empty() && text.len() <= 5 && text.bytes().all(|b| b.is_ascii_digit()) {
        text.parse::<u16>().ok()
    } else {
        None
    };
    value.filter(|v| (min..=max).contains(v)).ok_or_else(|| {
        invalid(format!(
            "Title block {what} \"{text}\" is not a whole number from {min} to {max}."
        ))
    })
}

fn font_index(text: &str) -> io::Result<usize> {
    number(text, 0, MAX_FONTS - 1, "font index").map(usize::from)
}

fn coordinate(text: &str) -> io::Result<u16> {
    number(text, 0, MAX_COORDINATE, "coordinate")
}

fn parse_font(value: &str, version: Version) -> io::Result<FontRecord> {
    let parts: Vec<&str> = value.split(',').map(str::trim).collect();
    let [family, size, tail @ ..] = parts.as_slice() else {
        return Err(invalid("A title block font needs a family and size."));
    };
    let (colour, flags) = if version == Version::V12 {
        let (name, flags) = tail
            .split_first()
            .ok_or_else(|| invalid("A TBT 1.2 font needs a colour."))?;
        (Some(Colour::parse(name)?), flags)
    } else {
        (None, tail)
    };
    if family.is_empty() || family.chars().count() > MAX_FAMILY_CHARS {
        return Err(invalid(
            "A title block font family must have 1 to 64 characters.",
        ));
    }
    let mut record = FontRecord {
        family: (*family).to_owned(),
        point_size: number(size, 1, MAX_POINT_SIZE, "point size")?,
        colour,
        bold: false,
        italic: false,
        underline: false,
    };
    for flag in flags {
        let slot = match flag.to_ascii_uppercase().as_str() {
            "B" => &mut record.bold,
            "I" => &mut record.italic,
            "U" => &mut record.underline,
            _ => {
                return Err(invalid(format!(
                    "Unsupported title block font flag \"{flag}\"."
                )));
            }
        };
        if std::mem::replace(slot, true) {
            return Err(invalid(format!(
                "Title block font flag \"{flag}\" is given twice."
            )));
        }
    }
    Ok(record)
}

fn parse_rect(value: &str) -> io::Result<RectRecord> {
    let parts: Vec<&str> = value.split(',').collect();
    let [weight, left, top, right, bottom] = parts.as_slice() else {
        return Err(invalid(
            "A title block rectangle needs a pen weight and four bounds.",
        ));
    };
    let record = RectRecord {
        pen_weight: number(weight, 0, MAX_PEN_WEIGHT, "pen weight")?,
        left: coordinate(left)?,
        top: coordinate(top)?,
        right: coordinate(right)?,
        bottom: coordinate(bottom)?,
    };
    if record.left >= record.right || record.top >= record.bottom {
        return Err(invalid("A title block rectangle has no area."));
    }
    Ok(record)
}

fn parse_text(value: &str) -> io::Result<TextRecord> {
    let parts: Vec<&str> = value.splitn(4, ',').collect();
    let [font, x, y, caption] = parts.as_slice() else {
        return Err(invalid(
            "A title block text needs a font, a position and a caption.",
        ));
    };
    if caption.chars().count() > usize::from(MAX_TEXT_CHARS) {
        return Err(invalid("A title block caption is too long."));
    }
    Ok(TextRecord {
        font: font_index(font)?,
        x: coordinate(x)?,
        y: coordinate(y)?,
        caption: (*caption).to_owned(),
    })
}

fn parse_field(value: &str) -> io::Result<FieldRecord> {
    let parts: Vec<&str> = value.split(',').collect();
    let [font, kind, x, y, limit] = parts.as_slice() else {
        return Err(invalid(
            "A title block field needs a font, a kind, a position and a length.",
        ));
    };
    Ok(FieldRecord {
        font: font_index(font)?,
        code: FieldCode::parse(kind.trim())?,
        x: coordinate(x)?,
        y: coordinate(y)?,
        max_characters: number(limit, 1, MAX_TEXT_CHARS, "field length")?,
    })
}
