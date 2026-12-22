//! Derive byte ranges from top-level cards in a readable SPICE library.

use std::io;

use super::{Record, TABLE_COUNT, invalid};

#[derive(Debug)]
struct Card {
    name: Vec<u8>,
    start: usize,
    end: usize,
}

impl Card {
    fn new(name: &[u8], start: usize, end: usize) -> Self {
        Self {
            name: name.to_ascii_uppercase(),
            start,
            end,
        }
    }

    fn finish(self) -> io::Result<Record> {
        Ok(Record {
            name: self.name,
            offset: index_offset(self.start)?,
            length: index_offset(self.end - self.start)?,
        })
    }
}

/// Compiles source-order rows for all five native macro tables.
///
/// The returned ranges are offsets into the original bytes. Index aggregation
/// applies the native name ordering after combining per-library records.
///
/// # Errors
/// Returns an error for protected or binary data, a malformed declaration,
/// an unclosed block, or ranges beyond the native index field width.
pub fn compile_readable_spice(bytes: &[u8]) -> io::Result<[Vec<Record>; TABLE_COUNT]> {
    const UTF8_BOM: &[u8] = b"\xef\xbb\xbf";
    index_offset(bytes.len())?;
    let prefix = &bytes[..bytes.len().min(32)];
    if prefix
        .windows(crate::model_library::ENCRYPTED.len())
        .any(|window| window == crate::model_library::ENCRYPTED.as_bytes())
    {
        return Err(invalid(
            "An encrypted SPICE library requires an external index",
        ));
    }
    if bytes.contains(&0) || bytes.starts_with(b"\xff\xfe") || bytes.starts_with(b"\xfe\xff") {
        return Err(invalid(
            "Unsupported SPICE library encoding for a byte-offset index",
        ));
    }

    let text = bytes.strip_prefix(UTF8_BOM).unwrap_or(bytes);
    compile_cards(text, bytes.len() - text.len())
}

fn compile_cards(text: &[u8], mut offset: usize) -> io::Result<[Vec<Record>; TABLE_COUNT]> {
    let mut tables = std::array::from_fn(|_| Vec::new());
    let mut depth = 0_usize;
    let mut subcircuit: Option<Card> = None;
    let mut model: Option<Card> = None;
    let mut block: Option<(Block, Card)> = None;
    let mut header = offset;
    for line in raw_lines(text) {
        let body = line.trim_ascii_start();
        let start = offset + line.len() - body.len();
        offset += line.len();

        if let Some(pending) = &mut model {
            if body.starts_with(b"+") || (body.is_empty() && pending.end == offset - line.len()) {
                pending.end = offset;
                continue;
            }
            if body.is_empty() || body.starts_with(b"*") || body.starts_with(b";") {
                continue;
            }
            if let Some(finished) = model.take() {
                header = finished.end;
                tables[1].push(finished.finish()?);
            }
        }

        let statement = body.split(|&byte| byte == b';').next().unwrap_or_default();
        let mut words = statement
            .split(|byte| byte.is_ascii_whitespace() || *byte == b'(')
            .filter(|word| !word.is_empty());
        let Some(directive) = words.next() else {
            continue;
        };
        if let Some((kind, _)) = &block {
            if directive.eq_ignore_ascii_case(kind.end()) {
                if let Some((kind, mut card)) = block.take() {
                    card.end = offset;
                    tables[kind.table()].push(card.finish()?);
                    header = offset;
                }
            } else if Block::opening(directive).is_some() || Block::closing(directive) {
                return Err(invalid("Nested or mismatched SPICE macro blocks"));
            }
            // HDL text may contain SPICE statements. They belong to the macro.
            continue;
        }
        if let Some(kind) = Block::opening(directive) {
            if depth != 0 {
                return Err(invalid(
                    "A macro block cannot begin inside a SPICE subcircuit",
                ));
            }
            // S-parameter data starts with its Touchstone header and comments.
            // HDL ranges start at the declaration, excluding separator lines.
            let begin = if kind == Block::Hdl { start } else { header };
            block = Some((kind, Card::new(declared_name(words.next())?, begin, offset)));
        } else if Block::closing(directive) {
            return Err(invalid("Unexpected SPICE macro block terminator"));
        } else if directive.eq_ignore_ascii_case(b".SUBCKT") {
            let name = declared_name(words.next())?;
            if depth == 0 {
                subcircuit = Some(Card::new(name, start, offset));
            }
            depth += 1;
        } else if directive.eq_ignore_ascii_case(b".ENDS") {
            depth = depth
                .checked_sub(1)
                .ok_or_else(|| invalid("SPICE .ENDS has no matching .SUBCKT"))?;
            if let Some(mut finished) = subcircuit.take_if(|_| depth == 0) {
                finished.end = offset;
                tables[0].push(finished.finish()?);
                header = offset;
            }
        } else if depth == 0 && directive.eq_ignore_ascii_case(b".MODEL") {
            model = Some(Card::new(declared_name(words.next())?, start, offset));
        }
    }
    if block.is_some() {
        return Err(invalid("Unterminated SPICE macro block"));
    }
    if subcircuit.is_some() {
        return Err(invalid("SPICE .SUBCKT has no matching .ENDS"));
    }
    if let Some(finished) = model {
        tables[1].push(finished.finish()?);
    }
    Ok(tables)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Block {
    TwoPort,
    OnePort,
    Hdl,
}

impl Block {
    const fn opening(directive: &[u8]) -> Option<Self> {
        if directive.eq_ignore_ascii_case(b".SPARAMS2P") {
            Some(Self::TwoPort)
        } else if directive.eq_ignore_ascii_case(b".SPARAMS1P") {
            Some(Self::OnePort)
        } else if directive.eq_ignore_ascii_case(b".VHDLMACROBEGIN") {
            Some(Self::Hdl)
        } else {
            None
        }
    }

    const fn table(self) -> usize {
        match self {
            Self::TwoPort => 2,
            Self::OnePort => 3,
            Self::Hdl => 4,
        }
    }

    const fn end(self) -> &'static [u8] {
        match self {
            Self::OnePort | Self::TwoPort => b".ENDSPARAMS",
            Self::Hdl => b".VHDLMACROEND",
        }
    }

    const fn closing(directive: &[u8]) -> bool {
        directive.eq_ignore_ascii_case(Self::OnePort.end())
            || directive.eq_ignore_ascii_case(Self::Hdl.end())
    }
}

fn declared_name(name: Option<&[u8]>) -> io::Result<&[u8]> {
    let name = name.ok_or_else(|| invalid("A SPICE declaration has no name"))?;
    if name.len() > usize::from(u8::MAX) {
        return Err(invalid("SPICE declaration name exceeds 255 bytes"));
    }
    Ok(name)
}

fn raw_lines(mut bytes: &[u8]) -> impl Iterator<Item = &[u8]> {
    std::iter::from_fn(move || {
        if bytes.is_empty() {
            return None;
        }
        let end = bytes.iter().position(|byte| matches!(byte, b'\r' | b'\n'));
        let length = end.map_or(bytes.len(), |at| {
            at + if bytes[at..].starts_with(b"\r\n") {
                2
            } else {
                1
            }
        });
        let (line, remaining) = bytes.split_at(length);
        bytes = remaining;
        Some(line)
    })
}

fn index_offset(offset: usize) -> io::Result<u32> {
    u32::try_from(offset)
        .map_err(|_| invalid("SPICE library exceeds the native index offset range"))
}
