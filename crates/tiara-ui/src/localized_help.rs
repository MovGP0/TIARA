//! Language-specific application help-file resolution.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// Implements Ghidra function `FUN_01b1def0` at `0x01B1DEF0`.
///
/// Inserts an underscore and the current language marker before the explicit
/// help path's extension. The localized candidate is returned only when it
/// exists. A missing candidate or a path without a file name silently falls
/// back to the original path.
#[must_use]
pub fn resolve_localized_help_file(path: &Path, language: &str) -> PathBuf {
    resolve_localized_help_file_with(path, language, Path::exists)
}

fn resolve_localized_help_file_with(
    path: &Path,
    language: &str,
    exists: impl FnOnce(&Path) -> bool,
) -> PathBuf {
    let Some(stem) = path.file_stem() else {
        return path.to_path_buf();
    };
    let mut file_name = OsString::from(stem);
    file_name.push("_");
    file_name.push(language);
    if let Some(extension) = path.extension() {
        file_name.push(".");
        file_name.push(extension);
    }
    let candidate = path.with_file_name(file_name);
    if exists(&candidate) {
        candidate
    } else {
        path.to_path_buf()
    }
}

#[cfg(test)]
#[path = "localized_help_tests.rs"]
mod localized_help_tests;
