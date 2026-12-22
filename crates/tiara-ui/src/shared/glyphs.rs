//! TIARA-owned command vectors shared by toolbars and menus.
//! Edit glyph/commands/*.svg and restart to override packaged defaults.

use std::collections::HashMap;
use std::sync::OnceLock;

use iced::widget::svg;
use serde::Deserialize;

use super::{icon_catalog, vector_icons};

const LABEL_GLYPHS: [(&str, &str); 39] = [
    ("new", "new"),
    ("add", "new"),
    ("open", "open"),
    ("load", "open"),
    ("save", "save"),
    ("save as", "save-as"),
    ("save all", "save-all"),
    ("close", "close"),
    ("exit", "close"),
    ("cancel", "close"),
    ("copy", "copy"),
    ("paste", "paste"),
    ("cut", "cut"),
    ("undo", "undo"),
    ("redo", "redo"),
    ("delete", "delete"),
    ("remove", "delete"),
    ("erase", "delete"),
    ("run", "run"),
    ("start", "run"),
    ("execute", "run"),
    ("stop", "stop"),
    ("print", "print"),
    ("help", "help"),
    ("about", "info"),
    ("options", "settings"),
    ("settings", "settings"),
    ("properties", "settings"),
    ("setup", "settings"),
    ("zoom", "zoom"),
    ("zoom in", "zoom-in"),
    ("zoom out", "zoom-out"),
    ("refresh", "refresh"),
    ("reload", "refresh"),
    ("ok", "check"),
    ("apply", "check"),
    ("import", "import"),
    ("export", "export"),
    ("select all", "select-all"),
];

#[derive(Debug, Default, Deserialize)]
struct Manifest {
    controls: HashMap<String, String>,
}

#[derive(Debug)]
pub struct Glyphs {
    drawings: vector_icons::Drawings,
    controls: HashMap<String, String>,
}

impl Glyphs {
    #[must_use]
    pub fn shared() -> &'static Self {
        static GLYPHS: OnceLock<Glyphs> = OnceLock::new();
        GLYPHS.get_or_init(|| Self {
            drawings: vector_icons::installed("commands", icon_catalog::COMMANDS),
            controls: serde_json::from_str::<Manifest>(include_str!(
                "../../../../glyph/commands/manifest.json"
            ))
            .unwrap_or_default()
            .controls,
        })
    }

    /// A stable command key, shared across equivalent menu and toolbar routes.
    #[must_use]
    pub fn get(&self, control: &str) -> Option<svg::Handle> {
        self.named(self.controls.get(control)?)
    }

    #[must_use]
    pub fn named(&self, name: &str) -> Option<svg::Handle> {
        self.drawings.get(name).cloned()
    }

    /// Common labels used by the shared secondary-window toolbar/menu builder.
    #[must_use]
    pub fn for_label(&self, label: &str) -> Option<svg::Handle> {
        let label = label.trim().trim_end_matches("...").to_ascii_lowercase();
        let key = LABEL_GLYPHS
            .iter()
            .find_map(|(candidate, key)| (*candidate == label).then_some(*key))?;
        self.named(key)
    }
}

#[cfg(test)]
#[path = "glyphs_tests.rs"]
mod glyphs_tests;
