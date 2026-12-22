//! Shared locations for TIARA's editable settings and migrated user files.

use std::path::{Path, PathBuf};

/// Overrides the shared editor settings path.
pub const SETTINGS_VARIABLE: &str = "TIARA_SETTINGS";
/// The default editor settings file name.
pub const SETTINGS_FILE: &str = "editor-settings.json";

#[must_use]
pub fn settings_path() -> PathBuf {
    if let Some(named) = std::env::var_os(SETTINGS_VARIABLE) {
        return PathBuf::from(named);
    }
    let base = std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
        .or_else(|| std::env::var_os("HOME"))
        .map_or_else(PathBuf::new, PathBuf::from);
    base.join("TIARA").join(SETTINGS_FILE)
}

#[must_use]
pub fn user_data_directory() -> PathBuf {
    settings_path()
        .parent()
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
}

#[must_use]
pub fn catalogue_directory(data_directory: &Path) -> PathBuf {
    data_directory.join("Catalog")
}

pub const MIGRATED_SPICE_FOLDER: &str = "SPICELIB";
