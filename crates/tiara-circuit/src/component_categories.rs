//! Settling what category a component belongs to.
//!
//! A category is a name in brackets, and the whole of this is deciding whether
//! a given one is a name the program knows. Anything it does not know becomes
//! the internal category, which is what keeps an unrecognised component out of
//! the parts of the interface that are arranged by category.
//!
//! What counts as known depends on whether a component library has been
//! loaded. With one, the library is asked. Without one, a list compiled into
//! the program stands in for it — so the same category can be accepted or
//! rejected depending only on whether anything has been loaded yet.

/// What an unrecognised category becomes.
///
/// Part of Ghidra function `FUN_01715000` at `0x01715000`.
pub const INTERNAL_CATEGORY: &str = "[Internal]";

/// The one category that is kept whatever the library says.
///
/// Part of Ghidra function `FUN_01715000` at `0x01715000`.
///
/// Tested separately, after the library has already said it does not know it,
/// so it is allowed through on its own account. A replacement macro is not a
/// kind of part and no library would list it.
pub const ALWAYS_ALLOWED_CATEGORY: &str = "[TIReplMacro]";

/// The categories compiled into the program.
///
/// Part of Ghidra function `FUN_01715000` at `0x01715000`.
///
/// These stand in for a library when none has been loaded. Two further names
/// are tested that did not survive as typed strings — see
/// [`UNRECOVERED_CATEGORIES`] — so the list is two short of what the program
/// actually accepts.
///
/// [`INTERNAL_CATEGORY`] is itself among them, which is what keeps a component
/// already marked internal from being marked again.
pub const KNOWN_CATEGORIES: [&str; 38] = [
    "[OpAmp]",
    "[Connector]",
    "[DiodeArrays]",
    "[InstAmp]",
    "[Comparator]",
    "[Ref]",
    "[Buffer]",
    "[Misc]",
    "[OptoCoupler]",
    "[VoltageReg]",
    "[NPN]",
    "[PNP]",
    "[NDarlington]",
    "[PDarlington]",
    "[NMOS]",
    "[PMOS]",
    "[NJF]",
    "[PJF]",
    "[IGBT]",
    "[Thyristor]",
    "[VacuumTubes]",
    "[CRYSTAL]",
    "[CurrShuntMon]",
    "[DiffAmp]",
    "[FullDiffAmp]",
    "[SMPS]",
    "[Internal]",
    "[Timers]",
    "[ResistorNetworks]",
    "[Interface]",
    "[Transformers]",
    "[ADConverters]",
    "[VGAmp]",
    "[AnSwitch]",
    "[AnMux]",
    "[GAN]",
    "[GAAS]",
    "[TIReplMacro]",
];

/// How many further categories are tested but did not survive.
///
/// Part of Ghidra function `FUN_01715000` at `0x01715000`.
pub const UNRECOVERED_CATEGORIES: usize = 2;

/// What a library can be asked about a category.
///
/// Part of Ghidra function `FUN_01715000` at `0x01715000`.
pub trait CategoryLibrary {
    /// Whether anything has been loaded at all.
    fn is_loaded(&mut self) -> bool;

    /// Whether the library knows one category.
    fn knows(&mut self, category: &str) -> bool;
}

/// Implements Ghidra function `FUN_01715000` at `0x01715000`.
///
/// Settles what category a component belongs to.
///
/// A category the program knows is kept as it is. Anything else becomes the
/// internal category — so this never fails and never refuses, it only moves an
/// unknown name somewhere harmless.
///
/// Which route is taken depends on whether a library has been loaded, and the
/// two routes do not agree: the compiled-in list is fixed, while a loaded
/// library may know more categories or fewer. A component sorted before
/// anything was loaded can therefore be sorted differently afterwards.
///
/// The one exception is the replacement-macro category, which is kept even
/// when a loaded library says it does not know it. That test comes after the
/// library has been asked, so it is a reprieve rather than a shortcut — which
/// is also why it does not apply on the compiled-in route, where the name is
/// simply one of the list.
#[must_use]
pub fn settle_category<Library: CategoryLibrary>(library: &mut Library, category: &str) -> String {
    if library.is_loaded() {
        if library.knows(category) || category == ALWAYS_ALLOWED_CATEGORY {
            return category.to_owned();
        }
        return INTERNAL_CATEGORY.to_owned();
    }

    if KNOWN_CATEGORIES.contains(&category) {
        return category.to_owned();
    }
    INTERNAL_CATEGORY.to_owned()
}

#[cfg(test)]
#[path = "component_categories_tests.rs"]
mod component_categories_tests;
