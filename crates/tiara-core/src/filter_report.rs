//! The written report a filter design produces.
//!
//! What was asked for and what came out: the approximation, the selectivity,
//! the band edges and gains, the order, and then the coefficients and component
//! values. It is a fixed-width report meant to be read in a monospaced face, so
//! the spacing in the labels is part of it and is reproduced exactly.
//!
//! Reproducing it exactly means keeping three things that are wrong. The labels
//! for a filter with two bands are one character longer than the labels for one
//! with a single band and are not padded to make up for it, so the two forms of
//! the report do not line up with each other. The header over the coefficients
//! spells one of its three terms in lower case where the other two are capital.
//! And the two halves of that header are spaced differently from each other.

/// How the filter is to be built.
///
/// Implements Ghidra function `FUN_01192ee0` at `0x01192EE0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Realisation {
    /// Out of resistors, capacitors and inductors alone.
    Passive,
    /// With amplifiers.
    Active,
}

/// What the report calls each.
///
/// Part of Ghidra function `FUN_01192ee0` at `0x01192EE0`.
pub const REALISATION_WORDS: [(Realisation, &str); 2] = [
    (Realisation::Passive, "PASSIVE"),
    (Realisation::Active, "ACTIVE"),
];

/// Which family of response was asked for.
///
/// Implements Ghidra function `FUN_01192ee0` at `0x01192EE0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Approximation {
    /// Flattest in the passband.
    Butterworth,
    /// Ripple in the passband, steeper edge.
    Chebyshev,
    /// Ripple in both, steepest edge.
    Elliptic,
    /// Ripple in the stopband only.
    InverseChebyshev,
}

/// What the report calls each family.
///
/// Part of Ghidra function `FUN_01192ee0` at `0x01192EE0`.
///
/// The fourth is abbreviated and the other three are not, and the abbreviation
/// carries a full stop inside it as well as at the end.
pub const APPROXIMATION_WORDS: [(Approximation, &str); 4] = [
    (Approximation::Butterworth, "Butterworth"),
    (Approximation::Chebyshev, "Chebyshev"),
    (Approximation::Elliptic, "Elliptic"),
    (Approximation::InverseChebyshev, "Inv. Cheby."),
];

/// Which part of the spectrum the filter keeps.
///
/// Implements Ghidra function `FUN_01192ee0` at `0x01192EE0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Selectivity {
    /// Keeps what is above.
    Highpass,
    /// Keeps what is below.
    Lowpass,
    /// Keeps a band.
    Bandpass,
    /// Removes a band.
    Bandstop,
}

/// What the report calls each.
///
/// Part of Ghidra function `FUN_01192ee0` at `0x01192EE0`.
pub const SELECTIVITY_WORDS: [(Selectivity, &str); 4] = [
    (Selectivity::Highpass, "Highpass"),
    (Selectivity::Lowpass, "Lowpass"),
    (Selectivity::Bandpass, "Bandpass"),
    (Selectivity::Bandstop, "Bandstop"),
];

/// Implements part of Ghidra function `FUN_01192ee0` at `0x01192EE0`.
///
/// Whether a selectivity needs two band edges rather than one.
#[must_use]
pub const fn has_two_bands(selectivity: Selectivity) -> bool {
    matches!(selectivity, Selectivity::Bandpass | Selectivity::Bandstop)
}

/// The labels for a filter with one band.
///
/// Part of Ghidra function `FUN_01192ee0` at `0x01192EE0`.
pub const SINGLE_BAND_LABELS: [&str; 4] = [
    "    Passband gain         (dB): ",
    "    Stopband gain         (dB): ",
    "    Passband frequency    (Hz): ",
    "    Stopband frequency    (Hz): ",
];

/// The labels for a filter with two.
///
/// Part of Ghidra function `FUN_01192ee0` at `0x01192EE0`.
///
/// The same labels with a number added, and nothing taken away to make room —
/// so every one of them is a character longer than its single-band counterpart
/// and the colon sits one column further right. In a report meant to be read in
/// a monospaced face that is visible: a lowpass report and a bandpass report do
/// not line up with one another.
pub const DUAL_BAND_LABELS: [&str; 8] = [
    "    Passband1 gain         (dB): ",
    "    Stopband1 gain         (dB): ",
    "    Passband2 gain         (dB): ",
    "    Stopband2 gain         (dB): ",
    "    Passband1 frequency    (Hz): ",
    "    Stopband1 frequency    (Hz): ",
    "    Passband2 frequency    (Hz): ",
    "    Stopband2 frequency    (Hz): ",
];

/// Implements part of Ghidra function `FUN_01192ee0` at `0x01192EE0`.
///
/// Which column the value starts in, for one label.
#[must_use]
pub fn value_column(label: &str) -> Option<usize> {
    label.find(": ").map(|at| at + 2)
}

/// The labels that name what was asked for rather than a number.
///
/// Part of Ghidra function `FUN_01192ee0` at `0x01192EE0`.
pub const CHOICE_LABELS: [&str; 2] = [
    "    Filter approximation :      ",
    "    Filter selectivity:         ",
];

/// The labels for what came out.
///
/// Part of Ghidra function `FUN_01192ee0` at `0x01192EE0`.
pub const RESULT_LABELS: [&str; 2] = [
    "    Filter Length or Order        = ",
    "    Overall Gain                  = ",
];

/// The heading over the coefficients.
///
/// Part of Ghidra function `FUN_01192ee0` at `0x01192EE0`.
pub const COEFFICIENT_HEADING: &str =
    "    Numerator Coefficients                Denominator Coefficients";

/// The line naming the powers each coefficient belongs to.
///
/// Part of Ghidra function `FUN_01192ee0` at `0x01192EE0`.
///
/// Two halves, one for each side. The variable is written as a capital in the
/// two higher powers and in lower case in the constant term, in both halves —
/// and the two halves are not spaced alike, so they do not sit over their own
/// columns identically.
pub const POWERS_LINE: &str =
    " st.[    S^2   +     S^1  +     s^0  ] [    S^2   +     S^1  +    s^0   ]";

/// The rule beneath it.
///
/// Part of Ghidra function `FUN_01192ee0` at `0x01192EE0`.
pub const COEFFICIENT_RULE: &str =
    " ========================================================================";

/// The heading over the component values.
///
/// Part of Ghidra function `FUN_01192ee0` at `0x01192EE0`.
pub const COMPONENT_HEADING: &str = " Common Component Values  ";

/// The rule beneath that.
///
/// Part of Ghidra function `FUN_01192ee0` at `0x01192EE0`.
pub const COMPONENT_RULE: &str = " =====================================";

/// The heading over the per-stage values.
///
/// Part of Ghidra function `FUN_01192ee0` at `0x01192EE0`.
pub const STAGE_HEADING: &str = " Stage  R Value     R_B Value    Special";

/// The rule beneath that one.
///
/// Part of Ghidra function `FUN_01192ee0` at `0x01192EE0`.
pub const STAGE_RULE: &str = " =====  =========   ==========   =================";

/// What a stage that is only first order is marked with.
///
/// Part of Ghidra function `FUN_01192ee0` at `0x01192EE0`.
pub const FIRST_ORDER_NOTE: &str = "     1st Order section";

/// What the report says when it cannot make sense of what it was given.
///
/// Part of Ghidra function `FUN_01192ee0` at `0x01192EE0`.
///
/// A bare noun. The message names the field and says nothing else — not what the
/// value was, not what was expected, not even that anything is wrong. And the
/// second of the two is raised from two different places, so two different
/// faults produce a message that cannot be told apart.
pub const REFUSALS: [&str; 2] = ["filter kind", "filter select"];

/// How many places each refusal is raised from.
///
/// Part of Ghidra function `FUN_01192ee0` at `0x01192EE0`.
pub const REFUSAL_SITES: [(&str, usize); 2] = [("filter kind", 1), ("filter select", 2)];

/// Implements part of Ghidra function `FUN_01192ee0` at `0x01192EE0`.
///
/// The refusals whose message cannot say which fault produced it.
#[must_use]
pub fn ambiguous_refusals() -> Vec<&'static str> {
    REFUSAL_SITES
        .iter()
        .filter(|(_, sites)| *sites > 1)
        .map(|(message, _)| *message)
        .collect()
}

#[cfg(test)]
#[path = "filter_report_tests.rs"]
mod filter_report_tests;
