//! `LTspice deck` export boundary (TIARA-8a4.36.26).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "ltspice",
    name: "LTspice deck",
    extensions: &["cir"],
};

use tiara_format_spice::Dialect;
use tiara_format_spice::{Analysis, DcRange};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LtSpice;

impl Dialect for LtSpice {
    const SUFFIX: &'static str = " (LTSpice format)";
    const OUTPUT_PREFIXES: &'static [&'static str] = &[".OPTIONS METHOD="];
}

/// Explicit, unmodified second-order integration (Analog Devices .OPTIONS).
pub const TRAPEZOIDAL: &str = ".OPTIONS METHOD=TRAP";
pub const GEAR: &str = ".OPTIONS METHOD=GEAR";

/// Ordered, lossless physical records with this simulator's output rules.
pub type Deck = tiara_format_spice::Deck<LtSpice>;

/// Omit the LIN keyword and retain signed increments.
#[must_use]
pub const fn dc(main: DcRange, nested: Option<DcRange>) -> Analysis {
    Analysis::Dc {
        linear_keyword: false,
        main,
        nested,
    }
}

pub const IDEAL_INDUCTOR: &str = " Rser=0";

#[must_use]
pub fn ac_excitation(value: f64) -> String {
    format!(" AC={value:e}")
}
