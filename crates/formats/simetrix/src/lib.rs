//! `SIMetrix deck` export boundary (TIARA-8a4.36.27).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "simetrix",
    name: "SIMetrix deck",
    extensions: &["cir"],
};

use tiara_format_spice::Dialect;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Simetrix;

impl Dialect for Simetrix {
    const SUFFIX: &'static str = " (SIMetrix format)";
    const PREFIX: &'static [&'static str] = &["*#SIMETRIX"];
    const OUTPUT_PREFIXES: &'static [&'static str] = &[".OPTIONS METHOD="];
}

/// `SIMetrix` Simulator Reference, Accuracy and Integration Methods.
/// ORDER=1 requests backward Euler for either method.
#[must_use]
pub fn integration(gear: bool, order: u8) -> String {
    let method = if gear { "GEAR" } else { "TRAP" };
    format!(".OPTIONS METHOD={method} ORDER={order}")
}

/// Ordered, lossless physical records with this simulator's output rules.
pub type Deck = tiara_format_spice::Deck<Simetrix>;

use std::fmt::Write as _;
use tiara_format_spice::ListSweep;

pub const IDEAL_CAPACITOR: &str = " ESR=0";

#[must_use]
pub fn dc(ranges: &[ListSweep]) -> String {
    let mut directive = ".DC".to_owned();
    for (index, range) in ranges.iter().enumerate() {
        let prefix = if index == 0 {
            " DEVICE"
        } else {
            " SWEEP DEVICE"
        };
        let _ = write!(directive, "{prefix} {} {}", range.source, range.listed());
    }
    directive
}
