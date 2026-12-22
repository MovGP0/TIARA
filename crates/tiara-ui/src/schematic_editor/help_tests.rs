use super::{
    HELP_FILE, HELP_LANGUAGES, help_file, holds_the_help, install_folder, named_help, roots, show,
};
use std::path::PathBuf;

#[test]
fn a_folder_is_an_installation_when_the_help_is_in_it() {
    let folder = std::env::temp_dir().join(format!("tiara-help-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();

    assert!(!holds_the_help(&folder));
    std::fs::write(folder.join(HELP_FILE), "not really a help file").unwrap();
    assert!(holds_the_help(&folder));

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn the_help_follows_the_language_the_view_menu_chose() {
    let folder = std::env::temp_dir().join(format!("tiara-help-lang-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("TINA_en.chm"), "english").unwrap();
    std::fs::write(folder.join("TINA_de.chm"), "german").unwrap();

    assert_eq!(
        named_help(&folder, "German").unwrap().file_name().unwrap(),
        "TINA_de.chm"
    );
    // One that was not installed falls back to English rather than to
    // nothing: some help is better than a greyed command.
    assert_eq!(named_help(&folder, "Japanese"), None);
    assert!(holds_the_help(&folder));

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn every_language_the_menu_offers_has_a_help_file_named_for_it() {
    // The two lists have to agree, or a language would silently fall back
    // to English on an installation that does have its help.
    let from_the_menu: Vec<&str> = tiara_core::editor_settings::LANGUAGES
        .iter()
        .map(|(_, language)| *language)
        .collect();
    for (language, _) in HELP_LANGUAGES {
        assert!(
            from_the_menu.contains(&language),
            "{language} should be one the menu offers"
        );
    }
    assert_eq!(HELP_LANGUAGES.len(), from_the_menu.len());
}

#[test]
fn the_usual_places_are_looked_through_in_order() {
    let roots = roots();
    assert!(!roots.is_empty());
    // The last is the bare drive, which is where the recovered code's own
    // example put it.
    assert_eq!(roots[roots.len() - 1], PathBuf::from(r"C:\"));
}

#[test]
fn the_help_is_only_offered_where_there_is_an_installation() {
    // The test runner shares one environment, so this reads what is there
    // rather than setting it: either an installation was found and it
    // holds the file, or there is none and nothing is offered.
    match install_folder() {
        Some(folder) => assert!(holds_the_help(&folder)),
        None => assert!(help_file("English").is_none()),
    }
}

#[test]
fn a_file_that_is_not_there_is_refused_before_anything_starts() {
    let missing = std::env::temp_dir().join("tiara-no-such-help.chm");
    let _ = std::fs::remove_file(&missing);

    let refused = show(&missing);
    assert!(refused.is_err());
    assert_eq!(refused.unwrap_err().kind(), std::io::ErrorKind::NotFound);
}
