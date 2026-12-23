//! `LTspice schematic` import boundary (TIARA-8a4.36.30).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "asc",
    name: "LTspice schematic",
    extensions: &["asc"],
};

use std::io;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    Utf8,
    Utf8Bom,
    Utf16Le,
    Latin1,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Schematic {
    pub encoding: Encoding,
    pub lines: Vec<Line>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub record: Record,
    original: String,
    ending: &'static str,
}

impl Line {
    #[must_use]
    pub const fn new(record: Record) -> Self {
        Self {
            record,
            original: String::new(),
            ending: "\r\n",
        }
    }
}

/// Positions are in source coordinates, before any grid rounding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Record {
    Version {
        major: u32,
        minor: Option<u32>,
    },
    Sheet {
        number: i32,
        width: i32,
        height: i32,
    },
    Wire {
        x1: i32,
        y1: i32,
        x2: i32,
        y2: i32,
    },
    Flag {
        x: i32,
        y: i32,
        name: String,
    },
    Symbol {
        kind: String,
        x: i32,
        y: i32,
        turn: String,
    },
    Attribute {
        key: String,
        value: String,
    },
    Other(String),
}

impl Record {
    fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let mut words = text.split_whitespace();
        let keyword = words.next().unwrap_or_default();
        Some(match keyword {
            word if word.eq_ignore_ascii_case("Version") => {
                let version = words.next()?;
                let (major, minor) = if let Some((major, minor)) = version.split_once('.') {
                    (major, Some(minor.parse().ok()?))
                } else {
                    (version, None)
                };
                Self::Version {
                    major: major.parse().ok()?,
                    minor,
                }
            }
            "SHEET" => Self::Sheet {
                number: words.next()?.parse().ok()?,
                width: words.next()?.parse().ok()?,
                height: words.next()?.parse().ok()?,
            },
            "WIRE" => Self::Wire {
                x1: words.next()?.parse().ok()?,
                y1: words.next()?.parse().ok()?,
                x2: words.next()?.parse().ok()?,
                y2: words.next()?.parse().ok()?,
            },
            "FLAG" => Self::Flag {
                x: words.next()?.parse().ok()?,
                y: words.next()?.parse().ok()?,
                name: words.next()?.to_owned(),
            },
            "SYMBOL" => Self::Symbol {
                kind: words.next()?.to_owned(),
                x: words.next()?.parse().ok()?,
                y: words.next()?.parse().ok()?,
                turn: words.next().unwrap_or("R0").to_owned(),
            },
            "SYMATTR" => {
                let key = words.next()?;
                let value = text[keyword.len()..].trim_start()[key.len()..].trim();
                Self::Attribute {
                    key: key.to_owned(),
                    value: value.to_owned(),
                }
            }
            _ => Self::Other(text.to_owned()),
        })
    }

    fn render(&self) -> String {
        match self {
            Self::Version { major, minor: None } => format!("Version {major}"),
            Self::Version {
                major,
                minor: Some(minor),
            } => format!("Version {major}.{minor}"),
            Self::Sheet {
                number,
                width,
                height,
            } => format!("SHEET {number} {width} {height}"),
            Self::Wire { x1, y1, x2, y2 } => format!("WIRE {x1} {y1} {x2} {y2}"),
            Self::Flag { x, y, name } => format!("FLAG {x} {y} {name}"),
            Self::Symbol { kind, x, y, turn } => format!("SYMBOL {kind} {x} {y} {turn}"),
            Self::Attribute { key, value } => format!("SYMATTR {key} {value}"),
            Self::Other(text) => text.clone(),
        }
    }
}

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "Invalid LTspice schematic.")
}

/// # Errors
/// Requires a version line and complete fields on recognized records.
pub fn parse(source: &str) -> io::Result<Schematic> {
    if source.contains('\0') {
        return Err(invalid());
    }
    let mut lines = Vec::new();
    for raw in source.split_inclusive('\n') {
        let ending = if raw.ends_with("\r\n") {
            "\r\n"
        } else if raw.ends_with('\n') {
            "\n"
        } else {
            ""
        };
        let text = &raw[..raw.len() - ending.len()];
        let record = Record::parse(text).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Invalid ASC record on line {}.", lines.len() + 1),
            )
        })?;
        lines.push(Line {
            record,
            original: text.to_owned(),
            ending,
        });
    }
    let file = Schematic {
        encoding: Encoding::Utf8,
        lines,
    };
    file.validate()?;
    Ok(file)
}

impl Schematic {
    /// # Errors
    /// The first nonempty record must be a version declaration.
    pub fn validate(&self) -> io::Result<()> {
        let first = self
            .lines
            .iter()
            .map(|line| &line.record)
            .find(|record| !matches!(record, Record::Other(text) if text.is_empty()));
        if !matches!(first, Some(Record::Version { .. })) {
            return Err(invalid());
        }
        Ok(())
    }
}

/// # Errors
/// Refuses truncated UTF-16, invalid marked UTF-8 and malformed records.
pub fn decode(bytes: &[u8]) -> io::Result<Schematic> {
    let source: String;
    let (encoding, text) = if let Some(rest) = bytes.strip_prefix(&[0xff, 0xfe]) {
        let (pairs, tail) = rest.as_chunks::<2>();
        if !tail.is_empty() {
            return Err(invalid());
        }
        source = char::decode_utf16(pairs.iter().copied().map(u16::from_le_bytes))
            .collect::<Result<_, _>>()
            .map_err(|_| invalid())?;
        (Encoding::Utf16Le, source.as_str())
    } else if let Some(body) = bytes.strip_prefix(b"\xef\xbb\xbf") {
        (
            Encoding::Utf8Bom,
            std::str::from_utf8(body).map_err(|_| invalid())?,
        )
    } else if let Ok(text) = std::str::from_utf8(bytes) {
        (Encoding::Utf8, text)
    } else {
        source = bytes.iter().copied().map(char::from).collect();
        (Encoding::Latin1, source.as_str())
    };
    let mut file = parse(text)?;
    file.encoding = encoding;
    Ok(file)
}

/// Keep unknown lines and original spelling on untouched records.
/// # Errors
/// Rejects invalid fields, injected newlines and unrepresentable characters.
pub fn encode(file: &Schematic) -> io::Result<Vec<u8>> {
    file.validate()?;
    let mut text = String::new();
    for (index, line) in file.lines.iter().enumerate() {
        if Record::parse(&line.original).as_ref() == Some(&line.record) {
            text.push_str(&line.original);
        } else {
            let rendered = line.record.render();
            if rendered.contains(['\n', '\r', '\0'])
                || Record::parse(&rendered).as_ref() != Some(&line.record)
            {
                return Err(invalid());
            }
            text.push_str(&rendered);
        }
        if line.ending.is_empty() && index + 1 < file.lines.len() {
            text.push_str("\r\n");
        } else {
            text.push_str(line.ending);
        }
    }
    match file.encoding {
        Encoding::Utf8 => Ok(text.into_bytes()),
        Encoding::Utf8Bom => Ok([b"\xef\xbb\xbf", text.as_bytes()].concat()),
        Encoding::Utf16Le => Ok(std::iter::once(0xfeff)
            .chain(text.encode_utf16())
            .flat_map(u16::to_le_bytes)
            .collect()),
        Encoding::Latin1 => {
            let bytes = text
                .chars()
                .map(|c| u8::try_from(c).map_err(|_| invalid()))
                .collect::<io::Result<Vec<_>>>()?;
            if !bytes.is_ascii() && std::str::from_utf8(&bytes).is_ok() {
                return Err(invalid());
            }
            Ok(bytes)
        }
    }
}
