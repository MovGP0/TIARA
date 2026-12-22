//! Reading the `action` elements of a document into three flags.
//!
//! The document is asked for every element called `action` and each one is
//! looked at for a `mode`. Three particular modes each raise a flag, and the
//! flags are the whole of what comes back — so what is learned is that some
//! action has a mode, never which action had it.

/// How many flags one document is read into.
///
/// Part of Ghidra function `FUN_012f2450` at `0x012F2450`.
pub const MODE_FLAG_COUNT: usize = 3;

/// How large the record holding them is.
///
/// Part of Ghidra function `FUN_012f2450` at `0x012F2450`.
///
/// Thirty-two bytes for three flags. The other twenty-nine are never written
/// here, so whatever a caller reads from them is whatever the allocation left
/// there.
pub const MODE_RECORD_SIZE: usize = 0x20;

/// The three mode names, in the order they are tested.
///
/// Part of Ghidra function `FUN_012f2450` at `0x012F2450`.
///
/// The names themselves are constants Ghidra did not type and did not survive,
/// so they come from the caller. What is recovered is that there are exactly
/// three, that each raises its own flag, and that they are compared without
/// regard to case.
#[derive(Debug, Clone, Copy)]
pub struct ModeNames<'a>(pub [&'a str; MODE_FLAG_COUNT]);

/// One `action` element as the reader sees it.
///
/// Part of Ghidra function `FUN_012f2450` at `0x012F2450`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionElement {
    /// The element's `mode` attribute.
    pub mode: String,
    /// The element's `action` attribute.
    ///
    /// Read out of the document on every turn of the loop and then never
    /// looked at. It is carried here rather than dropped because reading it is
    /// something the original does, and a reader that stopped doing so would
    /// behave differently against a document where fetching an attribute is
    /// not free.
    pub action: String,
}

/// A document that can be asked for its `action` elements.
///
/// Part of Ghidra function `FUN_012f2450` at `0x012F2450`.
pub trait ActionDocument {
    /// Every element called `action`, in document order.
    fn action_elements(&self) -> Vec<ActionElement>;
}

/// Implements part of Ghidra function `FUN_012f2450` at `0x012F2450`.
///
/// Whether two mode names are the same.
///
/// The comparison ignores case, so a document written with `Read` and one
/// written with `read` are read alike. The recovered code reaches this through
/// two shortcuts first — the same string twice is equal without looking, and a
/// missing one is unequal to anything, including another missing one.
#[must_use]
pub const fn mode_matches(mode: &str, name: &str) -> bool {
    mode.eq_ignore_ascii_case(name)
}

/// Implements Ghidra function `FUN_012f2450` at `0x012F2450`.
///
/// Reads a document's `action` elements into three flags.
///
/// Every element is looked at and every flag it matches is raised; nothing
/// ever lowers one. So the answer says whether the document contains an action
/// of each mode anywhere at all, and one element can raise more than one flag
/// if the caller has given two of the names the same spelling.
///
/// The `action` attribute is fetched for every element and then never used,
/// which is why the flags cannot say which action was found — only that one
/// was.
#[must_use]
pub fn read_action_modes<Document: ActionDocument>(
    document: &Document,
    names: &ModeNames<'_>,
) -> [bool; MODE_FLAG_COUNT] {
    let mut flags = [false; MODE_FLAG_COUNT];
    for element in document.action_elements() {
        for (flag, name) in flags.iter_mut().zip(names.0) {
            if mode_matches(&element.mode, name) {
                *flag = true;
            }
        }
    }
    flags
}

#[cfg(test)]
#[path = "action_modes_tests.rs"]
mod action_modes_tests;
