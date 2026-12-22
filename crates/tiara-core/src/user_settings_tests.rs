use super::{FILE, UserSettings};
use std::path::PathBuf;

fn a_path(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("tiara-user-settings-{}-{name}", std::process::id()))
}

#[test]
fn settings_kept_nowhere_still_answer() {
    let mut settings = UserSettings::in_memory();
    assert_eq!(settings.get("LT_ImportDir"), None);

    settings.set("LT_ImportDir", r"C:\circuits");
    assert_eq!(settings.get("LT_ImportDir"), Some(r"C:\circuits"));
    assert_eq!(settings.path(), None);
}

#[test]
fn what_was_set_comes_back_the_next_time() {
    let folder = a_path("kept");
    let _ = std::fs::remove_dir_all(&folder);
    let path = folder.join(FILE);

    let mut settings = UserSettings::read(&path);
    settings.set("LT_ImportFileName", "divider.asc");
    assert!(path.exists());

    let again = UserSettings::read(&path);
    assert_eq!(again.get("LT_ImportFileName"), Some("divider.asc"));

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_file_that_is_not_settings_leaves_them_empty() {
    let folder = a_path("bad");
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join(FILE);
    std::fs::write(&path, "not what was written there").unwrap();

    let settings = UserSettings::read(&path);
    assert_eq!(settings.get("anything"), None);

    let _ = std::fs::remove_dir_all(&folder);
}
