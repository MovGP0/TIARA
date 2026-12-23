//! `TINA device catalogue` import boundary (TIARA-8a4.36.16).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "tld",
    name: "TINA device catalogue",
    extensions: &["tld"],
};

use std::io::{Error, ErrorKind, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Encoding {
    #[default]
    Latin1,
    Utf16Le,
    Utf16Be,
}

fn invalid(message: &str) -> Error {
    Error::new(ErrorKind::InvalidData, message)
}

impl Encoding {
    const fn split(bytes: &[u8]) -> (Self, &[u8]) {
        match bytes {
            [0xff, 0xfe, body @ ..] => (Self::Utf16Le, body),
            [0xfe, 0xff, body @ ..] => (Self::Utf16Be, body),
            _ => (Self::Latin1, bytes),
        }
    }
    fn text(self, body: &[u8], lossy: bool) -> Result<String> {
        if self == Self::Latin1 {
            return Ok(body.iter().map(|&b| char::from(b)).collect());
        }
        let (pairs, tail) = body.as_chunks::<2>();
        let order = if self == Self::Utf16Le {
            u16::from_le_bytes
        } else {
            u16::from_be_bytes
        };
        let words: Vec<_> = pairs.iter().copied().map(order).collect();
        if lossy {
            return Ok(String::from_utf16_lossy(&words));
        }
        if !tail.is_empty() {
            return Err(invalid("Odd UTF-16 byte count"));
        }
        String::from_utf16(&words).map_err(|_| invalid("Invalid UTF-16 in catalogue"))
    }
    fn encode(self, text: &str) -> Result<Vec<u8>> {
        if self == Self::Latin1 {
            let bytes = text
                .chars()
                .map(|c| u8::try_from(c).map_err(|_| invalid("Not representable in Latin-1")))
                .collect::<Result<Vec<_>>>()?;
            if Self::split(&bytes).0 != self {
                return Err(invalid("Ambiguous byte order mark"));
            }
            return Ok(bytes);
        }
        let order = if self == Self::Utf16Le {
            u16::to_le_bytes
        } else {
            u16::to_be_bytes
        };
        Ok(std::iter::once(0xfeff)
            .chain(text.encode_utf16())
            .flat_map(order)
            .collect())
    }
}

/// Compatibility reader for the installed catalogue and related descriptor files.
#[must_use]
pub fn decode_lossy(bytes: &[u8]) -> String {
    let (encoding, body) = Encoding::split(bytes);
    encoding.text(body, true).unwrap_or_default()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Subcircuit,
    Model,
    VhdlMacro,
    NativeMacro,
}

impl Kind {
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Subcircuit => "SUBCKT",
            Self::Model => "MODEL",
            Self::VhdlMacro => "VHDLMACRO",
            Self::NativeMacro => "TSMMACRO",
        }
    }
    #[must_use]
    pub fn from_word(word: &str) -> Option<Self> {
        [
            Self::Subcircuit,
            Self::Model,
            Self::VhdlMacro,
            Self::NativeMacro,
        ]
        .into_iter()
        .find(|k| k.word() == word)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Symbol {
    Drawn(String),
    Number(String),
    Stored {
        library: String,
        device: String,
    },
    /// The unresolved pinout message, retained without interpreting it as pins.
    Unresolved(String),
}

impl Symbol {
    fn parse(word: &str) -> Option<Self> {
        if let Some(name) = word.strip_prefix('<').and_then(|s| s.strip_suffix('>')) {
            return Some(Self::Drawn(name.into()));
        }
        if !word.is_empty() && word.bytes().all(|b| b.is_ascii_digit()) {
            return Some(Self::Number(word.into()));
        }
        let (library, device) = word.split_once(':')?;
        if library.is_empty() || device.is_empty() {
            return None;
        }
        Some(Self::Stored {
            library: library.into(),
            device: device.into(),
        })
    }
    fn token(&self) -> String {
        match self {
            Self::Number(s) | Self::Unresolved(s) => s.clone(),
            Self::Drawn(s) => format!("<{s}>"),
            Self::Stored { library, device } => format!("{library}:{device}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub kind: Kind,
    pub name: String,
    pub pins: Vec<String>,
    pub symbol: Symbol,
    pub category: String,
    pub suffix: String,
    pub comment: Option<String>,
}

impl Entry {
    #[must_use]
    pub fn parse(line: &str) -> Option<Self> {
        let (body, comment) = line
            .split_once(';')
            .map_or((line, None), |(a, b)| (a, Some(b.to_owned())));
        let (prefix, tail) = body.rsplit_once('[')?;
        let (category, suffix) = tail.rsplit_once(']')?;
        let category = category.trim().to_owned();
        let mut words = prefix.split_whitespace();
        let kind = Kind::from_word(words.next()?)?;
        let name = words.next()?.to_owned();
        let (pins, symbol) = if category == "-" {
            (
                Vec::new(),
                Symbol::Unresolved(words.collect::<Vec<_>>().join(" ")),
            )
        } else {
            let symbol = Symbol::parse(words.next_back()?)?;
            (words.map(str::to_owned).collect(), symbol)
        };
        Some(Self {
            kind,
            name,
            pins,
            symbol,
            category,
            suffix: suffix.into(),
            comment,
        })
    }

    fn line(&self) -> String {
        let mut out = format!("{} {}", self.kind.word(), self.name);
        for pin in &self.pins {
            out.push(' ');
            out.push_str(pin);
        }
        out.push(' ');
        out.push_str(&self.symbol.token());
        out.push_str(" [");
        out.push_str(&self.category);
        out.push(']');
        out.push_str(&self.suffix);
        if let Some(comment) = &self.comment {
            out.push(';');
            out.push_str(comment);
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Row {
    Part(Entry),
    Other(String),
}
impl Row {
    fn parse(line: &str) -> Self {
        Entry::parse(line).map_or_else(|| Self::Other(line.into()), Self::Part)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct File {
    pub encoding: Encoding,
    pub maker: String,
    pub rows: Vec<Row>,
    original: String,
}

impl File {
    #[must_use]
    pub const fn new(encoding: Encoding, maker: String, rows: Vec<Row>) -> Self {
        Self {
            encoding,
            maker,
            rows,
            original: String::new(),
        }
    }
    fn from_text(encoding: Encoding, original: String) -> Self {
        let mut lines = original.lines();
        let maker = lines.next().unwrap_or_default().trim().to_owned();
        let rows = lines.map(Row::parse).collect();
        Self {
            encoding,
            maker,
            rows,
            original,
        }
    }
    /// Reads installed files permissively, including interrupted UTF-16 and unknown rows.
    #[must_use]
    pub fn read_installed(bytes: &[u8]) -> Self {
        Self::from_text(Encoding::split(bytes).0, decode_lossy(bytes))
    }
    /// # Errors
    /// Requires a maker line and well-formed known declarations. Unrecognized lines
    /// (including locked-library markers) remain opaque.
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        let (encoding, body) = Encoding::split(bytes);
        let text = encoding.text(body, false)?;
        if text.is_empty() || text.contains('\0') {
            return Err(invalid("Empty or binary catalogue"));
        }
        let file = Self::from_text(encoding, text);
        for row in &file.rows {
            if let Row::Other(line) = row
                && line
                    .split_whitespace()
                    .next()
                    .and_then(Kind::from_word)
                    .is_some()
            {
                return Err(invalid("Malformed catalogue entry"));
            }
        }
        Ok(file)
    }
    /// # Errors
    /// Checks field boundaries and encoding before emitting a catalogue.
    pub fn encode(&self) -> Result<Vec<u8>> {
        let mut original = self.original.split_inclusive('\n');
        let mut output = String::new();
        if let Some(header) = original.next()
            && header.trim() == self.maker
        {
            output.push_str(header);
        } else {
            output.push_str(&self.maker);
            output.push_str("\r\n");
        }
        for row in &self.rows {
            if !output.ends_with('\n') {
                output.push_str("\r\n");
            }
            if let Some(raw) = original.next()
                && Row::parse(raw.lines().next().unwrap_or_default()) == *row
            {
                output.push_str(raw);
            } else {
                match row {
                    Row::Part(entry) => output.push_str(&entry.line()),
                    Row::Other(s) => output.push_str(s),
                }
                output.push_str("\r\n");
            }
        }
        let bytes = self.encoding.encode(&output)?;
        let check = Self::parse(&bytes)?;
        if check.maker != self.maker || check.rows != self.rows {
            return Err(invalid("Ambiguous catalogue fields"));
        }
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keeps_opaque_rows_and_spelling() -> Result<()> {
        for encoding in [Encoding::Latin1, Encoding::Utf16Le, Encoding::Utf16Be] {
            let bytes=encoding.encode(" Müller \r\nLOCKED opaque\nSUBCKT P   1 2 Lib:D [A|B] tail; note\r\nMODEL N missing pinout [-]")?;
            let mut file = File::parse(&bytes)?;
            assert_eq!(file.encode()?, bytes);
            let Row::Part(p) = &mut file.rows[1] else {
                return Err(invalid("missing entry"));
            };
            assert_eq!(p.pins, ["1", "2"]);
            p.name = "New".into();
            let edited = file.encode()?;
            assert_eq!(File::parse(&edited)?.rows, file.rows);
            assert!(decode_lossy(&edited).contains("Lib:D [A|B] tail; note"));
        }
        Ok(())
    }
    #[test]
    fn rejects_invalid_lengths_tokens_and_encoding() -> Result<()> {
        assert!(File::parse(&[255, 254, 1]).is_err());
        assert!(File::parse(b"A\nMODEL broken [A]").is_err());
        let mut f = File::parse(b"A\nMODEL X 43 [A]")?;
        f.maker = "Ω".into();
        assert!(f.encode().is_err());
        f.encoding = Encoding::Utf16Le;
        f.rows.push(Row::Other("one\ntwo".into()));
        assert!(f.encode().is_err());
        Ok(())
    }
}
