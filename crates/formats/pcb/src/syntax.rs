//! Structural reader for the gEDA PCB file grammar, including nested
//! elements, font symbols, polygons, holes and net lists.
use crate::invalid;
use std::io;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Unit {
    /// Parentheses, 0.0254 mm.
    Mil,
    /// Brackets, 0.000254 mm.
    Centimil,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Record {
    pub tag: String,
    pub unit: Unit,
    pub fields: Vec<String>,
    pub children: Vec<Self>,
}

impl Record {
    /// # Errors
    /// Requires a valid length. Explicit units override the delimiters.
    pub fn mm(&self, index: usize) -> io::Result<f64> {
        let field = self
            .fields
            .get(index)
            .ok_or_else(|| invalid("Missing PCB length"))?;
        let digits = field.trim_end_matches(|c: char| c.is_ascii_alphabetic());
        let factor = match &field[digits.len()..] {
            "nm" | "px" => 1e-6,
            "um" => 1e-3,
            "mm" => 1.0,
            "m" => 1000.0,
            "km" => 1e6,
            "in" => 25.4,
            "mil" => 0.0254,
            "umil" => 0.000_000_254,
            "" if self.unit == Unit::Mil => 0.0254,
            "" | "cmil" => 0.000_254,
            _ => return Err(invalid("Unsupported PCB length unit")),
        };
        let value = digits
            .parse::<f64>()
            .map_err(|_| invalid("Invalid PCB length"))?
            * factor;
        if value.is_finite() {
            Ok(value)
        } else {
            Err(invalid("Nonfinite PCB length"))
        }
    }
}

/// Keep the unmodified file for lossless relay, including comments and
/// vendor records. Use a typed board for generating new output.
#[derive(Clone, Debug)]
pub struct Document {
    source: String,
    records: Vec<Record>,
    header: usize,
}

impl Document {
    #[must_use]
    pub fn source(&self) -> &str {
        &self.source
    }
    #[must_use]
    pub fn records(&self) -> &[Record] {
        &self.records
    }
    #[must_use]
    pub fn header(&self) -> &Record {
        &self.records[self.header]
    }
}

struct Reader<'a> {
    input: &'a str,
    remaining: usize,
}

impl Reader<'_> {
    fn skip(&mut self) {
        loop {
            self.input = self.input.trim_start();
            if self.input.starts_with('#') {
                self.input = self.input.split_once('\n').map_or("", |(_, tail)| tail);
            } else {
                break;
            }
        }
    }

    fn take(&mut self, c: char) -> bool {
        if let Some(tail) = self.input.strip_prefix(c) {
            self.input = tail;
            true
        } else {
            false
        }
    }

    fn charge(&mut self) -> io::Result<()> {
        self.remaining = self
            .remaining
            .checked_sub(1)
            .ok_or_else(|| invalid("Too many PCB fields"))?;
        Ok(())
    }

    fn word(&mut self) -> io::Result<String> {
        let n = self
            .input
            .find(|c: char| c.is_whitespace() || "()[]\"".contains(c))
            .unwrap_or(self.input.len());
        if n == 0 {
            return Err(invalid("Expected PCB token"));
        }
        let (word, tail) = self.input.split_at(n);
        self.input = tail;
        Ok(word.to_owned())
    }

    fn value(&mut self) -> io::Result<String> {
        self.charge()?;
        if self.take('\'') {
            // Symbol(''' 12) is the apostrophe glyph.
            let c = self
                .input
                .chars()
                .next()
                .ok_or_else(|| invalid("Missing PCB glyph"))?;
            self.take(c);
            if !self.take('\'') {
                return Err(invalid("Invalid PCB glyph"));
            }
            return Ok(c.to_string());
        }
        if !self.take('"') {
            return self.word();
        }
        let mut s = String::new();
        let mut iter = self.input.chars();
        while let Some(c) = iter.next() {
            match c {
                '"' => {
                    self.input = iter.as_str();
                    return Ok(s);
                }
                '\\' => s.push(iter.next().ok_or_else(|| invalid("Invalid PCB escape"))?),
                _ => s.push(c),
            }
        }
        Err(invalid("Unterminated PCB string"))
    }

    fn sequence(&mut self, depth: u8) -> io::Result<Vec<Record>> {
        if depth > 16 {
            return Err(invalid("PCB nesting too deep"));
        }
        let mut records = Vec::new();
        loop {
            self.skip();
            if (depth == 0 && self.input.is_empty()) || (depth > 0 && self.take(')')) {
                return Ok(records);
            }
            self.charge()?;
            let tag = if self.input.starts_with(['[', '(']) && depth > 0 {
                String::new()
            } else {
                self.word()?
            };
            self.skip();
            if tag == "Hole" {
                if !self.take('(') {
                    return Err(invalid("Expected PCB hole points"));
                }
                records.push(Record {
                    tag,
                    unit: Unit::Mil,
                    fields: Vec::new(),
                    children: self.sequence(depth + 1)?,
                });
                continue;
            }
            let (unit, end) = if self.take('[') {
                (Unit::Centimil, ']')
            } else if self.take('(') {
                (Unit::Mil, ')')
            } else {
                return Err(invalid("Missing PCB record opener"));
            };
            let mut fields = Vec::new();
            loop {
                self.skip();
                if self.take(end) {
                    break;
                }
                fields.push(self.value()?);
            }
            self.skip();
            let children = if matches!(
                tag.as_str(),
                "Element" | "Layer" | "Polygon" | "Symbol" | "NetList" | "Net"
            ) {
                if !self.take('(') {
                    return Err(invalid("Missing PCB record body"));
                }
                self.sequence(depth + 1)?
            } else {
                Vec::new()
            };
            records.push(Record {
                tag,
                unit,
                fields,
                children,
            });
        }
    }
}

pub fn parse(bytes: &[u8]) -> io::Result<Document> {
    if bytes.len() > 32 * 1024 * 1024 || bytes.contains(&0) {
        return Err(invalid("Invalid PCB file size or NUL"));
    }
    let source = std::str::from_utf8(bytes).map_err(|_| invalid("Expected UTF-8 PCB file"))?;
    let records = Reader {
        input: source.trim_start_matches('\u{feff}'),
        remaining: 1_000_000,
    }
    .sequence(0)?;
    let header = usize::from(records.first().is_some_and(|r| r.tag == "FileVersion"));
    let pcb = records
        .get(header)
        .filter(|r| r.tag == "PCB")
        .ok_or_else(|| invalid("Missing PCB header"))?;
    if records[header + 1..].iter().any(|r| r.tag == "PCB")
        || !matches!(pcb.fields.len(), 1 | 3)
        || (pcb.fields.len() == 3 && (pcb.mm(1)? <= 0.0 || pcb.mm(2)? <= 0.0))
    {
        return Err(invalid("Invalid PCB dimensions or duplicate board"));
    }
    Ok(Document {
        source: source.to_owned(),
        records,
        header,
    })
}
