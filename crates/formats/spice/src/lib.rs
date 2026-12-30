//! `SPICE netlist` import and export boundary (TIARA-8a4.36.23).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "spice",
    name: "SPICE netlist",
    extensions: &["cir", "sp", "spice"],
};

use std::io;

pub mod bipolar;
pub mod coupling;
pub mod cpl;
mod deck;
pub mod diode;
pub mod jfet;
pub mod line;
pub mod lossy_line;
pub mod model;
pub mod mosfet;
pub mod options;
pub mod passive;
mod request;
mod sections;
pub mod source;
pub mod switch;

pub use deck::{Card, Deck, Ending, Line, Statement};
pub use request::{Analysis, DcRange, Scale, Startup};
pub use sections::{Sections, Termination};

pub const END: &str = ".END";

fn invalid(message: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

/// Syntax supplied by an individual simulator's file crate. Input retains
/// the actual title and statements, including any simulator-specific fields.
pub trait Dialect: Default + Copy {
    const SUFFIX: &'static str;
    const ALLOW_MACRO_FRAGMENT: bool = true;
    const LIBRARY: &'static str = ".LIB";
    const PREFIX: &'static [&'static str] = &[];
    /// Additional physical lines belonging to the preceding analysis.
    const OUTPUT_PREFIXES: &'static [&'static str] = &[];
    const POSTFIX: &'static [&'static str] = &[];

    #[must_use]
    fn heading(title: &str) -> Vec<String> {
        vec![format!("{title}{}", Self::SUFFIX)]
    }

    /// Return the underlying title and count of extra heading lines.
    #[must_use]
    fn read_heading(title: &str, _body: &[Line]) -> (String, usize) {
        (
            title.strip_suffix(Self::SUFFIX).unwrap_or(title).to_owned(),
            0,
        )
    }

    /// # Errors
    /// Reports a physical line that cannot be stored in this dialect.
    fn validate_line(_text: &str) -> io::Result<()> {
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Spice;
impl Dialect for Spice {
    const ALLOW_MACRO_FRAGMENT: bool = false;
    const SUFFIX: &'static str = "";
}

/// # Errors
/// Rejects invalid text, continuation and record boundaries.
pub fn decode(bytes: &[u8]) -> io::Result<Deck> {
    Deck::decode(bytes)
}

/// # Errors
/// Rejects a deck that would change structure on reload.
pub fn encode(deck: &Deck) -> io::Result<Vec<u8>> {
    deck.encode()
}

/// A source and its exact, ordered sweep samples for list dialects.
#[derive(Debug, Clone, PartialEq)]
pub struct ListSweep {
    pub source: String,
    pub values: Vec<f64>,
}

impl ListSweep {
    #[must_use]
    pub fn listed(&self) -> String {
        use std::fmt::Write as _;
        let mut list = "LIST".to_owned();
        for (index, value) in self.values.iter().enumerate() {
            if index > 0 && index % 8 == 0 {
                list.push_str("\n+");
            }
            let _ = write!(list, " {value:e}");
        }
        list
    }
}
