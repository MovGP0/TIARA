//! Reading the analysis settings out of the document's own store.
//!
//! Not the settings file — these live inside the document, under a path, in a
//! store that holds text and nothing else. Three sections, thirty-nine keys, and
//! every one of them read as a string and then converted into whatever the
//! settings record wants.
//!
//! Two consequences follow from that and are worth stating plainly. The store
//! carries no types, so what a setting *is* lives only in this routine — a
//! document written by a later version and read by an earlier one is read with
//! the earlier one's idea of every type. And every conversion is given a value to
//! fall back on, so a key that is missing, empty or nonsense is never an error:
//! it is silently whatever the fallback says.

/// A section of the store.
///
/// Implements Ghidra function `FUN_014ac700` at `0x014AC700`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Section {
    /// The path it sits under.
    pub path: &'static str,
    /// The keys read from it, in the order they are read.
    pub keys: &'static [&'static str],
}

/// Every section, and every key in it.
///
/// Implements Ghidra function `FUN_014ac700` at `0x014AC700`.
pub const SECTIONS: [Section; 3] = [
    Section {
        path: "/storage/config",
        keys: &[
            "lvon",
            "lvmv",
            "lvmc",
            "lvsc",
            "lvaa",
            "itww",
            "nlsolver",
            "mospwllevel",
            "acview",
            "acnetworkszyhview",
            "acnetworkreflectionview",
            "acnetworktransmissionview",
            "noiseview",
            "fourierview",
            "phasecorrection",
            "fourierthdoutput",
            "fourierspeoutput",
            "fourierthdinitcond",
            "fourierspeinitcond",
            "aisettings",
            "jsappsettings",
            "marginreferencephase",
        ],
    },
    Section {
        path: "/storage/config/acmultisine",
        keys: &[
            "fstart", "fstop", "ampl", "stime", "points", "cycles", "swmode", "wfunc", "icond",
            "repli", "showtr", "view",
        ],
    },
    Section {
        path: "/storage/config/hb",
        keys: &["basefreq", "numharmonics", "output", "options", "format"],
    },
];

/// Implements part of Ghidra function `FUN_014ac700` at `0x014AC700`.
///
/// Every key read, wherever it comes from.
#[must_use]
pub fn all_keys() -> Vec<&'static str> {
    SECTIONS
        .iter()
        .flat_map(|section| section.keys.iter().copied())
        .collect()
}

/// Implements part of Ghidra function `FUN_014ac700` at `0x014AC700`.
///
/// Which section a key comes from.
#[must_use]
pub fn section_of(key: &str) -> Option<&'static str> {
    SECTIONS
        .iter()
        .find(|section| section.keys.contains(&key))
        .map(|section| section.path)
}

/// Implements part of Ghidra function `FUN_014ac700` at `0x014AC700`.
///
/// Whether one section sits beneath another.
#[must_use]
pub fn sits_beneath(section: &str, other: &str) -> bool {
    section != other && section.starts_with(other) && section[other.len()..].starts_with('/')
}

/// The routines that turn a stored text into a value.
///
/// Part of Ghidra function `FUN_014ac700` at `0x014AC700`.
///
/// Two of them, and both take the value to fall back on as an argument — so
/// nothing in the reading of these settings can fail. A key that is absent and a
/// key holding nonsense are the same thing to this routine, and neither is
/// reported.
pub const CONVERTERS: [u32; 2] = [0x0043_FC50, 0x00B8_F2F0];

/// Implements part of Ghidra function `FUN_014ac700` at `0x014AC700`.
///
/// Whether reading a setting can fail.
#[must_use]
pub const fn reading_can_fail() -> bool {
    false
}

/// The keys written as short codes rather than as words.
///
/// Part of Ghidra function `FUN_014ac700` at `0x014AC700`.
///
/// Six of them, all in the first section and all four letters long, sitting
/// beside keys like `acnetworktransmissionview` that spell everything out. Five
/// of the six begin with the same two letters and the sixth does not, so even the
/// short ones are not one scheme.
pub const SHORT_CODES: [&str; 6] = ["lvon", "lvmv", "lvmc", "lvsc", "lvaa", "itww"];

/// Implements part of Ghidra function `FUN_014ac700` at `0x014AC700`.
///
/// The short codes sharing a prefix with each other.
#[must_use]
pub fn codes_sharing_a_prefix() -> Vec<&'static str> {
    SHORT_CODES
        .iter()
        .filter(|code| code.starts_with("lv"))
        .copied()
        .collect()
}

/// The longest key of all.
///
/// Part of Ghidra function `FUN_014ac700` at `0x014AC700`.
pub const LONGEST_KEY: &str = "acnetworktransmissionview";

#[cfg(test)]
#[path = "document_settings_tests.rs"]
mod document_settings_tests;
