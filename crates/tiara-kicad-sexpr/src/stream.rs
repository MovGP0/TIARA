//! Visit one child at a time with the same token, depth and document limits as
//! `parse()`. Byte offsets include any BOM, comments and leading whitespace.
use super::{MAX_BYTES, MAX_NODES, Node, Reader, invalid};
use std::io::{Read, Result};
use std::ops::Range;

#[cfg(test)]
mod tests;

const BLOCK: usize = 64 * 1024;
pub const MAX_CHILD_BYTES: usize = 8 * 1024 * 1024;
const MAX_CHILD_NODES: usize = 500_000;

/// Read a single library record with byte ranges for its immediate items.
///
/// The first range is the record's tag. Offsets refer to the unmodified
/// source, even when a string has been unescaped in the returned tree.
///
/// # Errors
/// Requires exactly one bounded record without surrounding comments or data.
pub fn parse_record(text: &str, tag: &str) -> Result<(Node, Vec<Range<usize>>)> {
    if text.len() > MAX_CHILD_BYTES || text.as_bytes().contains(&0) {
        return Err(invalid("Invalid KiCad record size or NUL byte"));
    }
    let mut reader = Reader {
        rest: text
            .trim_start()
            .strip_prefix('(')
            .ok_or_else(|| invalid("Expected a KiCad record"))?,
        remaining: MAX_CHILD_NODES - 1,
    };
    let mut spans = Vec::new();
    let node = reader.list(1, |start, end| {
        spans.push(text.len() - start..text.len() - end);
    })?;
    if node.at(0) != Some(tag) || !reader.rest.trim().is_empty() {
        return Err(invalid(format!("Expected a single {tag} record")));
    }
    Ok((node, spans))
}

enum Phase {
    Open,
    Name,
    Children,
    Closed,
}

struct Document<'a> {
    root: &'a str,
    body: Range<usize>,
    phase: Phase,
    offset: usize,
    remaining: usize,
}

/// Visit each direct child of one `KiCad` document in source order.
///
/// The visitor receives a byte range suitable for seeking back to this child. A child is
/// valid only during the call. Discard partial work if the visit fails.
///
/// # Errors
/// Returns read, syntax or visitor errors. The input must be UTF-8. Individual
/// records are limited to 8 MiB and 500,000 nodes, in addition to the whole
/// document limits. Long comments count towards the next record's size.
pub fn visit_children(
    source: impl Read,
    root: &str,
    visit: impl FnMut(Range<usize>, &Node) -> Result<()>,
) -> Result<()> {
    visit_body(source, root, visit).map(drop)
}

/// Like [`visit_children`], also return the byte span between the root name
/// and its closing parenthesis, including comments and whitespace.
///
/// # Errors
/// Returns the same read, syntax and callback errors as [`visit_children`].
pub fn visit_body(
    mut source: impl Read,
    root: &str,
    mut visit: impl FnMut(Range<usize>, &Node) -> Result<()>,
) -> Result<Range<usize>> {
    let mut document = Document {
        root,
        body: 0..0,
        phase: Phase::Open,
        offset: 0,
        remaining: MAX_NODES - 1, // outer list
    };
    let mut buffer = Vec::new();
    loop {
        // Keep only an unfinished record. Double the window on retries so
        // reparsing a long record takes linear work overall.
        let start = buffer.len();
        let limit = start
            .max(BLOCK)
            .min(MAX_CHILD_BYTES + 1 - start)
            .min(MAX_BYTES + 1 - document.offset - start);
        let count = source
            .by_ref()
            .take(limit as u64)
            .read_to_end(&mut buffer)?;
        if document.offset + buffer.len() > MAX_BYTES || buffer[start..].contains(&0) {
            return Err(invalid("Invalid KiCad file size or NUL byte"));
        }
        let eof = count < limit;
        let input = match std::str::from_utf8(&buffer) {
            Ok(text) => text,
            Err(error) if !eof && error.error_len().is_none() => {
                std::str::from_utf8(&buffer[..error.valid_up_to()])
                    .map_err(|_| invalid("Expected UTF-8"))?
            }
            Err(_) => return Err(invalid("Expected UTF-8")),
        };
        let consumed = document.window(input, eof, &mut visit)?;
        if eof {
            return if matches!(document.phase, Phase::Closed) {
                Ok(document.body)
            } else {
                Err(invalid(format!("Expected a single {root} document")))
            };
        }
        document.offset += consumed;
        buffer.drain(..consumed);
        if buffer.len() > MAX_CHILD_BYTES {
            return Err(invalid("KiCad record exceeds 8 MiB"));
        }
    }
}

impl Document<'_> {
    fn window(
        &mut self,
        input: &str,
        eof: bool,
        visit: &mut impl FnMut(Range<usize>, &Node) -> Result<()>,
    ) -> Result<usize> {
        let mut reader = Reader {
            rest: if self.offset == 0 {
                input.strip_prefix('\u{feff}').unwrap_or(input)
            } else {
                input
            },
            remaining: 0,
        };
        loop {
            let committed = input.len() - reader.rest.len();
            reader.skip();
            if reader.rest.is_empty() {
                // A trailing comment might continue into the next window.
                return Ok(committed);
            }
            let start = input.len() - reader.rest.len();
            match self.phase {
                Phase::Open => {
                    reader.rest = reader
                        .rest
                        .strip_prefix('(')
                        .ok_or_else(|| invalid("Expected a KiCad document"))?;
                    self.phase = Phase::Name;
                }
                Phase::Closed => return Err(invalid("Unexpected data after KiCad document")),
                Phase::Children if reader.rest.starts_with(')') => {
                    self.body.end = self.offset + start;
                    reader.rest = &reader.rest[1..];
                    self.phase = Phase::Closed;
                }
                Phase::Name | Phase::Children => {
                    let available = self.remaining.min(MAX_CHILD_NODES);
                    reader.remaining = available;
                    let result = reader.read(1);
                    // Even a valid bare atom can continue in the next window.
                    if reader.rest.is_empty() && !eof {
                        return Ok(start);
                    }
                    let node = result?;
                    let end = input.len() - reader.rest.len();
                    if end - start > MAX_CHILD_BYTES {
                        return Err(invalid("KiCad record exceeds 8 MiB"));
                    }
                    self.remaining -= available - reader.remaining;
                    if matches!(self.phase, Phase::Name) {
                        if node.text() != Some(self.root) {
                            return Err(invalid(format!("Expected a {} document", self.root)));
                        }
                        self.body.start = self.offset + end;
                        self.phase = Phase::Children;
                    } else {
                        visit(self.offset + start..self.offset + end, &node)?;
                    }
                }
            }
        }
    }
}
