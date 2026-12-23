//! TBT title block template import boundary (TIARA-8a4.36.79).
//!
//! A TBT template is a list of `key=value` lines describing fonts, frame
//! rectangles, fixed captions and fill-in fields, with distances in
//! template units. The same lines are embedded in schematic (TSC) files, so
//! [`layout`] maps already decoded lines and [`decode_lines`] decodes a file.
#![forbid(unsafe_code)]

use std::io;

use tiara_circuit::title_block::Layout;
use tiara_format_ports::{Format, Import, ImportMapper};

pub mod codec;
pub mod mapper;
pub mod text;

use codec::Template;
use mapper::LayoutMapper;
pub use text::decode_lines;

pub const FORMAT: Format = Format {
    id: "tbt",
    name: "Title block template",
    extensions: &["tbt"],
};

/// Adapter for title block template files.
pub struct Tbt;

impl Import<Layout> for Tbt {
    type Error = io::Error;

    fn import(&self, bytes: &[u8]) -> io::Result<Layout> {
        layout(&decode_lines(bytes)?)
    }
}

/// Map decoded template lines, such as those embedded in a schematic, to a layout.
///
/// # Errors
/// Refuses anything outside the supported TBT 1.0–1.2 records, their limits and
/// their relationships; no partial layout is returned.
pub fn layout(lines: &[String]) -> io::Result<Layout> {
    LayoutMapper.to_model(&Template::parse(lines)?)
}

pub(crate) fn invalid<M>(message: M) -> io::Error
where
    M: Into<Box<dyn std::error::Error + Send + Sync>>,
{
    io::Error::new(io::ErrorKind::InvalidData, message)
}

#[cfg(test)]
mod tests;
