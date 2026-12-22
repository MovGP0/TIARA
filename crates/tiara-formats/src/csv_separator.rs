//! Working out what a delimited file is delimited by.
//!
//! The application accepts two separators and has to guess which a given file
//! uses. What it does when it cannot guess is the part worth keeping: there
//! are two callers, and they disagree about whether that is a problem.

/// The separator preferred when a line carries both.
pub const PREFERRED_SEPARATOR: char = ',';

/// The separator accepted when the preferred one is absent.
pub const ALTERNATIVE_SEPARATOR: char = ';';

/// What the sniffer answers when it finds neither.
///
/// Part of Ghidra function `FUN_012e1bd0` at `0x012E1BD0`.
///
/// A space, which is not a separator this application accepts — so the
/// sentinel is a real character rather than a flag, and a caller that ignores
/// the distinction splits on spaces instead of failing.
pub const NO_SEPARATOR_FOUND: char = ' ';

/// Reported when a file uses neither accepted separator.
pub const NON_STANDARD_SEPARATOR_MESSAGE: &str =
    "Separate character is not standard! Use comma or semicolon.";

/// Implements Ghidra function `FUN_012e1bd0` at `0x012E1BD0`.
///
/// Guesses what one line is delimited by.
///
/// The preferred separator is looked for first and wins outright when both
/// appear, so a line carrying a semicolon inside a comma-separated field is
/// read the way it was written rather than the other way round. Only the
/// presence of a character is tested — not how many there are — so one stray
/// comma in a semicolon-separated file is enough to mislead it, which is why
/// the stricter caller exists.
#[must_use]
pub fn sniff_separator(line: &str) -> char {
    if line.contains(PREFERRED_SEPARATOR) {
        return PREFERRED_SEPARATOR;
    }
    if line.contains(ALTERNATIVE_SEPARATOR) {
        return ALTERNATIVE_SEPARATOR;
    }
    NO_SEPARATOR_FOUND
}

/// How strictly a caller wants the guess taken.
///
/// Part of Ghidra function `FUN_012e1ca0` at `0x012E1CA0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeparatorStrictness {
    /// Recovered mode 0: a file using neither separator is refused.
    Required,
    /// Recovered mode 1: it is accepted, and the caller deals with whatever
    /// comes back.
    Optional,
    /// Any other mode, which does not look at the line at all.
    Skipped,
}

impl SeparatorStrictness {
    /// Recovers a strictness from its mode.
    #[must_use]
    pub const fn from_mode(mode: i32) -> Self {
        match mode {
            0 => Self::Required,
            1 => Self::Optional,
            _ => Self::Skipped,
        }
    }
}

/// Why a separator could not be settled on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NonStandardSeparator;

impl core::fmt::Display for NonStandardSeparator {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.write_str(NON_STANDARD_SEPARATOR_MESSAGE)
    }
}

impl std::error::Error for NonStandardSeparator {}

/// Implements Ghidra function `FUN_012e1ca0` at `0x012E1CA0`.
///
/// Settles what a line is delimited by, as strictly as the caller asked.
///
/// The same guess serves all three modes; they differ only in what they do
/// with a failure. The strict mode refuses outright, because a file it cannot
/// read is better reported than silently read wrongly. The lenient one hands
/// the sentinel back, leaving the caller to decide. The third does not look
/// at all and answers the sentinel without reading anything — so a caller
/// that already knows its separator pays nothing to ask.
///
/// # Errors
///
/// Returns [`NonStandardSeparator`] when the strict mode finds neither
/// separator.
pub fn settle_separator(
    line: &str,
    strictness: SeparatorStrictness,
) -> Result<char, NonStandardSeparator> {
    match strictness {
        SeparatorStrictness::Skipped => Ok(NO_SEPARATOR_FOUND),
        SeparatorStrictness::Optional => Ok(sniff_separator(line)),
        SeparatorStrictness::Required => {
            let found = sniff_separator(line);
            if found == NO_SEPARATOR_FOUND {
                return Err(NonStandardSeparator);
            }
            Ok(found)
        }
    }
}

#[cfg(test)]
#[path = "csv_separator_tests.rs"]
mod csv_separator_tests;
