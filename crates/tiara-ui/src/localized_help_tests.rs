use std::path::{Path, PathBuf};

use super::resolve_localized_help_file_with;

#[test]
fn existing_language_candidate_is_selected_before_extension() {
    let path = Path::new("help/archive/TINA.CHM");
    let resolved = resolve_localized_help_file_with(path, "de", |candidate| {
        candidate == Path::new("help/archive/TINA_de.CHM")
    });

    assert_eq!(resolved, PathBuf::from("help/archive/TINA_de.CHM"));
}

#[test]
fn missing_language_candidate_falls_back_to_original_path() {
    let path = Path::new("help/filterhelp.chm");

    assert_eq!(
        resolve_localized_help_file_with(path, "hu", |_| false),
        path
    );
}

#[test]
fn extensionless_help_path_appends_language_marker() {
    let path = Path::new("help/manual");
    let resolved = resolve_localized_help_file_with(path, "fr", |candidate| {
        candidate == Path::new("help/manual_fr")
    });

    assert_eq!(resolved, PathBuf::from("help/manual_fr"));
}
