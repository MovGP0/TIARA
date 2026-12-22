use std::fs;

use super::*;

mod selection_window_tests {
    use super::*;

    fn installation(name: &str) -> Installation {
        Installation {
            display_name: name.to_owned(),
            install_location: format!(r"C:\{name}"),
            program_folder: format!("Folder{name}"),
            settings_dir: Some(format!(r"C:\{name}\Settings")),
            catalog_dir: Some(format!(r"C:\{name}\Catalog")),
        }
    }

    fn destination() -> ImportDestination {
        ImportDestination {
            folders: TinaFolders {
                tina: PathBuf::from(r"C:\TIARA"),
                settings: PathBuf::from(r"C:\TIARA\Settings"),
                catalog: PathBuf::from(r"C:\TIARA\Catalog"),
            },
            temporary: PathBuf::from(r"C:\TIARA\Temp"),
            ini: PathBuf::from(r"C:\TIARA\TINA.INI"),
            catalog_database_subfolder: PathBuf::from("DATABASES"),
        }
    }

    fn temporary_folder(name: &str) -> PathBuf {
        let folder = std::env::current_dir()
            .unwrap_or_default()
            .join(".temp")
            .join(format!("select-tina-folder-{}-{name}", std::process::id()));
        if folder.exists() {
            fs::remove_dir_all(&folder).expect("previous fixture must be removable");
        }
        fs::create_dir_all(&folder).expect("fixture directory must be creatable");
        folder
    }

    fn write_installation(folder: &Path, version: i32, with_executable: bool) {
        if with_executable {
            fs::write(folder.join(TINA_EXECUTABLE), []).expect("tina.exe fixture must be written");
        }
        fs::write(
            folder.join(SETUP_FILE),
            format!(
                "[Setup Settings]\r\nProgram Folder=Tina{version}\r\nSettings Folder={}\r\nShared Catalog Folder={}\r\nStart Menu Folder=TINA {version}\r\n",
                folder.join("Settings").display(),
                folder.join("Catalog").display()
            ),
        )
        .expect("setup.ini fixture must be written");
    }

    #[test]
    fn selection_builds_the_import_request_and_tracks_the_checkbox() {
        let mut window = Window::default();
        window.open_with_installations(vec![installation("TINA 16")], destination());

        assert!(window.is_configured());
        assert_eq!(
            window.installations()[0].hint(),
            "C:\\TINA 16\nC:\\TINA 16\\Settings\nC:\\TINA 16\\Catalog"
        );
        assert!(!window.can_import());
        drop(window.update(Message::InstallationSelected(0)));
        assert!(window.can_import());
        assert_eq!(window.selected_installation(), Some(0));
        assert_eq!(
            window
                .request
                .as_ref()
                .map(|request| request.include_examples),
            Some(false)
        );

        drop(window.update(Message::IncludeExamplesChanged(true)));

        assert_eq!(
            window
                .request
                .as_ref()
                .map(|request| request.include_examples),
            Some(true)
        );
        assert_eq!(
            window.request.as_ref().map(|request| &request.current),
            Some(&destination().folders)
        );
    }

    #[test]
    fn a_browsed_installation_replaces_the_browse_row_and_enables_go() {
        let mut window = Window::default();
        window.open_with_installations(vec![installation("TINA 14")], destination());

        drop(window.update(Message::BrowseFinished(Some(installation("TINA 16")))));

        assert_eq!(window.selected_installation(), Some(1));
        assert!(window.can_import());
        assert_eq!(
            window
                .request
                .as_ref()
                .map(|request| request.previous.tina.as_path()),
            Some(Path::new(r"C:\TINA 16"))
        );
    }

    #[test]
    fn cancellation_requests_one_host_close_without_starting_an_import() {
        let mut window = Window::default();
        window.open_with_installations(vec![installation("TINA 16")], destination());
        drop(window.update(Message::InstallationSelected(0)));

        drop(window.update(Message::CancelPressed));

        assert_eq!(window.status(), &ImportStatus::Idle);
        assert!(window.close_requested());
        assert!(window.take_close_requested());
        assert!(!window.take_close_requested());
    }

    #[test]
    fn browse_validation_rejects_missing_old_and_current_installations() {
        let root = temporary_folder("validation");
        let missing_executable = root.join("TINA 16 missing");
        let old = root.join("TINA 7");
        let valid = root.join("TINA 16");
        for folder in [&missing_executable, &old, &valid] {
            fs::create_dir_all(folder).expect("installation fixture must be creatable");
        }
        write_installation(&missing_executable, 16, false);
        write_installation(&old, 7, true);
        write_installation(&valid, 16, true);

        assert!(installation_from_folder(&missing_executable, Path::new("other")).is_none());
        assert!(installation_from_folder(&old, Path::new("other")).is_none());
        assert!(installation_from_folder(&valid, &valid).is_none());
        let accepted = installation_from_folder(&valid, Path::new("other"))
            .expect("version 16 fixture must be accepted");
        assert_eq!(accepted.display_name, "TINA 16");
        assert_eq!(
            accepted.settings_dir.as_deref(),
            Some(valid.join("Settings").to_string_lossy().as_ref())
        );

        fs::remove_dir_all(root).expect("fixture cleanup must succeed");
    }

    #[test]
    fn tiara_destination_keeps_imported_data_below_the_data_directory() {
        let data = PathBuf::from(r"C:\Users\Test\AppData\Roaming\TIARA");

        let destination = ImportDestination::for_tiara_data_directory(&data);

        assert_eq!(destination.folders.settings, data);
        assert_eq!(destination.folders.catalog, data.join("Catalog"));
        assert_eq!(destination.temporary, data.join("Temp"));
        assert_eq!(destination.ini, data.join("TINA.INI"));
    }

    #[test]
    fn view_covers_unconfigured_configured_selected_and_import_status_states() {
        let mut window = Window::default();
        drop(window.view());

        window.open_with_installations(
            vec![installation("TINA 14"), installation("TINA 16")],
            destination(),
        );
        drop(window.view());

        drop(window.update(Message::InstallationSelected(1)));
        drop(window.view());

        drop(window.update(Message::BrowseFinished(Some(installation("TINA 12")))));
        drop(window.view());

        window.status = ImportStatus::Copying;
        drop(window.view());
        window.status = ImportStatus::NothingToCopy;
        drop(window.view());
        window.status = ImportStatus::Completed;
        window.awaiting_open_log_answer = true;
        drop(window.view());
        window.status = ImportStatus::Failed("Import failed".to_owned());
        drop(window.view());
    }

    #[test]
    fn iced_update_state_prompts_only_after_successful_copy() {
        let mut window = Window::default();
        let copied = ImportOutcome::Copied {
            files: Vec::new(),
            log_path: PathBuf::from("temp/Library Import.log"),
            library_rebuild_requested: false,
        };

        drop(window.update(Message::ImportFinished(Ok(copied))));
        assert_eq!(window.status(), &ImportStatus::Completed);
        assert!(window.is_awaiting_open_log_answer());

        drop(window.update(Message::OpenLogAnswered(false)));
        assert!(!window.is_awaiting_open_log_answer());

        drop(window.update(Message::ImportFinished(Ok(ImportOutcome::NothingToCopy))));
        assert_eq!(window.status(), &ImportStatus::NothingToCopy);
        assert!(!window.is_awaiting_open_log_answer());
    }
}
