//! `TINA SPICE deck` export boundary (TIARA-8a4.36.24).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "tina-spice",
    name: "TINA SPICE deck",
    extensions: &["cir"],
};

use tiara_format_spice::Dialect;
use tiara_format_spice::{Analysis, DcRange};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Tina;

impl Dialect for Tina {
    const SUFFIX: &'static str = " (TINA Netlist Editor format)";
}

/// Ordered, lossless physical records with this simulator's output rules.
pub type Deck = tiara_format_spice::Deck<Tina>;

/// The native editor requires an explicit linear sweep keyword.
#[must_use]
pub const fn dc(main: DcRange, nested: Option<DcRange>) -> Analysis {
    Analysis::Dc {
        linear_keyword: true,
        main,
        nested,
    }
}
