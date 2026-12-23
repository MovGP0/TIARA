//! `TINA examination` import and export boundary (TIARA-8a4.36.65).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "exa",
    name: "TINA examination",
    extensions: &["exa"],
};

use std::io::{Error, ErrorKind, Result, Write};
use tiara_format_ports::{Export, Import};

/// The seven ER fields are positional. Their semantics are not inferred from
/// the example filenames or from the Exam Manager's current UI state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub title: String,
    pub schematic: String,
    pub er: [i32; 7],
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Examination {
    pub entries: Vec<Entry>,
    pub dos_eof: bool,
    pub bom: bool,
    original: String,
}

fn invalid() -> Error {
    Error::new(ErrorKind::InvalidData, "Malformed EXA record")
}

fn records(s: &str) -> Result<Vec<Entry>> {
    if s.contains(['\0', '\x1a']) {
        return Err(invalid());
    }
    let mut lines = s.lines();
    let mut entries = Vec::new();
    while let Some(title) = lines.find(|line| !line.trim().is_empty()) {
        let schematic = lines.next().ok_or_else(invalid)?;
        if schematic.trim().is_empty() || schematic.contains('\r') || title.contains('\r') {
            return Err(invalid());
        }
        let mut words = lines.next().ok_or_else(invalid)?.split_whitespace();
        if words.next() != Some("ER") {
            return Err(invalid());
        }
        let mut er = [0; 7];
        for value in &mut er {
            *value = words
                .next()
                .ok_or_else(invalid)?
                .parse()
                .map_err(|_| invalid())?;
        }
        if words.next().is_some() {
            return Err(invalid());
        }
        entries.push(Entry {
            title: title.into(),
            schematic: schematic.into(),
            er,
        });
    }
    if entries.is_empty() {
        return Err(invalid());
    }
    Ok(entries)
}

impl Examination {
    /// # Errors
    /// Requires UTF-8 title/path/ER triples with an optional final DOS EOF byte.
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        let text = std::str::from_utf8(bytes).map_err(|_| invalid())?;
        let body = text.strip_prefix('\u{feff}').unwrap_or(text);
        let source = body.strip_suffix('\x1a').unwrap_or(body);
        Ok(Self {
            entries: records(source)?,
            original: source.into(),
            dos_eof: body.ends_with('\x1a'),
            bom: text.starts_with('\u{feff}'),
        })
    }
    /// # Errors
    /// Rejects empty examinations and entries that change record boundaries.
    pub fn encode(&self) -> Result<Vec<u8>> {
        let mut text = String::new();
        if self.bom {
            text.push('\u{feff}');
        }
        if records(&self.original)
            .as_ref()
            .is_ok_and(|entries| entries == &self.entries)
        {
            text.push_str(&self.original);
        } else {
            for entry in &self.entries {
                text.push_str(&entry.title);
                text.push_str("\r\n");
                text.push_str(&entry.schematic);
                text.push_str("\r\nER");
                for v in entry.er {
                    text.push(' ');
                    text.push_str(&v.to_string());
                }
                text.push_str("\r\n\r\n");
            }
        }
        if self.dos_eof {
            text.push('\x1a');
        }
        let decoded = Self::parse(text.as_bytes())?;
        if decoded.entries != self.entries || decoded.bom != self.bom {
            return Err(invalid());
        }
        Ok(text.into_bytes())
    }
}

pub struct Exa;
impl Import<Examination> for Exa {
    type Error = Error;
    fn import(&self, bytes: &[u8]) -> Result<Examination> {
        Examination::parse(bytes)
    }
}
impl Export<Examination> for Exa {
    type Error = Error;
    fn export(&self, model: &Examination, output: &mut dyn Write) -> Result<()> {
        output.write_all(&model.encode()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keeps_paths_trailing_spaces_flags_and_eof() -> Result<()> {
        let s = b"Meter \nDIR\\A.SCH\nER 1  1 0 7 7 1 0\n\nNext\nB.SCH\nER 1 1 3 7 7 1 0\n\x1a";
        let mut doc = Exa.import(s)?;
        assert_eq!(doc.encode()?, s);
        doc.entries[0].er[2] = 5;
        let mut bytes = Vec::new();
        Exa.export(&doc, &mut bytes)?;
        assert_eq!(bytes.last(), Some(&26));
        assert_eq!(Exa.import(&bytes)?.entries, doc.entries);
        doc.entries[1].title.push('\n');
        assert!(doc.encode().is_err());
        Ok(())
    }
    #[test]
    fn rejects_damaged_records() {
        for s in [
            "",
            "\n",
            "a\nb\nER 1 2",
            "a\nb\nER 1 2 3 4 5 6 X",
            "a\nb\nER 1 2 3 4 5 6 7 8",
        ] {
            assert!(Exa.import(s.as_bytes()).is_err());
        }
    }
}
