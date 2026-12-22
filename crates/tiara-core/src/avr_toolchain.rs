//! Finding the AVR toolchain and building the commands that drive it.
//!
//! Where the compiler lives, which device-family pack describes the part, and
//! what the compiler, the linker and the object copier are told. It is all
//! built out of paths joined end to end, and every one of the four checks along
//! the way can refuse.
//!
//! The part of it worth reading twice is how the family is chosen. The name of
//! the part is searched for two words, and the two searches are not exclusive of
//! one another — both run, and the second overwrites what the first found. So a
//! part whose name held both would be built against the second pack whatever it
//! really was, and nothing would say so.

/// Where the tools sit under the installation.
///
/// Part of Ghidra function `FUN_0108e410` at `0x0108E410`.
pub const TOOLCHAIN_PATH: &str = "toolchain\\avr8\\avr8-gnu-toolchain\\bin";

/// The four tools that are looked for.
///
/// Part of Ghidra function `FUN_0108e410` at `0x0108E410`.
///
/// All four have to be there. The check is one message for all of them, so a
/// missing tool is reported as a bad installation rather than as a missing tool.
pub const TOOLS: [&str; 4] = [
    "avr-gcc.exe",
    "avr-objcopy.exe",
    "avr-objdump.exe",
    "avr-size.exe",
];

/// Where the device-family packs sit.
///
/// Part of Ghidra function `FUN_0108e410` at `0x0108E410`.
pub const PACKS_PATH: &str = "Packs\\atmel";

/// The two families of part that can be built for.
///
/// Implements Ghidra function `FUN_0108e410` at `0x0108E410`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    /// The small parts.
    Tiny,
    /// The larger ones.
    Mega,
}

/// The word looked for in the part name, and the pack it chooses.
///
/// Part of Ghidra function `FUN_0108e410` at `0x0108E410`.
///
/// The word is looked for **anywhere** in the name, not at the front — which is
/// what lets a part called `atmega328p` be recognised at all, since the word
/// sits three characters in.
pub const FAMILY_PACKS: [(Family, &str, &str); 2] = [
    (Family::Tiny, "tiny", "ATtiny_DFP\\"),
    (Family::Mega, "mega", "ATmega_DFP\\"),
];

/// The names that are replaced before the family is looked for.
///
/// Part of Ghidra function `FUN_0108e410` at `0x0108E410`.
///
/// Two, tested one after the other rather than looked up together, and the
/// second test runs on whatever the first left behind. One of them is not a part
/// at all but the name of a board, so the board is turned into the part it
/// carries before anything else happens.
pub const PART_ALIASES: [(&str, &str); 2] =
    [("wifi", "atmega328p"), ("atmega328p_32", "atmega328p")];

/// Implements part of Ghidra function `FUN_0108e410` at `0x0108E410`.
///
/// What a part name is turned into before the family is chosen.
#[must_use]
pub fn settle_part(name: &str) -> String {
    let mut settled = name.to_owned();
    for (from, to) in PART_ALIASES {
        if settled == from {
            to.clone_into(&mut settled);
        }
    }
    settled
}

/// Implements Ghidra function `FUN_0108e410` at `0x0108E410`.
///
/// Which pack a part name chooses.
///
/// Both words are searched for and neither search stops the other, so a name
/// holding both is answered with the second. That is the recovered behaviour and
/// not a tidy reading of it: the second assignment simply overwrites the first,
/// and nothing compares them or complains.
#[must_use]
pub fn pack_for(part: &str) -> Option<&'static str> {
    let mut chosen = None;
    for (_, word, pack) in FAMILY_PACKS {
        if part.contains(word) {
            chosen = Some(pack);
        }
    }
    chosen
}

/// Implements part of Ghidra function `FUN_0108e410` at `0x0108E410`.
///
/// Whether a part name holds both words, so that the order of the tests decides
/// which pack it gets.
#[must_use]
pub fn both_words_match(part: &str) -> bool {
    FAMILY_PACKS
        .iter()
        .filter(|(_, word, _)| part.contains(word))
        .count()
        > 1
}

/// What is said when neither word is found.
///
/// Part of Ghidra function `FUN_0108e410` at `0x0108E410`.
///
/// A sentence with no subject. It names what is supported and leaves the reader
/// to work out that what they asked for is not.
pub const UNSUPPORTED_FAMILY: &str = "Tiny or Mega supported";

/// The four refusals about the installation.
///
/// Part of Ghidra function `FUN_0108e410` at `0x0108E410`.
///
/// Two of them are the same sentence raised from two different places, and the
/// other two say the same thing with a word in brackets to tell them apart. So
/// four checks produce three distinct messages, and one of those three cannot
/// say which of its two checks failed.
pub const PATH_REFUSALS: [&str; 4] = [
    "Invalid Atmel Studio path",
    "Invalid Atmel Studio path",
    "Invalid Atmel Studio path (include)",
    "Invalid Atmel Studio path (general path)",
];

/// What is said when the pack folder is missing.
///
/// Part of Ghidra function `FUN_0108e410` at `0x0108E410`.
///
/// One message per family, each naming its family in brackets — so these two are
/// told apart where the installation checks are not.
pub const MISSING_PACK: [(Family, &str); 2] = [
    (Family::Tiny, "DFP directory not found (tiny)"),
    (Family::Mega, "DFP directory not found (mega)"),
];

/// Implements part of Ghidra function `FUN_0108e410` at `0x0108E410`.
///
/// The refusals that cannot say which check produced them.
#[must_use]
pub fn ambiguous_refusals() -> Vec<&'static str> {
    let mut found: Vec<&'static str> = PATH_REFUSALS
        .iter()
        .filter(|message| {
            PATH_REFUSALS
                .iter()
                .filter(|other| other == message)
                .count()
                > 1
        })
        .copied()
        .collect();
    found.sort_unstable();
    found.dedup();
    found
}

/// What is offered when there is no path set at all.
///
/// Part of Ghidra function `FUN_0108e410` at `0x0108E410`.
///
/// The only one of the messages that says what to do about it, and it names the
/// place in the menus rather than leaving the reader to find it.
pub const NO_PATH_SET: &str = "Configure Atmel Studio path in Analysis/Options/Advanced";

/// What the compiler is told first.
///
/// Part of Ghidra function `FUN_0108e410` at `0x0108E410`.
///
/// The debug define is given whether or not anything is being debugged.
pub const COMPILE_PREFIX: &str = "-x c -funsigned-char -funsigned-bitfields -DDEBUG ";

/// What it is told after the includes.
///
/// Part of Ghidra function `FUN_0108e410` at `0x0108E410`.
pub const COMPILE_SUFFIX: &str = "-c -std=gnu99 -MD -MP -MF ";

/// The folder everything is written into.
///
/// Part of Ghidra function `FUN_0108e410` at `0x0108E410`.
///
/// Named outright, with a backslash, and the same folder the other toolchain
/// builder in this program uses — so two unrelated build paths agree on a
/// hard-coded name that neither of them can be told to change.
pub const OUTPUT_FOLDER: &str = "Debug\\";

/// What the linker is told to write its map to.
///
/// Part of Ghidra function `FUN_0108e410` at `0x0108E410`.
pub const MAP_FLAG: &str = "-Wl,-Map=\"";

/// The endings of the three files a build leaves.
///
/// Part of Ghidra function `FUN_0108e410` at `0x0108E410`.
pub const OUTPUT_SUFFIXES: [&str; 3] = [".elf", ".map", ".hex"];

/// Where the include folder sits under a pack.
///
/// Part of Ghidra function `FUN_0108e410` at `0x0108E410`.
pub const PACK_INCLUDE: &str = "\\include";

/// Where the part description sits under it.
///
/// Part of Ghidra function `FUN_0108e410` at `0x0108E410`.
pub const PACK_DEVICE: &str = "\\gcc\\dev\\";

#[cfg(test)]
#[path = "avr_toolchain_tests.rs"]
mod avr_toolchain_tests;
