use std::collections::{HashMap, HashSet, VecDeque};
use std::convert::Infallible;

use super::*;

#[test]
fn library_kinds_have_stable_labels() {
    assert_eq!(LibraryKind::Program.label(), "program");
    assert_eq!(LibraryKind::CommonCatalog.label(), "common catalog");
    assert_eq!(LibraryKind::PrivateCatalog.label(), "private catalog");
}

#[derive(Debug, Default)]
struct MainHost {
    files: HashSet<PathBuf>,
    steps: Vec<MainFormStep>,
}

impl MainFormStartupHost for MainHost {
    type Error = Infallible;

    fn file_exists(&self, path: &Path) -> bool {
        self.files.contains(path)
    }

    fn perform(&mut self, step: MainFormStep) -> Result<(), Self::Error> {
        self.steps.push(step);
        Ok(())
    }
}

#[derive(Debug)]
struct EnvironmentHost {
    key_exists: bool,
    dialog_result: EnvironmentDialogResult,
    shown: usize,
    terminations: usize,
    keys: Vec<String>,
}

#[derive(Debug, Default)]
struct ClipboardFormatHost {
    names: Vec<String>,
}

impl ClipboardFormatRegistrationHost for ClipboardFormatHost {
    fn register_clipboard_format(&mut self, name: &str) -> u32 {
        self.names.push(name.to_owned());
        49_165
    }
}

impl EnvironmentRepairHost for EnvironmentHost {
    type Error = Infallible;

    fn product_key_exists(&mut self, key: &str) -> Result<bool, Self::Error> {
        self.keys.push(key.to_owned());
        Ok(self.key_exists)
    }

    fn show_environment_setup(&mut self) -> Result<EnvironmentDialogResult, Self::Error> {
        self.shown += 1;
        Ok(self.dialog_result)
    }

    fn request_termination(&mut self) -> Result<(), Self::Error> {
        self.terminations += 1;
        Ok(())
    }
}

#[derive(Debug)]
struct SpiceHost {
    force: bool,
    validity: HashMap<LibraryKind, bool>,
    choice: RepairChoice,
    rebuild_results: VecDeque<bool>,
    force_reads: Vec<PathBuf>,
    checked: Vec<LibraryKind>,
    prompts: Vec<Vec<LibraryKind>>,
    prepared: usize,
    rebuilt: Vec<LibraryKind>,
    removed: Vec<PathBuf>,
    terminations: usize,
}

impl SpiceIndexRepairHost for SpiceHost {
    type Error = Infallible;

    fn take_force_rebuild_flag(&mut self, tina_ini: &Path) -> Result<bool, Self::Error> {
        self.force_reads.push(tina_ini.to_path_buf());
        Ok(self.force)
    }

    fn index_is_valid(&mut self, location: &LibraryLocation) -> Result<bool, Self::Error> {
        self.checked.push(location.kind);
        Ok(self.validity.get(&location.kind).copied().unwrap_or(true))
    }

    fn choose_repair(&mut self, invalid: &[LibraryKind]) -> Result<RepairChoice, Self::Error> {
        self.prompts.push(invalid.to_vec());
        Ok(self.choice)
    }

    fn prepare_rebuild(&mut self) -> Result<(), Self::Error> {
        self.prepared += 1;
        Ok(())
    }

    fn rebuild_index(&mut self, location: &LibraryLocation) -> Result<bool, Self::Error> {
        self.rebuilt.push(location.kind);
        Ok(self.rebuild_results.pop_front().unwrap_or(true))
    }

    fn remove_stale_index(&mut self, index_file: &Path) -> Result<(), Self::Error> {
        self.removed.push(index_file.to_path_buf());
        Ok(())
    }

    fn request_termination(&mut self) -> Result<(), Self::Error> {
        self.terminations += 1;
        Ok(())
    }
}

fn configuration(startup_file: Option<&str>) -> StartupConfiguration {
    StartupConfiguration {
        install_directory: PathBuf::from(r"C:\TINA"),
        settings_directory: PathBuf::from(r"C:\User"),
        startup_file: startup_file.map(PathBuf::from),
        default_parameters_permitted: true,
    }
}

fn directories() -> LibraryDirectories {
    LibraryDirectories {
        program: PathBuf::from(r"C:\TINA"),
        common_catalog: PathBuf::from(r"C:\Common"),
        private_catalog: PathBuf::from(r"C:\User\Catalog"),
        settings: PathBuf::from(r"C:\User"),
    }
}

fn spice_host(choice: RepairChoice) -> SpiceHost {
    SpiceHost {
        force: false,
        validity: HashMap::new(),
        choice,
        rebuild_results: VecDeque::new(),
        force_reads: Vec::new(),
        checked: Vec::new(),
        prompts: Vec::new(),
        prepared: 0,
        rebuilt: Vec::new(),
        removed: Vec::new(),
        terminations: 0,
    }
}

#[test]
fn main_form_initialization_preserves_recovered_order_and_ban_branch() {
    let configuration = configuration(Some(r"C:\Input\board.BAN"));
    let mut host = MainHost::default();
    host.files.insert(
        configuration
            .install_directory
            .join(DEFAULT_PARAMETERS_FILE),
    );

    assert_eq!(initialize_main_form(&mut host, &configuration), Ok(()));

    assert_eq!(host.steps[0], MainFormStep::CreateAndConnectSupportObjects);
    assert_eq!(
        host.steps[1],
        MainFormStep::OpenTinaIni(PathBuf::from(r"C:\User").join(TINA_INI_FILE))
    );
    let MainFormStep::ConfigureFileDialogs(dialogs) = &host.steps[2] else {
        panic!("six file dialogs must be configured");
    };
    assert_eq!(dialogs.len(), 6);
    assert_eq!(dialogs[0].locations.len(), 6);
    assert!(host.steps.contains(&MainFormStep::LoadDefaultParameters(
        PathBuf::from(r"C:\TINA").join(DEFAULT_PARAMETERS_FILE)
    )));
    assert!(
        host.steps
            .contains(&MainFormStep::ImportBackAnnotation(PathBuf::from(
                r"C:\Input\board.BAN"
            )))
    );
    assert!(
        !host
            .steps
            .iter()
            .any(|step| matches!(step, MainFormStep::OpenSchematic(_)))
    );
    assert_eq!(
        host.steps.last(),
        Some(&MainFormStep::LaunchSetRealDpi(
            PathBuf::from(r"C:\TINA").join(SET_REAL_DPI_EXECUTABLE)
        ))
    );
    assert_eq!(
        host.steps
            .iter()
            .filter(|step| matches!(step, MainFormStep::Checkpoint(_)))
            .count(),
        7
    );
}

#[test]
fn diagram_clipboard_format_is_registered_once_and_reused() {
    let registration = DiagramClipboardFormatRegistration::default();
    let mut host = ClipboardFormatHost::default();

    assert_eq!(registration.register(&mut host), 49_165);
    assert_eq!(registration.register(&mut host), 49_165);
    assert_eq!(host.names, [DIAGRAM_CLIPBOARD_FORMAT_NAME]);
}

#[test]
fn main_form_skips_disallowed_defaults_and_opens_non_ban_startup_file() {
    let mut configuration = configuration(Some(r"C:\Input\design.tsc"));
    configuration.default_parameters_permitted = false;
    let mut host = MainHost::default();

    assert_eq!(initialize_main_form(&mut host, &configuration), Ok(()));
    assert!(
        !host
            .steps
            .iter()
            .any(|step| matches!(step, MainFormStep::LoadDefaultParameters(_)))
    );
    assert!(
        host.steps
            .contains(&MainFormStep::OpenSchematic(PathBuf::from(
                r"C:\Input\design.tsc"
            )))
    );
}

#[test]
fn environment_gate_is_noop_for_existing_key_and_accepts_repair() {
    let mut existing = EnvironmentHost {
        key_exists: true,
        dialog_result: EnvironmentDialogResult::NotAccepted,
        shown: 0,
        terminations: 0,
        keys: Vec::new(),
    };
    assert_eq!(
        repair_environment_directories(&mut existing, "TINA 16"),
        Ok(EnvironmentRepairOutcome::ExistingConfiguration)
    );
    assert_eq!(existing.shown, 0);
    assert_eq!(existing.keys, [r"SOFTWARE\DesignSoft\TINA 16"]);

    let mut repaired = EnvironmentHost {
        key_exists: false,
        dialog_result: EnvironmentDialogResult::Accepted,
        shown: 0,
        terminations: 0,
        keys: Vec::new(),
    };
    assert_eq!(
        repair_environment_directories(&mut repaired, "TINA 16"),
        Ok(EnvironmentRepairOutcome::Repaired)
    );
    assert_eq!(repaired.shown, 1);
    assert_eq!(repaired.terminations, 0);
}

#[test]
fn rejected_environment_repair_requests_termination() {
    let mut host = EnvironmentHost {
        key_exists: false,
        dialog_result: EnvironmentDialogResult::NotAccepted,
        shown: 0,
        terminations: 0,
        keys: Vec::new(),
    };
    assert_eq!(
        repair_environment_directories(&mut host, "TINA 16"),
        Ok(EnvironmentRepairOutcome::TerminationRequested)
    );
    assert_eq!(host.shown, 1);
    assert_eq!(host.terminations, 1);
}

#[test]
fn spice_check_skips_special_mode_and_accepts_valid_indexes() {
    let mut skipped = spice_host(RepairChoice::Terminate);
    assert_eq!(
        repair_spice_indexes(&mut skipped, &directories(), true),
        Ok(SpiceRepairOutcome::Skipped)
    );
    assert!(skipped.checked.is_empty());
    assert!(skipped.force_reads.is_empty());

    let mut valid = spice_host(RepairChoice::Terminate);
    assert_eq!(
        repair_spice_indexes(&mut valid, &directories(), false),
        Ok(SpiceRepairOutcome::Valid)
    );
    assert_eq!(valid.checked.len(), 3);
    assert!(valid.prompts.is_empty());
}

#[test]
fn continue_leaves_invalid_spice_indexes_unchanged() {
    let mut host = spice_host(RepairChoice::Continue);
    host.validity.insert(LibraryKind::CommonCatalog, false);

    assert_eq!(
        repair_spice_indexes(&mut host, &directories(), false),
        Ok(SpiceRepairOutcome::Continued {
            invalid: vec![LibraryKind::CommonCatalog]
        })
    );
    assert!(host.rebuilt.is_empty());
    assert!(host.removed.is_empty());
    assert_eq!(host.prepared, 0);
}

#[test]
fn rebuild_repairs_only_invalid_indexes_and_removes_failed_stale_files() {
    let mut host = spice_host(RepairChoice::Rebuild);
    host.force = true;
    host.validity.insert(LibraryKind::CommonCatalog, false);
    host.rebuild_results = VecDeque::from([true, false]);

    assert_eq!(
        repair_spice_indexes(&mut host, &directories(), false),
        Ok(SpiceRepairOutcome::Rebuilt {
            failed: vec![LibraryKind::CommonCatalog]
        })
    );
    assert_eq!(
        host.rebuilt,
        [LibraryKind::Program, LibraryKind::CommonCatalog]
    );
    assert_eq!(host.prepared, 1);
    assert_eq!(
        host.removed,
        [PathBuf::from(r"C:\Common")
            .join(SPICE_LIBRARY_DIRECTORY)
            .join(SPICE_INDEX_FILE)]
    );
    assert_eq!(
        host.force_reads,
        [PathBuf::from(r"C:\User").join(TINA_INI_FILE)]
    );
}

#[test]
fn terminate_choice_requests_process_termination_without_cleanup() {
    let mut host = spice_host(RepairChoice::Terminate);
    host.validity.insert(LibraryKind::PrivateCatalog, false);

    assert_eq!(
        repair_spice_indexes(&mut host, &directories(), false),
        Ok(SpiceRepairOutcome::TerminationRequested)
    );
    assert_eq!(host.terminations, 1);
    assert!(host.rebuilt.is_empty());
    assert!(host.removed.is_empty());
}

#[test]
fn repair_prompt_publishes_each_iced_choice() {
    let mut prompt = RepairPrompt::new(vec![LibraryKind::Program]);
    for choice in [
        RepairChoice::Continue,
        RepairChoice::Rebuild,
        RepairChoice::Terminate,
    ] {
        prompt.update(RepairPromptMessage::Selected(choice));
        assert_eq!(prompt.take_choice(), Some(choice));
    }
}
