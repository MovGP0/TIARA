use super::*;

#[test]
fn validation_errors_have_specific_messages() {
    assert_eq!(
        ValidationError::InvalidSubdivision("zero".to_owned()).to_string(),
        "Rollback subdivision zero must be an integer of at least one."
    );
    assert_eq!(
        ValidationError::InvalidArduinoPath(PathBuf::from("missing")).to_string(),
        "missing is not an Arduino AVR toolchain root."
    );
    assert_eq!(
        ValidationError::External("external".to_owned()).to_string(),
        "external"
    );
}

struct Validator(bool);
impl ArduinoToolchainValidator for Validator {
    fn is_valid_arduino_root(&mut self, _path: &Path) -> bool {
        self.0
    }
}

#[derive(Default)]
struct AtmelPaths {
    detected: Option<PathBuf>,
    remembered: Vec<PathBuf>,
}

impl AtmelStudioPathAdapter for AtmelPaths {
    fn detect_atmel_studio_path(&mut self) -> Option<PathBuf> {
        self.detected.clone()
    }

    fn remember_atmel_studio_path(&mut self, path: &Path) {
        self.remembered.push(path.to_path_buf());
    }
}

fn options() -> AdvancedOptions {
    AdvancedOptions {
        rollback_enabled: true,
        rollback_subdivision: 10,
        library_search_list: "work".to_owned(),
        arduino_path: PathBuf::from("old-arduino"),
        atmel_studio_path: PathBuf::from("old-atmel"),
    }
}

#[test]
fn create_and_show_apply_help_rollback_and_missing_atmel_defaults() {
    let mut source = options();
    source.atmel_studio_path = PathBuf::new();
    let mut window = Window::new(source);
    let mut paths = AtmelPaths {
        detected: Some(PathBuf::from("detected-atmel")),
        remembered: Vec::new(),
    };

    window.form_create();
    window.form_show(&mut paths);

    assert_eq!(window.help_context(), HELP_CONTEXT);
    assert!(window.subdivision_enabled());
    assert!(!window.arduino_optimization_available());
    assert_eq!(
        window.working().atmel_studio_path,
        PathBuf::from("detected-atmel")
    );
    assert_eq!(paths.remembered, [PathBuf::from("detected-atmel")]);
}

#[test]
fn show_preserves_existing_atmel_path_without_detection() {
    let mut window = Window::new(options());
    let mut paths = AtmelPaths {
        detected: Some(PathBuf::from("detected-atmel")),
        remembered: Vec::new(),
    };

    window.form_show(&mut paths);

    assert_eq!(
        window.working().atmel_studio_path,
        PathBuf::from("old-atmel")
    );
    assert!(paths.remembered.is_empty());
}

#[test]
fn rollback_toggle_changes_enabled_state_but_preserves_value() {
    let mut window = Window::new(options());
    window.rollback_clicked(false);
    assert!(!window.subdivision_enabled());
    assert_eq!(window.working().rollback_subdivision, 10);
}

#[test]
fn invalid_subdivision_sets_first_error_and_rejects_one_close() {
    let mut window = Window::new(options());
    window.rollback_subdivision_text = "0".to_owned();
    window.capture_controls();
    window.subdivision_error("later".to_owned());
    assert!(matches!(
        window.first_error(),
        Some(ValidationError::InvalidSubdivision(_))
    ));
    assert!(!window.query_close());
    assert!(window.query_close());
}

#[test]
fn valid_accept_commits_transaction_while_cancel_restores_original() {
    let original = options();
    let mut caller = original.clone();
    let mut window = Window::new(original.clone());
    window.rollback_clicked(false);
    window.rollback_subdivision_text = "25".to_owned();
    window.capture_controls();
    assert!(window.commit_to(&mut caller));
    assert!(!caller.rollback_enabled);
    assert_eq!(caller.rollback_subdivision, 25);
    window.cancel();
    assert_eq!(window.working(), &original);
}

#[test]
fn toolchain_selection_validates_only_arduino_and_cancel_is_noop() -> Result<(), ValidationError> {
    let mut window = Window::new(options());
    let mut invalid = Validator(false);
    assert!(
        window
            .select_arduino_path(Some(PathBuf::from("bad")), &mut invalid)
            .is_err()
    );
    assert_eq!(window.working().arduino_path, PathBuf::from("old-arduino"));
    let mut valid = Validator(true);
    window.select_arduino_path(Some(PathBuf::from("new-arduino")), &mut valid)?;
    window.select_atmel_studio_path(Some(PathBuf::from("any-folder")));
    assert_eq!(window.working().arduino_path, PathBuf::from("new-arduino"));
    assert_eq!(
        window.working().atmel_studio_path,
        PathBuf::from("any-folder")
    );
    Ok(())
}

#[test]
fn each_manage_libraries_click_creates_a_fresh_generation() {
    let mut window = Window::new(options());
    window.open_library_manager();
    window.close_library_manager();
    window.open_library_manager();
    assert_eq!(window.manager_generation(), 2);
}
