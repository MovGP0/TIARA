//! `Xyce deck` export boundary (TIARA-8a4.36.29).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "xyce",
    name: "Xyce deck",
    extensions: &["cir"],
};

use tiara_format_spice::Dialect;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Xyce;

impl Dialect for Xyce {
    const SUFFIX: &'static str = " (Xyce format)";
    const OUTPUT_PREFIXES: &'static [&'static str] =
        &[".OPTIONS OUTPUT ", ".OPTIONS TIMEINT ", ".PRINT "];
    const LIBRARY: &'static str = ".INC";
}

/// `Xyce` User's Guide, time integration methods. Both first-order choices
/// reduce to backward Euler. Leave MINORD at one for startup and breakpoints.
pub const BACKWARD_EULER: &str = ".OPTIONS TIMEINT METHOD=TRAP MAXORD=1";
pub const TRAPEZOIDAL: &str = ".OPTIONS TIMEINT METHOD=TRAP MAXORD=2";
pub const GEAR: &str = ".OPTIONS TIMEINT METHOD=GEAR MAXORD=2";

/// Ordered, lossless physical records with this simulator's output rules.
pub type Deck = tiara_format_spice::Deck<Xyce>;

use std::fmt::Write as _;
use tiara_format_spice::ListSweep;

#[must_use]
pub fn dc(ranges: &[ListSweep]) -> String {
    let mut directive = ".DC".to_owned();
    for range in ranges {
        let _ = write!(directive, " {} {}", range.source, range.listed());
    }
    directive
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputKind {
    Dc,
    Ac,
    Transient,
}

impl OutputKind {
    #[must_use]
    pub fn print(self, outputs: &str) -> String {
        let word = match self {
            Self::Dc => "DC",
            Self::Ac => "AC",
            Self::Transient => "TRAN",
        };
        format!(".PRINT {word} FORMAT=CSV PRECISION=17 {outputs}")
    }
}

/// The first TRAN field is an initial integration step. Output timing
/// requires a separate interval and an explicit start anchor.
#[must_use]
pub fn output_interval(increment: f64, begin: f64) -> String {
    format!(".OPTIONS OUTPUT INITIAL_INTERVAL={increment:e} {begin:e} {increment:e}")
}
