//! Binding the platform's theming library at run time.
//!
//! None of it is linked: the library is opened by name and every entry point
//! looked up one at a time, which is what a program has to do to run on a
//! version of the platform that has no theming at all. The consequence is
//! that whether any given part of it is available is not known until it is
//! asked for.

/// The library the theming entry points come from.
///
/// Part of Ghidra function `FUN_0061a6f0` at `0x0061A6F0`.
pub const THEME_LIBRARY: &str = "uxtheme.dll";

/// Every entry point bound, in the order they are asked for.
///
/// Part of Ghidra function `FUN_0061a6f0` at `0x0061A6F0`.
///
/// Forty-seven of them, each into a slot of its own. The order is worth keeping
/// because it is the order the original asks in, and the first two — opening
/// and closing a theme — are what everything else needs first.
pub const THEME_ENTRY_POINTS: [&str; 47] = [
    "OpenThemeData",
    "CloseThemeData",
    "DrawThemeBackground",
    "DrawThemeText",
    "GetThemeBackgroundContentRect",
    "GetThemeBackgroundExtent",
    "GetThemePartSize",
    "GetThemeTextExtent",
    "GetThemeTextMetrics",
    "GetThemeBackgroundRegion",
    "HitTestThemeBackground",
    "DrawThemeEdge",
    "DrawThemeIcon",
    "IsThemePartDefined",
    "IsThemeBackgroundPartiallyTransparent",
    "GetThemeColor",
    "GetThemeMetric",
    "GetThemeString",
    "GetThemeBool",
    "GetThemeInt",
    "GetThemeEnumValue",
    "GetThemePosition",
    "GetThemeFont",
    "GetThemeRect",
    "GetThemeMargins",
    "GetThemeIntList",
    "GetThemePropertyOrigin",
    "SetWindowTheme",
    "GetThemeFilename",
    "GetThemeSysColor",
    "GetThemeSysColorBrush",
    "GetThemeSysBool",
    "GetThemeSysSize",
    "GetThemeSysFont",
    "GetThemeSysString",
    "GetThemeSysInt",
    "IsThemeActive",
    "IsAppThemed",
    "GetWindowTheme",
    "EnableThemeDialogTexture",
    "IsThemeDialogTextureEnabled",
    "GetThemeAppProperties",
    "SetThemeAppProperties",
    "GetCurrentThemeName",
    "GetThemeDocumentationProperty",
    "DrawThemeParentBackground",
    "EnableTheming",
];

/// What is known about the theming library.
///
/// Part of Ghidra function `FUN_0061a6f0` at `0x0061A6F0`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ThemeLibrary {
    loaded: bool,
    calls: usize,
    missing: Vec<&'static str>,
}

impl ThemeLibrary {
    /// A library nothing has yet tried to open.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            loaded: false,
            calls: 0,
            missing: Vec::new(),
        }
    }

    /// Whether the library itself was opened.
    #[must_use]
    pub const fn is_loaded(&self) -> bool {
        self.loaded
    }

    /// How many times anything has asked for it.
    ///
    /// Part of Ghidra function `FUN_0061a6f0` at `0x0061A6F0`.
    ///
    /// Raised on every call, whether or not the library was opened and whether
    /// or not it was already open — so this counts askings and not holders,
    /// and nothing can use it to decide when to let the library go.
    #[must_use]
    pub const fn calls(&self) -> usize {
        self.calls
    }

    /// Which entry points were not there.
    ///
    /// The recovered code does not look: a lookup that fails leaves a null
    /// slot and nothing notices until something calls through it. This keeps
    /// the list so a caller can know, without changing the answer.
    #[must_use]
    pub fn missing(&self) -> &[&'static str] {
        &self.missing
    }
}

/// What opening the library needs of the platform.
///
/// Part of Ghidra function `FUN_0061a6f0` at `0x0061A6F0`.
pub trait ThemeModuleHost {
    /// Opens one library by name.
    fn open(&mut self, library: &str) -> bool;

    /// Finds one entry point in it.
    fn entry_point(&mut self, name: &str) -> bool;
}

/// Implements Ghidra function `FUN_0061a6f0` at `0x0061A6F0`.
///
/// Makes sure the theming library is open, and says whether it is.
///
/// Three things about this are worth knowing.
///
/// The whole of it is guarded by a lock that may not exist. When it does not,
/// nothing happens at all and the answer is no — so the thing that decides
/// whether theming is available is the lock, not the library.
///
/// The library is opened only when it is not already open, and a failed
/// opening leaves it not open, so a failure is retried on every call for as
/// long as the program runs. Nothing remembers having tried.
///
/// Each entry point is looked up without its result being checked, so a
/// library that is present but older than expected binds what it has, leaves
/// the rest null, and still answers yes.
///
/// Returns whether the library is open.
pub fn ensure_theme_library<Host: ThemeModuleHost>(
    library: Option<&mut ThemeLibrary>,
    host: &mut Host,
) -> bool {
    let Some(library) = library else {
        return false;
    };

    library.calls += 1;
    if !library.loaded {
        library.loaded = host.open(THEME_LIBRARY);
        if library.loaded {
            library.missing.clear();
            for name in THEME_ENTRY_POINTS {
                if !host.entry_point(name) {
                    library.missing.push(name);
                }
            }
        }
    }
    library.loaded
}

#[cfg(test)]
#[path = "theme_library_tests.rs"]
mod theme_library_tests;
