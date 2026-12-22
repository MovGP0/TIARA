use super::Services;
use crate::ltspice_import::{ImportError, LtspiceSchematicPort, UserSettings};

fn a_folder(name: &str) -> std::path::PathBuf {
    let folder =
        std::env::temp_dir().join(format!("tiara-ltspice-shell-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

#[test]
fn what_is_read_is_left_for_the_shell_to_take() {
    let folder = a_folder("read");
    let source = folder.join("divider.asc");
    std::fs::write(
        &source,
        "Version 4\nSYMBOL res 0 0 R0\nSYMATTR InstName R1\n",
    )
    .unwrap();

    let mut services = Services::new(Some(&folder));

    services.create_new_schematic().unwrap();
    services.import_ltspice_source(&source).unwrap();
    services.set_current_document_path(&source).unwrap();

    let taken = services.take_imported().unwrap();
    assert_eq!(taken.0.parts().len(), 1);
    assert_eq!(taken.1.as_deref(), Some(source.as_path()));
    // And once taken, nothing is left behind.
    assert!(services.take_imported().is_none());

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_source_that_cannot_be_read_says_so_and_leaves_nothing() {
    let folder = a_folder("bad");
    let source = folder.join("other.asc");
    std::fs::write(&source, "not an LTspice schematic").unwrap();

    let mut services = Services::new(Some(&folder));

    let refused = services.import_ltspice_source(&source);
    assert!(matches!(refused, Err(ImportError::Schematic(_))));
    assert!(services.take_imported().is_none());

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_new_schematic_clears_whatever_was_read_before() {
    let folder = a_folder("clear");
    let source = folder.join("divider.asc");
    std::fs::write(&source, "Version 4\nSYMBOL res 0 0 R0\n").unwrap();

    let mut services = Services::new(Some(&folder));
    services.import_ltspice_source(&source).unwrap();

    services.create_new_schematic().unwrap();
    assert!(services.take_imported().is_none());

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn the_folder_last_used_is_remembered_between_runs() {
    let folder = a_folder("settings");

    let mut services = Services::new(Some(&folder));
    assert_eq!(services.read_user_setting("LT_ImportDir").unwrap(), None);
    services.write_user_setting_best_effort("LT_ImportDir", r"C:\circuits");

    let mut again = Services::new(Some(&folder));
    assert_eq!(
        again.read_user_setting("LT_ImportDir").unwrap().as_deref(),
        Some(r"C:\circuits")
    );

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn services_with_nowhere_to_keep_settings_still_work() {
    let mut services = Services::new(None);

    services.write_user_setting_best_effort("LT_ImportDir", "somewhere");
    assert_eq!(
        services
            .read_user_setting("LT_ImportDir")
            .unwrap()
            .as_deref(),
        Some("somewhere")
    );
    assert!(!services.is_accessible_file(std::path::Path::new("no-such-file")));
}
