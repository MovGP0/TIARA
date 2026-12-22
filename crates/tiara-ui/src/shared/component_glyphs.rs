//! The port's own drawings of the component bar's buttons.
//!
//! TIARA SVG defaults are packaged with the application. Valid editable SVG
//! files override them one at a time. Unknown components keep their text;
//! bitmap icons are never loaded.
//!
//! A file is named for the registry entry it belongs to, which is what the
//! bar already knows a button by:
//!
//! ```text
//!   glyph/components/id_component_resistor.svg
//!   glyph/components/id_component_voltage_source.svg
//! ```
//!
//! The original drawings and their source are in `glyph/components` and
//! `analysis/Generate-ComponentGlyphs.py` (see `TIARA-cty14gz`). Filename
//! characters outside ASCII letters, digits, spaces, `-`, `_`, and `.` are
//! percent-encoded: `EEPROM/ROM` uses `EEPROM%2FROM.svg`.

use std::sync::OnceLock;

use iced::widget::svg;

use super::{icon_catalog, vector_icons};

/// And the folder inside that for the component bar's own.
const COMPONENTS: &str = "components";

/// The drawings found on this machine, by the registry id they belong to.
#[derive(Debug, Default)]
pub struct ComponentGlyphs {
    by_id: vector_icons::Drawings,
}

impl ComponentGlyphs {
    /// The drawings, read once and kept.
    ///
    /// Missing or invalid overrides keep the packaged SVG defaults.
    #[must_use]
    pub fn shared() -> &'static Self {
        static FOUND: OnceLock<ComponentGlyphs> = OnceLock::new();
        FOUND.get_or_init(|| Self {
            by_id: vector_icons::installed(COMPONENTS, icon_catalog::COMPONENTS),
        })
    }

    /// The drawings in a folder.
    #[cfg(test)]
    #[must_use]
    pub fn load(directory: &std::path::Path) -> Self {
        Self {
            by_id: vector_icons::load(directory),
        }
    }

    /// The drawing for a registry entry, where there is one.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<svg::Handle> {
        // Keep existing custom glyph names working; encode only for lookup
        // when the exact registry ID has no file of its own.
        self.by_id
            .get(id)
            .or_else(|| self.by_id.get(&file_stem(id)))
            .cloned()
    }

    /// How many there are.
    #[must_use]
    pub fn count(&self) -> usize {
        self.by_id.len()
    }
}

/// Encode registry IDs that cannot be used as one portable filename.
fn file_stem(id: &str) -> String {
    use std::fmt::Write;

    let mut encoded = String::with_capacity(id.len());
    for byte in id.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b' ') {
            encoded.push(char::from(byte));
        } else {
            // Writing into a String cannot fail.
            let _ = write!(encoded, "%{byte:02X}");
        }
    }
    encoded
}

#[cfg(test)]
#[path = "component_glyphs_tests.rs"]
mod component_glyphs_tests;
