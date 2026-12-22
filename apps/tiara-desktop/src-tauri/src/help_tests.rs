use super::*;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_FOLDER: AtomicU64 = AtomicU64::new(1);

struct HelpFolder(PathBuf);

impl HelpFolder {
    fn new() -> Self {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../.temp")
            .join(format!(
                "help-files-{}-{}",
                std::process::id(),
                NEXT_FOLDER.fetch_add(1, Ordering::Relaxed)
            ));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn add(&self, name: &str) -> PathBuf {
        let path = self.0.join(name);
        std::fs::write(&path, []).unwrap();
        path
    }
}

impl Drop for HelpFolder {
    fn drop(&mut self) {
        if let Ok(files) = std::fs::read_dir(&self.0) {
            for file in files.flatten() {
                let _ = std::fs::remove_file(file.path());
            }
        }
        let _ = std::fs::remove_dir(&self.0);
    }
}

#[test]
fn every_menu_language_has_localized_help_and_keeps_english_availability() {
    let folder = HelpFolder::new();
    let english = folder.add("TINA_en.chm");
    assert_eq!(
        LANGUAGES.len(),
        tiara_core::editor_settings::LANGUAGES.len()
    );
    for (_, language) in tiara_core::editor_settings::LANGUAGES {
        let (_, suffix) = LANGUAGES
            .iter()
            .find(|(name, _)| *name == language)
            .unwrap();
        assert!(in_folder(&folder.0, language).is_some());
        let local = folder.add(&format!("TINA_{suffix}.CHM"));
        if language != "English" {
            assert_eq!(
                in_folder(&folder.0, language)
                    .unwrap()
                    .canonicalize()
                    .unwrap(),
                local.canonicalize().unwrap()
            );
        }
        assert_eq!(in_folder(&folder.0, "English"), Some(english.clone()));
    }
}

#[test]
fn missing_and_unknown_languages_fall_back_to_english_then_plain_help() {
    let folder = HelpFolder::new();
    let plain = folder.add("TINA.CHM");
    for language in ["French", "unknown"] {
        assert_eq!(in_folder(&folder.0, language), Some(plain.clone()));
    }
    let english = folder.add("TINA_en.chm");
    assert_eq!(in_folder(&folder.0, "French"), Some(english.clone()));
    let french = folder.add("TINA_fr.chm");
    assert_eq!(in_folder(&folder.0, "French"), Some(french));
    assert_eq!(in_folder(&folder.0, "unknown"), Some(english));
}

#[test]
fn localized_only_folder_is_not_discovered_for_any_language() {
    let folder = HelpFolder::new();
    folder.add("TINA_fr.chm");
    for (_, language) in tiara_core::editor_settings::LANGUAGES {
        assert_eq!(in_folder(&folder.0, language), None);
    }
}

#[test]
fn failed_preference_write_still_selects_live_localized_help_and_separate_viewer_arguments() {
    let folder = HelpFolder::new();
    let english = folder.add("TINA_en.chm");
    let french = folder.add("TINA_fr.chm");
    let mut preferences =
        crate::editor_preferences::EditorPreferences::read(&english.join("settings.json"));
    preferences.select_language("mnLanguage.fr").unwrap();
    let selected = in_folder(&folder.0, preferences.language()).unwrap();
    assert_eq!(selected, french);
    for context in [None, Some(0x0468), Some(1013), Some(1086)] {
        let command = viewer_command(&selected, context);
        assert_eq!(command.get_program(), "hh.exe");
        let mut expected = Vec::<std::ffi::OsString>::new();
        if let Some(context) = context {
            expected.extend(["-mapid".into(), context.to_string().into()]);
        }
        expected.push(selected.clone().into_os_string());
        assert_eq!(command.get_args().collect::<Vec<_>>(), expected);
    }
    assert_eq!(std::fs::read(english).unwrap(), Vec::<u8>::new());
}
