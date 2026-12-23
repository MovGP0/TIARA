//! `TINA component registry` import boundary (TIARA-8a4.36.18).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "tcr",
    name: "TINA component registry",
    extensions: &["tcr"],
};

use std::io::{Error, ErrorKind, Result};

fn invalid(message: &str) -> Error {
    Error::new(ErrorKind::InvalidData, message)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    pub marker: char,
    pub id: String,
    pub icon: Option<String>,
    /// Text surrounding the optional icon, including separators and comments.
    pub before_icon: String,
    pub after_icon: String,
}

impl Header {
    #[must_use]
    pub fn parse(line: &str) -> Option<Self> {
        let (inner, tail) = line.trim().strip_prefix('[')?.split_once(']')?;
        let mut chars = inner.chars();
        let marker = chars.next()?;
        let id = chars.as_str().trim();
        if id.is_empty() {
            return None;
        }
        let (before_icon, icon, after_icon) = if let Some((before, rest)) = tail.split_once('{')
            && let Some((value, after)) = rest.split_once('}')
        {
            (before, Some(value.to_owned()), after)
        } else {
            (tail, None, "")
        };
        Some(Self {
            marker,
            id: id.into(),
            icon,
            before_icon: before_icon.into(),
            after_icon: after_icon.into(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Button {
    pub id: String,
    pub code: i32,
    pub handler: String,
    pub source: String,
    pub icon: u32,
    pub path: Option<String>,
    pub extra: Vec<String>,
}

impl Button {
    /// The installed registry reader defaults invalid icon numbers to zero.
    fn parse(line: &str, legacy: bool) -> Option<Self> {
        let mut fields = line.split(',').map(str::trim);
        let id = fields.next()?.to_owned();
        if id.is_empty() {
            return None;
        }
        let code = fields.next()?.parse().ok()?;
        let handler = fields.next()?.into();
        let source = fields.next()?.into();
        let parsed = fields.next()?.parse();
        let icon = if legacy {
            parsed.unwrap_or_default()
        } else {
            parsed.ok()?
        };
        let path = fields.next().map(str::to_owned);
        Some(Self {
            id,
            code,
            handler,
            source,
            icon,
            path,
            extra: fields.map(str::to_owned).collect(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Row {
    Include(String),
    Header(Header),
    Button(Button),
    Other(String),
}

impl Row {
    fn parse(line: &str, legacy: bool) -> Result<Self> {
        let line = line.trim();
        if line.is_empty() || line.starts_with(';') {
            return Ok(Self::Other(line.into()));
        }
        if let Some(path) = line.strip_prefix('%') {
            if path.trim().is_empty() {
                return Err(invalid("Empty TCR include"));
            }
            return Ok(Self::Include(path.trim().into()));
        }
        if line.starts_with('[') {
            return Header::parse(line)
                .map(Self::Header)
                .ok_or_else(|| invalid("Invalid TCR group"));
        }
        if line.contains(',') {
            return Button::parse(line, legacy)
                .map(Self::Button)
                .ok_or_else(|| invalid("Invalid TCR button"));
        }
        Ok(Self::Other(line.into()))
    }

    /// Parse one line with the original reader's fallback for bad icon numbers.
    #[must_use]
    pub fn installed(line: &str) -> Self {
        Self::parse(line, true).unwrap_or_else(|_| Self::Other(line.into()))
    }

    fn line(&self) -> String {
        match self {
            Self::Other(line) => line.clone(),
            Self::Include(path) => format!("%{path}"),
            Self::Header(h) => {
                let icon = h
                    .icon
                    .as_ref()
                    .map_or_else(String::new, |name| format!("{{{name}}}"));
                format!(
                    "[{}{}]{}{}{}",
                    h.marker, h.id, h.before_icon, icon, h.after_icon
                )
            }
            Self::Button(b) => {
                let mut fields = vec![
                    b.id.clone(),
                    b.code.to_string(),
                    b.handler.clone(),
                    b.source.clone(),
                    b.icon.to_string(),
                ];
                fields.extend(b.path.iter().cloned());
                fields.extend(b.extra.iter().cloned());
                fields.join(",")
            }
        }
    }
}

/// A single registry. Includes are plain data and never resolved by the codec.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct File {
    pub rows: Vec<Row>,
    original: String,
}

fn latin1(bytes: &[u8]) -> String {
    bytes.iter().copied().map(char::from).collect()
}

impl File {
    #[must_use]
    pub const fn new(rows: Vec<Row>) -> Self {
        Self {
            rows,
            original: String::new(),
        }
    }
    #[must_use]
    pub fn read_installed(bytes: &[u8]) -> Self {
        let original = latin1(bytes);
        let rows = original.lines().map(Row::installed).collect();
        Self { rows, original }
    }
    /// # Errors
    /// Reports malformed declarations and binary input.
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        if bytes.contains(&0) {
            return Err(invalid("Unexpected NUL in TCR"));
        }
        let original = latin1(bytes);
        let rows = original
            .lines()
            .map(|line| Row::parse(line, false))
            .collect::<Result<_>>()?;
        Ok(Self { rows, original })
    }
    /// # Errors
    /// Rejects unrepresentable characters and ambiguous line or field separators.
    pub fn encode(&self) -> Result<Vec<u8>> {
        let mut original = self.original.split_inclusive('\n');
        let mut out = String::new();
        for row in &self.rows {
            if !out.is_empty() && !out.ends_with('\n') {
                out.push_str("\r\n");
            }
            if let Some(raw) = original.next()
                && Row::parse(raw, false)
                    .as_ref()
                    .is_ok_and(|parsed| parsed == row)
            {
                out.push_str(raw);
            } else {
                out.push_str(&row.line());
                out.push_str("\r\n");
            }
        }
        let bytes = out
            .chars()
            .map(|c| u8::try_from(c).map_err(|_| invalid("TCR requires Latin-1")))
            .collect::<Result<Vec<_>>>()?;
        if Self::parse(&bytes)?.rows != self.rows {
            return Err(invalid("Ambiguous TCR fields"));
        }
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keeps_includes_and_unknown_columns() -> Result<()> {
        let bytes =
            b"; Caf\xe9\r\n %other.tcr\n[$hidden]:{icon} ;note\r\nx, -2,T,[Cat],004,,extra , 2";
        let mut file = File::parse(bytes)?;
        assert_eq!(file.encode()?, bytes);
        let Row::Button(b) = &mut file.rows[3] else {
            return Err(invalid("Missing button"));
        };
        assert_eq!(b.extra, ["extra", "2"]);
        b.code = 7;
        let edited = file.encode()?;
        assert_eq!(File::parse(&edited)?.rows, file.rows);
        assert!(edited.starts_with(b"; Caf\xe9\r\n %other.tcr\n[$hidden]:{icon} ;note\r\n"));
        Ok(())
    }
    #[test]
    fn rejects_bad_fields_and_injected_rows() {
        for text in ["[!]", "%", "id,1,T,lib,x", "bad,0", "a\0b"] {
            assert!(File::parse(text.as_bytes()).is_err());
        }
        let file = File::new(vec![Row::Include("x\n[!fake]".into())]);
        assert!(file.encode().is_err());
    }
}
