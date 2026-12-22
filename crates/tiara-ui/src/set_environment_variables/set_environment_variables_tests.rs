use std::collections::{HashSet, VecDeque};

use super::*;

#[derive(Default)]
struct FileSystem {
    directories: HashSet<PathBuf>,
    files: HashSet<PathBuf>,
    copies: Vec<(PathBuf, PathBuf)>,
    created: Vec<PathBuf>,
}

impl EnvironmentFileSystem for FileSystem {
    fn is_directory(&self, path: &Path) -> bool {
        self.directories.contains(path)
    }

    fn file_exists(&self, path: &Path) -> bool {
        self.files.contains(path)
    }

    fn copy_file(&mut self, source: &Path, destination: &Path) {
        self.copies
            .push((source.to_path_buf(), destination.to_path_buf()));
    }

    fn create_directory(&mut self, path: &Path) {
        self.created.push(path.to_path_buf());
    }
}

#[derive(Default)]
struct Picker {
    selections: VecDeque<Option<PathBuf>>,
    requests: Vec<FolderPickerRequest>,
}

impl FolderPicker for Picker {
    fn pick_folder(&mut self, request: FolderPickerRequest) -> Option<PathBuf> {
        self.requests.push(request);
        self.selections.pop_front().flatten()
    }
}

#[derive(Default)]
struct Registry {
    open_results: VecDeque<bool>,
    opened: Vec<String>,
    current_key: Option<String>,
    writes: Vec<(String, String, PathBuf)>,
}

impl RegistryStore for Registry {
    fn open_or_create(&mut self, key: &str) -> bool {
        self.opened.push(key.to_owned());
        let opened = self.open_results.pop_front().unwrap_or(false);
        self.current_key = opened.then(|| key.to_owned());
        opened
    }

    fn write_path(&mut self, name: &str, value: &Path) {
        if let Some(key) = &self.current_key {
            self.writes
                .push((key.clone(), name.to_owned(), value.to_path_buf()));
        }
    }
}

fn configured_window() -> Window {
    let mut window = Window::new(SetupConfiguration {
        install_directory: PathBuf::from(r"C:\TINA"),
        product_registry_suffix: "TINA 16".to_owned(),
        additional_catalog_subdirectory: Some(PathBuf::from("RecoveredExtra")),
    });
    window.settings_directory = PathBuf::from(r"C:\User\Settings")
        .to_string_lossy()
        .into_owned();
    window.catalog_directory = PathBuf::from(r"C:\User\Catalog")
        .to_string_lossy()
        .into_owned();
    window.temporary_directory = PathBuf::from(r"C:\User\Temp")
        .to_string_lossy()
        .into_owned();
    window
}

#[test]
fn folder_picker_uses_only_an_existing_initial_directory() {
    let mut file_system = FileSystem::default();
    file_system
        .directories
        .insert(PathBuf::from(r"C:\Existing"));
    let mut picker = Picker {
        selections: VecDeque::from([None, Some(PathBuf::from(r"C:\Selected"))]),
        requests: Vec::new(),
    };

    assert_eq!(
        select_folder(Path::new(r"C:\Missing"), &file_system, &mut picker),
        None
    );
    assert_eq!(
        select_folder(Path::new(r"C:\Existing"), &file_system, &mut picker),
        Some(PathBuf::from(r"C:\Selected"))
    );
    assert_eq!(picker.requests[0].initial_folder, None);
    assert_eq!(
        picker.requests[1].initial_folder,
        Some(PathBuf::from(r"C:\Existing"))
    );
}

#[test]
fn each_browse_handler_updates_only_after_a_selection() {
    let mut window = configured_window();
    let file_system = FileSystem::default();
    let mut picker = Picker {
        selections: VecDeque::from([
            None,
            Some(PathBuf::from(r"D:\Catalog")),
            Some(PathBuf::from(r"D:\Temp")),
        ]),
        requests: Vec::new(),
    };

    assert!(!window.browse_settings_directory(&mut picker, &file_system));
    assert!(window.browse_catalog_directory(&mut picker, &file_system));
    assert!(window.browse_temporary_directory(&mut picker, &file_system));
    assert_eq!(window.settings_directory, r"C:\User\Settings");
    assert_eq!(window.catalog_directory, r"D:\Catalog");
    assert_eq!(window.temporary_directory, r"D:\Temp");
}

#[test]
fn default_copy_skips_missing_backups_and_preserves_live_names() {
    let mut file_system = FileSystem::default();
    file_system
        .files
        .insert(PathBuf::from(r"C:\TINA").join("layers.ini.bak"));
    file_system
        .files
        .insert(PathBuf::from(r"C:\TINA").join(r"VHDL\vhdl_95_global.ini.bak"));

    install_available_default_settings(
        Path::new(r"C:\TINA"),
        Path::new(r"C:\Settings"),
        &mut file_system,
    );
    assert_eq!(
        file_system.copies,
        vec![
            (
                PathBuf::from(r"C:\TINA").join("layers.ini.bak"),
                PathBuf::from(r"C:\Settings").join("layers.ini")
            ),
            (
                PathBuf::from(r"C:\TINA").join(r"VHDL\vhdl_95_global.ini.bak"),
                PathBuf::from(r"C:\Settings").join(r"VHDL\vhdl_95_global.ini")
            )
        ]
    );
}

#[test]
fn setup_continues_after_product_registry_failure_and_creates_folders() {
    let window = configured_window();
    let mut registry = Registry {
        open_results: VecDeque::from([false, true]),
        ..Registry::default()
    };
    let mut file_system = FileSystem::default();
    file_system
        .files
        .insert(PathBuf::from(r"C:\TINA").join("TINA.INI.bak"));

    assert_eq!(
        window.create_environment(&mut registry, &mut file_system),
        SetupOutcome::Accepted
    );
    assert_eq!(registry.opened.len(), 2);
    assert_eq!(registry.writes.len(), 1);
    assert_eq!(registry.writes[0].1, "TinaDir");
    assert!(
        file_system
            .created
            .contains(&PathBuf::from(r"C:\User\Settings"))
    );
    assert!(
        file_system
            .created
            .contains(&PathBuf::from(r"C:\User\Catalog").join("RecoveredExtra"))
    );
    assert!(
        file_system
            .created
            .contains(&PathBuf::from(r"C:\User\Temp"))
    );
    assert_eq!(file_system.copies.len(), 1);
}

#[test]
fn successful_product_key_writes_all_three_displayed_paths() {
    let window = configured_window();
    let mut registry = Registry {
        open_results: VecDeque::from([true, false]),
        ..Registry::default()
    };
    let mut file_system = FileSystem::default();
    window.create_environment(&mut registry, &mut file_system);

    assert_eq!(
        registry
            .writes
            .iter()
            .map(|(_, name, _)| name.as_str())
            .collect::<Vec<_>>(),
        vec!["SettingsDir", "CatalogDir", "TempDir"]
    );
}

#[test]
fn iced_messages_update_text_and_publish_external_actions() {
    let mut window = Window::default();
    window.update(Message::TextChanged(
        EnvironmentField::Settings,
        "settings".to_owned(),
    ));
    window.update(Message::BrowseRequested(EnvironmentField::Temporary));
    assert_eq!(window.settings_directory, "settings");
    assert_eq!(
        window.take_action(),
        Some(ExternalAction::Browse(EnvironmentField::Temporary))
    );
    window.update(Message::CreateFoldersRequested);
    assert_eq!(window.take_action(), Some(ExternalAction::CreateFolders));
}
