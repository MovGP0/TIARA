use super::{Folders, Request};
use serde_json::json;
use std::path::Path;

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn lists_only_application_folders_without_creating_them() -> TestResult {
    let dir = tempfile::tempdir()?;
    let settings = dir.path().join("Private settings");
    let shared = dir.path().join("Shared");
    let folders = Folders::new(&settings.join("editor.json"), Some(&shared), dir.path());
    assert_eq!(
        serde_json::to_value(&folders)?,
        json!({
            "settings": settings,
            "privateCatalog": settings.join("Catalog"),
            "sharedCatalog": shared,
            "temporary": dir.path(),
        })
    );
    let request = serde_json::from_value(json!({"folder":"privateCatalog","action":"open"}))?;
    assert!(
        folders
            .perform(request, |_| unreachable!(), |_| unreachable!())
            .is_err()
    );
    assert!(!settings.exists());
    assert!(!shared.exists());
    Ok(())
}

#[test]
fn copies_exact_unicode_and_opens_only_the_chosen_folder() -> TestResult {
    let dir = tempfile::tempdir()?;
    let shared = dir.path().join("Éléments Δ");
    std::fs::create_dir(&shared)?;
    let folders = Folders::new(&dir.path().join("editor.json"), Some(&shared), dir.path());
    let mut copied = String::new();
    let mut opened = None;
    for action in ["copy", "open"] {
        let request = serde_json::from_value(json!({"folder":"sharedCatalog","action":action}))?;
        folders.perform(
            request,
            |value| {
                value.clone_into(&mut copied);
                Ok(())
            },
            |path| {
                opened = Some(path.to_owned());
                Ok(())
            },
        )?;
    }
    assert_eq!(copied, shared.to_string_lossy());
    assert_eq!(opened.as_ref(), Some(&shared));
    Ok(())
}

#[test]
fn absent_catalog_is_blank_and_cannot_trigger_folder_actions() -> TestResult {
    for installation in [None, Some(Path::new(""))] {
        let folders = Folders::new(
            Path::new("editor.json"),
            installation,
            &std::env::temp_dir(),
        );
        assert_eq!(folders.shared_catalog, "");
        assert_eq!(Path::new(&folders.settings), std::env::current_dir()?);
        for action in ["copy", "open"] {
            let request =
                serde_json::from_value(json!({"folder":"sharedCatalog","action":action}))?;
            folders.perform(request, |_| unreachable!(), |_| unreachable!())?;
        }
    }
    Ok(())
}

#[test]
fn rejects_path_substitution_and_unrecognized_actions() {
    for request in [
        json!({"folder":"settings","action":"open","path":"somewhere else"}),
        json!({"folder":"PATH","action":"copy"}),
        json!({"folder":"temporary","action":"write"}),
    ] {
        assert!(serde_json::from_value::<Request>(request).is_err());
    }
}
