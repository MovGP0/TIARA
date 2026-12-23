//! `PSpice deck` export boundary (TIARA-8a4.36.25).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "pspice",
    name: "PSpice deck",
    extensions: &["cir"],
};

use tiara_format_spice::Dialect;
use tiara_format_spice::{Analysis, DcRange};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PSpice;

impl Dialect for PSpice {
    const SUFFIX: &'static str = " (PSpice format)";
    const POSTFIX: &'static [&'static str] = &[".LIB"];
}

/// Ordered, lossless physical records with this simulator's output rules.
pub type Deck = tiara_format_spice::Deck<PSpice>;

/// `PSpice` reads the increment magnitude even on descending sweeps.
#[must_use]
pub fn dc(mut main: DcRange, mut nested: Option<DcRange>) -> Analysis {
    for range in std::iter::once(&mut main).chain(nested.iter_mut()) {
        if range.step.starts_with('-') {
            range.step.remove(0);
        }
    }
    Analysis::Dc {
        linear_keyword: true,
        main,
        nested,
    }
}

pub const STARTUP: tiara_format_spice::Startup = tiara_format_spice::Startup::SkipBp;
