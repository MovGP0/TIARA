use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Call {
    ReadSetting(String),
    WriteSetting(String, String),
    CreateNew,
    Import(PathBuf),
    SetCurrentPath(PathBuf),
    AssignActivePath(PathBuf),
    Invalidate,
}

#[derive(Debug, Default)]
struct FakeServices {
    accessible_file: bool,
    saved_directory: Option<String>,
    calls: Vec<Call>,
    fail_import: bool,
}

impl UserSettings for FakeServices {
    fn read_user_setting(&mut self, name: &str) -> Result<Option<String>, ImportError> {
        self.calls.push(Call::ReadSetting(name.to_owned()));
        Ok(self.saved_directory.clone())
    }

    fn write_user_setting_best_effort(&mut self, name: &str, value: &str) {
        self.calls
            .push(Call::WriteSetting(name.to_owned(), value.to_owned()));
    }
}

impl LtspiceSchematicPort for FakeServices {
    fn is_accessible_file(&self, _path: &Path) -> bool {
        self.accessible_file
    }

    fn create_new_schematic(&mut self) -> Result<(), ImportError> {
        self.calls.push(Call::CreateNew);
        Ok(())
    }

    fn import_ltspice_source(&mut self, source: &Path) -> Result<(), ImportError> {
        self.calls.push(Call::Import(source.to_path_buf()));
        if self.fail_import {
            Err(ImportError::Schematic("import failed".to_owned()))
        } else {
            Ok(())
        }
    }

    fn set_current_document_path(&mut self, path: &Path) -> Result<(), ImportError> {
        self.calls.push(Call::SetCurrentPath(path.to_path_buf()));
        Ok(())
    }

    fn assign_active_document_path(&mut self, path: &Path) -> Result<(), ImportError> {
        self.calls.push(Call::AssignActivePath(path.to_path_buf()));
        Ok(())
    }

    fn invalidate_schematic_view(&mut self) -> Result<(), ImportError> {
        self.calls.push(Call::Invalidate);
        Ok(())
    }
}

#[derive(Debug)]
struct FakeChooser {
    result: Result<Option<PathBuf>, ImportError>,
    initial_directories: Vec<Option<PathBuf>>,
}

impl FileChooser for FakeChooser {
    fn choose_file(
        &mut self,
        initial_directory: Option<&Path>,
    ) -> Result<Option<PathBuf>, ImportError> {
        self.initial_directories
            .push(initial_directory.map(Path::to_path_buf));
        self.result.clone()
    }
}

#[test]
fn chooser_restores_saved_directory_and_updates_only_after_acceptance() {
    let mut settings = FakeServices {
        saved_directory: Some("saved/folder".to_owned()),
        ..FakeServices::default()
    };
    let mut chooser = FakeChooser {
        result: Ok(Some(PathBuf::from("selected/circuit.asc"))),
        initial_directories: Vec::new(),
    };
    let mut file_name = "old.asc".to_owned();

    let accepted = select_ltspice_source(&mut settings, &mut chooser, &mut file_name)
        .expect("selection should succeed");

    assert!(accepted);
    assert_eq!(file_name, "selected/circuit.asc");
    assert_eq!(
        chooser.initial_directories,
        [Some(PathBuf::from("saved/folder"))]
    );
    assert_eq!(
        settings.calls,
        [Call::ReadSetting(IMPORT_DIRECTORY_SETTING.to_owned())]
    );
}

#[test]
fn chooser_cancel_preserves_edit_and_writes_no_settings() {
    let mut settings = FakeServices::default();
    let mut chooser = FakeChooser {
        result: Ok(None),
        initial_directories: Vec::new(),
    };
    let mut file_name = "typed.asc".to_owned();

    let accepted = select_ltspice_source(&mut settings, &mut chooser, &mut file_name)
        .expect("cancel should be a normal result");

    assert!(!accepted);
    assert_eq!(file_name, "typed.asc");
    assert_eq!(
        settings.calls,
        [Call::ReadSetting(IMPORT_DIRECTORY_SETTING.to_owned())]
    );
}

#[test]
fn missing_file_stops_before_settings_and_schematic_effects() {
    let mut services = FakeServices::default();

    let result = import_ltspice_schematic(&mut services, Path::new("missing.asc"));

    assert_eq!(result, Err(ImportError::FileNotFound));
    assert!(services.calls.is_empty());
}

#[test]
fn import_preserves_settings_new_conversion_naming_and_refresh_order() {
    let mut services = FakeServices {
        accessible_file: true,
        ..FakeServices::default()
    };
    let source = PathBuf::from("circuits").join("demo.asc");

    let document_path =
        import_ltspice_schematic(&mut services, &source).expect("import should complete");

    assert_eq!(document_path, PathBuf::from("circuits").join("demo.tsc"));
    assert_eq!(
        services.calls,
        [
            Call::WriteSetting(
                IMPORT_DIRECTORY_SETTING.to_owned(),
                format!("circuits{}", std::path::MAIN_SEPARATOR),
            ),
            Call::WriteSetting(
                IMPORT_FILE_SETTING.to_owned(),
                source.to_string_lossy().into_owned(),
            ),
            Call::CreateNew,
            Call::Import(source),
            Call::SetCurrentPath(PathBuf::from("circuits").join("demo.tsc")),
            Call::AssignActivePath(PathBuf::from("circuits").join("demo.tsc")),
            Call::Invalidate,
        ]
    );
}

#[test]
fn conversion_failure_keeps_prior_effects_and_skips_naming_and_refresh() {
    let mut services = FakeServices {
        accessible_file: true,
        fail_import: true,
        ..FakeServices::default()
    };

    let result = import_ltspice_schematic(&mut services, Path::new("demo.asc"));

    assert_eq!(
        result,
        Err(ImportError::Schematic("import failed".to_owned()))
    );
    assert_eq!(services.calls.len(), 4);
    assert_eq!(services.calls[2], Call::CreateNew);
    assert_eq!(services.calls[3], Call::Import(PathBuf::from("demo.asc")));
}

#[test]
fn iced_update_keeps_file_name_on_cancel_and_reports_import_results() {
    let mut window = Window::new(FakeServices::default(), "typed.asc");

    drop(window.update(Message::FileSelectionFinished(Ok(None))));
    assert_eq!(window.file_name(), "typed.asc");
    assert_eq!(window.status(), &ImportStatus::Idle);

    drop(
        window.update(Message::FileSelectionFinished(Ok(Some(PathBuf::from(
            "chosen.asc",
        ))))),
    );
    assert_eq!(window.file_name(), "chosen.asc");

    drop(window.update(Message::ImportFinished(Err(ImportError::FileNotFound))));
    assert_eq!(
        window.status(),
        &ImportStatus::Failed("File not found".to_owned())
    );
    assert!(!window.is_cancelled());
}

#[test]
fn iced_update_routes_file_selection_import_and_window_actions() {
    let mut window = Window::new(FakeServices::default(), "typed.asc");

    drop(window.update(Message::FileNameChanged("changed.asc".to_owned())));
    drop(window.update(Message::SelectFilePressed));
    assert_eq!(window.status(), &ImportStatus::SelectingFile);
    drop(window.update(Message::SelectFilePressed));

    window.status = ImportStatus::Idle;
    drop(window.update(Message::ImportPressed));
    assert_eq!(window.status(), &ImportStatus::Importing);
    drop(window.update(Message::ImportPressed));

    drop(window.update(Message::ImportFinished(Ok(PathBuf::from("converted.tsc")))));
    drop(window.update(Message::CancelPressed));

    assert_eq!(window.file_name(), "changed.asc");
    assert_eq!(
        window.status(),
        &ImportStatus::Completed(PathBuf::from("converted.tsc"))
    );
    assert!(window.is_cancelled());
}

#[derive(Default)]
struct FailingSettings;

impl UserSettings for FailingSettings {
    fn read_user_setting(&mut self, _name: &str) -> Result<Option<String>, ImportError> {
        Err(ImportError::Settings("registry unavailable".to_owned()))
    }

    fn write_user_setting_best_effort(&mut self, _name: &str, _value: &str) {}
}

#[test]
fn create_restores_the_last_accepted_path_into_a_closable_session() {
    let mut services = FakeServices {
        saved_directory: Some(r"C:\LTspice\demo.asc".to_owned()),
        ..FakeServices::default()
    };

    let state = create_import_dialog_state(&mut services).expect("settings read succeeds");

    assert_eq!(
        services.calls,
        [Call::ReadSetting(IMPORT_FILE_SETTING.to_owned())]
    );
    assert_eq!(
        state,
        ImportDialogState {
            close_veto: CloseVeto(false),
            staged_source: String::new(),
            file_name: r"C:\LTspice\demo.asc".to_owned(),
        }
    );
}

#[test]
fn create_leaves_the_edit_empty_when_no_path_was_stored() {
    let mut services = FakeServices::default();

    let state = create_import_dialog_state(&mut services).expect("settings read succeeds");

    assert_eq!(state, ImportDialogState::default());
}

#[test]
fn create_propagates_a_settings_read_failure() {
    let result = create_import_dialog_state(&mut FailingSettings);

    assert_eq!(
        result,
        Err(ImportError::Settings("registry unavailable".to_owned()))
    );
}

#[test]
fn the_close_query_consumes_a_single_veto_and_then_allows_the_close() {
    let mut state = ImportDialogState {
        close_veto: CloseVeto(true),
        ..ImportDialogState::default()
    };

    assert!(!query_import_dialog_close(&mut state));
    assert_eq!(state.close_veto, CloseVeto(false));
    assert!(query_import_dialog_close(&mut state));
    assert!(query_import_dialog_close(&mut state));
}
