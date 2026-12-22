use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use iced::widget::{button, column, container, row, text};
use iced::{Element, Length};

pub const TINA_INI_FILE: &str = "TINA.INI";
pub const HOTKEYS_INI_FILE: &str = "hotkeys.ini";
pub const DEFAULT_PARAMETERS_FILE: &str = "default.prm";
pub const SET_REAL_DPI_EXECUTABLE: &str = "SetRealDPI.exe";
pub const SPICE_LIBRARY_DIRECTORY: &str = "SPICELIB";
pub const SPICE_INDEX_FILE: &str = "SPMACROS.IND";
pub const DIAGRAM_CLIPBOARD_FORMAT_NAME: &str = "&Tina Diagram Data";
const PRODUCT_KEY_PREFIX: &str = r"SOFTWARE\DesignSoft";
const CHECKPOINTS: [&str; 7] = [
    "TSchematicEditor.FormCreate.0",
    "TSchematicEditor.FormCreate.1",
    "TSchematicEditor.FormCreate.2",
    "TSchematicEditor.FormCreate.3",
    "TSchematicEditor.FormCreate.4",
    "TSchematicEditor.FormCreate.5",
    "TSchematicEditor.FormCreate.6",
];

pub trait ClipboardFormatRegistrationHost {
    fn register_clipboard_format(&mut self, name: &str) -> u32;
}

#[derive(Debug, Default)]
pub struct DiagramClipboardFormatRegistration {
    identifier: OnceLock<u32>,
}

impl DiagramClipboardFormatRegistration {
    /// Implements Ghidra function `FUN_01a8b880` at `0x01A8B880`.
    ///
    /// Registers the private diagram-data clipboard name on first use and
    /// returns the stored platform format identifier on later calls.
    pub fn register(&self, host: &mut impl ClipboardFormatRegistrationHost) -> u32 {
        *self
            .identifier
            .get_or_init(|| host.register_clipboard_format(DIAGRAM_CLIPBOARD_FORMAT_NAME))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartupConfiguration {
    pub install_directory: PathBuf,
    pub settings_directory: PathBuf,
    pub startup_file: Option<PathBuf>,
    pub default_parameters_permitted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileDialogKind {
    OpenSchematic,
    SaveSchematic,
    OpenMacro,
    SaveMacro,
    ImportBackAnnotation,
    ImportPicture,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileDialogConfiguration {
    pub kind: FileDialogKind,
    pub locations: Vec<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MainFormStep {
    CreateAndConnectSupportObjects,
    OpenTinaIni(PathBuf),
    ConfigureFileDialogs(Vec<FileDialogConfiguration>),
    Checkpoint(&'static str),
    InitializeControlsAndMenus,
    InitializeRuntimeState,
    LoadDefaultParameters(PathBuf),
    ImportBackAnnotation(PathBuf),
    OpenSchematic(PathBuf),
    ApplyProductAndFeatureVisibility,
    RestorePathsAndDialogDefaults,
    ReloadHotkeys(PathBuf),
    FinalizeProductVisibility,
    RegisterCallbacksAndTimers,
    LaunchSetRealDpi(PathBuf),
}

pub trait MainFormStartupHost {
    type Error;

    fn file_exists(&self, path: &Path) -> bool;

    /// Performs one recovered initialization step.
    ///
    /// # Errors
    ///
    /// Returns a host-specific startup error. Completed earlier steps are not
    /// rolled back.
    fn perform(&mut self, step: MainFormStep) -> Result<(), Self::Error>;
}

/// Coordinates the recovered Schematic Editor form creation. This ports
/// Ghidra function `FUN_01c69770` at `0x01C69770`.
///
/// # Errors
///
/// Returns the first host error. The recovered handler has no local retry,
/// transaction, or rollback.
pub fn initialize_main_form<Host: MainFormStartupHost>(
    host: &mut Host,
    configuration: &StartupConfiguration,
) -> Result<(), Host::Error> {
    initialize_main_form_before_document(host, configuration)?;
    initialize_startup_document(host, configuration)?;
    initialize_main_form_after_document(host, configuration)
}

fn initialize_main_form_before_document<Host: MainFormStartupHost>(
    host: &mut Host,
    configuration: &StartupConfiguration,
) -> Result<(), Host::Error> {
    let tina_ini = configuration.settings_directory.join(TINA_INI_FILE);
    host.perform(MainFormStep::CreateAndConnectSupportObjects)?;
    host.perform(MainFormStep::OpenTinaIni(tina_ini))?;
    host.perform(MainFormStep::ConfigureFileDialogs(file_dialogs(
        configuration,
    )))?;
    host.perform(MainFormStep::Checkpoint(CHECKPOINTS[0]))?;
    host.perform(MainFormStep::InitializeControlsAndMenus)?;
    host.perform(MainFormStep::Checkpoint(CHECKPOINTS[1]))?;
    host.perform(MainFormStep::InitializeRuntimeState)?;
    host.perform(MainFormStep::Checkpoint(CHECKPOINTS[2]))?;

    let default_parameters = configuration
        .install_directory
        .join(DEFAULT_PARAMETERS_FILE);
    if configuration.default_parameters_permitted && host.file_exists(&default_parameters) {
        host.perform(MainFormStep::LoadDefaultParameters(default_parameters))?;
    }
    Ok(())
}

fn initialize_startup_document<Host: MainFormStartupHost>(
    host: &mut Host,
    configuration: &StartupConfiguration,
) -> Result<(), Host::Error> {
    if let Some(startup_file) = &configuration.startup_file {
        if is_back_annotation(startup_file) {
            host.perform(MainFormStep::ImportBackAnnotation(startup_file.clone()))?;
        } else {
            host.perform(MainFormStep::OpenSchematic(startup_file.clone()))?;
        }
    }
    Ok(())
}

fn initialize_main_form_after_document<Host: MainFormStartupHost>(
    host: &mut Host,
    configuration: &StartupConfiguration,
) -> Result<(), Host::Error> {
    host.perform(MainFormStep::Checkpoint(CHECKPOINTS[3]))?;
    host.perform(MainFormStep::ApplyProductAndFeatureVisibility)?;
    host.perform(MainFormStep::Checkpoint(CHECKPOINTS[4]))?;
    host.perform(MainFormStep::RestorePathsAndDialogDefaults)?;
    host.perform(MainFormStep::ReloadHotkeys(
        configuration.settings_directory.join(HOTKEYS_INI_FILE),
    ))?;
    host.perform(MainFormStep::Checkpoint(CHECKPOINTS[5]))?;
    host.perform(MainFormStep::FinalizeProductVisibility)?;
    host.perform(MainFormStep::Checkpoint(CHECKPOINTS[6]))?;
    host.perform(MainFormStep::RegisterCallbacksAndTimers)?;
    host.perform(MainFormStep::LaunchSetRealDpi(
        configuration
            .install_directory
            .join(SET_REAL_DPI_EXECUTABLE),
    ))?;
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvironmentDialogResult {
    Accepted,
    NotAccepted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvironmentRepairOutcome {
    ExistingConfiguration,
    Repaired,
    TerminationRequested,
}

pub trait EnvironmentRepairHost {
    type Error;

    /// Tests whether the current-user product key can be opened.
    ///
    /// # Errors
    ///
    /// Returns a platform registry error. A missing key is `Ok(false)`.
    fn product_key_exists(&mut self, key: &str) -> Result<bool, Self::Error>;

    /// Shows the environment-directory setup dialog.
    ///
    /// # Errors
    ///
    /// Returns a host dialog error.
    fn show_environment_setup(&mut self) -> Result<EnvironmentDialogResult, Self::Error>;

    /// Requests process termination.
    ///
    /// # Errors
    ///
    /// Returns a host termination error.
    fn request_termination(&mut self) -> Result<(), Self::Error>;
}

/// Repairs missing current-user directory settings. This ports Ghidra
/// function `FUN_01d7d5a0` at `0x01D7D5A0`.
///
/// # Errors
///
/// Returns the first registry, dialog, or termination adapter error.
pub fn repair_environment_directories<Host: EnvironmentRepairHost>(
    host: &mut Host,
    product_registry_suffix: &str,
) -> Result<EnvironmentRepairOutcome, Host::Error> {
    let product_key = format!(r"{PRODUCT_KEY_PREFIX}\{product_registry_suffix}");
    if host.product_key_exists(&product_key)? {
        return Ok(EnvironmentRepairOutcome::ExistingConfiguration);
    }
    if host.show_environment_setup()? == EnvironmentDialogResult::Accepted {
        return Ok(EnvironmentRepairOutcome::Repaired);
    }
    host.request_termination()?;
    Ok(EnvironmentRepairOutcome::TerminationRequested)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(usize)]
pub enum LibraryKind {
    Program,
    CommonCatalog,
    PrivateCatalog,
}

impl LibraryKind {
    const fn label(self) -> &'static str {
        const LABELS: [&str; 3] = ["program", "common catalog", "private catalog"];
        LABELS[self as usize]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryLocation {
    pub kind: LibraryKind,
    pub base_directory: PathBuf,
}

impl LibraryLocation {
    #[must_use]
    pub fn index_directory(&self) -> PathBuf {
        self.base_directory.join(SPICE_LIBRARY_DIRECTORY)
    }

    #[must_use]
    pub fn index_file(&self) -> PathBuf {
        self.index_directory().join(SPICE_INDEX_FILE)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryDirectories {
    pub program: PathBuf,
    pub common_catalog: PathBuf,
    pub private_catalog: PathBuf,
    pub settings: PathBuf,
}

impl LibraryDirectories {
    fn unique_locations(&self) -> Vec<LibraryLocation> {
        let mut locations = Vec::new();
        for (kind, directory) in [
            (LibraryKind::Program, &self.program),
            (LibraryKind::CommonCatalog, &self.common_catalog),
            (LibraryKind::PrivateCatalog, &self.private_catalog),
        ] {
            if !locations
                .iter()
                .any(|location: &LibraryLocation| location.base_directory == *directory)
            {
                locations.push(LibraryLocation {
                    kind,
                    base_directory: directory.clone(),
                });
            }
        }
        locations
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepairChoice {
    Continue,
    Rebuild,
    Terminate,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpiceRepairOutcome {
    Skipped,
    Valid,
    Continued { invalid: Vec<LibraryKind> },
    Rebuilt { failed: Vec<LibraryKind> },
    TerminationRequested,
}

pub trait SpiceIndexRepairHost {
    type Error;

    /// Reads and clears `ForceReBuildLibrary` when it is set.
    ///
    /// # Errors
    ///
    /// Returns an INI adapter error.
    fn take_force_rebuild_flag(&mut self, tina_ini: &Path) -> Result<bool, Self::Error>;

    /// Validates one SPICE index.
    ///
    /// # Errors
    ///
    /// Returns a library adapter error.
    fn index_is_valid(&mut self, location: &LibraryLocation) -> Result<bool, Self::Error>;

    /// Shows the three-result repair prompt.
    ///
    /// # Errors
    ///
    /// Returns a dialog adapter error.
    fn choose_repair(&mut self, invalid: &[LibraryKind]) -> Result<RepairChoice, Self::Error>;

    /// Prepares shared library state before rebuilding indexes.
    ///
    /// # Errors
    ///
    /// Returns a library adapter error.
    fn prepare_rebuild(&mut self) -> Result<(), Self::Error>;

    /// Rebuilds one invalid index. `Ok(false)` is a completed failed rebuild.
    ///
    /// # Errors
    ///
    /// Returns a library adapter error.
    fn rebuild_index(&mut self, location: &LibraryLocation) -> Result<bool, Self::Error>;

    /// Removes the stale index after a completed failed rebuild.
    ///
    /// # Errors
    ///
    /// Returns a file-system adapter error.
    fn remove_stale_index(&mut self, index_file: &Path) -> Result<(), Self::Error>;

    /// Requests process termination.
    ///
    /// # Errors
    ///
    /// Returns a host termination error.
    fn request_termination(&mut self) -> Result<(), Self::Error>;
}

/// Validates and repairs the three startup SPICE library indexes. This ports
/// Ghidra function `FUN_01d7a6c0` at `0x01D7A6C0`.
///
/// # Errors
///
/// Returns the first INI, library, dialog, file-system, or termination adapter
/// error. Earlier changes are not rolled back.
pub fn repair_spice_indexes<Host: SpiceIndexRepairHost>(
    host: &mut Host,
    directories: &LibraryDirectories,
    skip_repair: bool,
) -> Result<SpiceRepairOutcome, Host::Error> {
    if skip_repair {
        return Ok(SpiceRepairOutcome::Skipped);
    }
    let tina_ini = directories.settings.join(TINA_INI_FILE);
    let force_program_rebuild = host.take_force_rebuild_flag(&tina_ini)?;
    let invalid_locations = invalid_spice_locations(host, directories, force_program_rebuild)?;
    if invalid_locations.is_empty() {
        return Ok(SpiceRepairOutcome::Valid);
    }
    repair_invalid_spice_locations(host, invalid_locations)
}

fn invalid_spice_locations<Host: SpiceIndexRepairHost>(
    host: &mut Host,
    directories: &LibraryDirectories,
    force_program_rebuild: bool,
) -> Result<Vec<LibraryLocation>, Host::Error> {
    let mut invalid_locations = Vec::new();
    for location in directories.unique_locations() {
        let valid = host.index_is_valid(&location)?;
        if !valid || (location.kind == LibraryKind::Program && force_program_rebuild) {
            invalid_locations.push(location);
        }
    }
    Ok(invalid_locations)
}

fn repair_invalid_spice_locations<Host: SpiceIndexRepairHost>(
    host: &mut Host,
    invalid_locations: Vec<LibraryLocation>,
) -> Result<SpiceRepairOutcome, Host::Error> {
    let invalid_kinds = invalid_locations
        .iter()
        .map(|location| location.kind)
        .collect::<Vec<_>>();
    match host.choose_repair(&invalid_kinds)? {
        RepairChoice::Continue => Ok(SpiceRepairOutcome::Continued {
            invalid: invalid_kinds,
        }),
        RepairChoice::Terminate => {
            host.request_termination()?;
            Ok(SpiceRepairOutcome::TerminationRequested)
        }
        RepairChoice::Rebuild => rebuild_spice_locations(host, invalid_locations),
    }
}

fn rebuild_spice_locations<Host: SpiceIndexRepairHost>(
    host: &mut Host,
    invalid_locations: Vec<LibraryLocation>,
) -> Result<SpiceRepairOutcome, Host::Error> {
    host.prepare_rebuild()?;
    let mut failed_locations = Vec::new();
    for location in invalid_locations {
        if !host.rebuild_index(&location)? {
            failed_locations.push(location);
        }
    }
    for location in &failed_locations {
        host.remove_stale_index(&location.index_file())?;
    }
    Ok(SpiceRepairOutcome::Rebuilt {
        failed: failed_locations
            .into_iter()
            .map(|location| location.kind)
            .collect(),
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepairPromptMessage {
    Selected(RepairChoice),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepairPrompt {
    invalid: Vec<LibraryKind>,
    pending_choice: Option<RepairChoice>,
}

impl RepairPrompt {
    #[must_use]
    pub const fn new(invalid: Vec<LibraryKind>) -> Self {
        Self {
            invalid,
            pending_choice: None,
        }
    }

    pub const fn update(&mut self, message: RepairPromptMessage) {
        let RepairPromptMessage::Selected(choice) = message;
        self.pending_choice = Some(choice);
    }

    #[must_use]
    pub const fn take_choice(&mut self) -> Option<RepairChoice> {
        self.pending_choice.take()
    }

    #[must_use]
    pub fn view(&self) -> Element<'_, RepairPromptMessage> {
        let invalid = self
            .invalid
            .iter()
            .map(|kind| kind.label())
            .collect::<Vec<_>>()
            .join(", ");
        container(
            column![
                text(format!("SPICE library indexes require repair: {invalid}")),
                row![
                    button("Continue")
                        .on_press(RepairPromptMessage::Selected(RepairChoice::Continue)),
                    button("Rebuild")
                        .on_press(RepairPromptMessage::Selected(RepairChoice::Rebuild)),
                    button("Terminate")
                        .on_press(RepairPromptMessage::Selected(RepairChoice::Terminate)),
                ]
                .spacing(8),
            ]
            .spacing(12),
        )
        .padding(16)
        .width(Length::Fill)
        .into()
    }
}

fn file_dialogs(configuration: &StartupConfiguration) -> Vec<FileDialogConfiguration> {
    let install = &configuration.install_directory;
    let settings = &configuration.settings_directory;
    let user_examples = settings.join("User Examples");
    let product_examples = install.join("Examples");
    let infineon_examples = product_examples.join("Infineon");
    let ti_examples = product_examples.join("Texas Instruments");
    let user_macros = settings.join("Macrolib");
    let product_macros = install.join("Macrolib");
    vec![
        FileDialogConfiguration {
            kind: FileDialogKind::OpenSchematic,
            locations: vec![
                user_examples.clone(),
                infineon_examples.clone(),
                ti_examples.clone(),
                product_examples.clone(),
                user_macros.clone(),
                product_macros.clone(),
            ],
        },
        FileDialogConfiguration {
            kind: FileDialogKind::SaveSchematic,
            locations: vec![
                user_examples.clone(),
                infineon_examples,
                ti_examples,
                product_examples.clone(),
            ],
        },
        FileDialogConfiguration {
            kind: FileDialogKind::OpenMacro,
            locations: vec![user_macros.clone(), product_macros.clone()],
        },
        FileDialogConfiguration {
            kind: FileDialogKind::SaveMacro,
            locations: vec![user_macros, product_macros],
        },
        FileDialogConfiguration {
            kind: FileDialogKind::ImportBackAnnotation,
            locations: vec![user_examples, product_examples],
        },
        FileDialogConfiguration {
            kind: FileDialogKind::ImportPicture,
            locations: Vec::new(),
        },
    ]
}

fn is_back_annotation(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("ban"))
}

#[cfg(test)]
mod application_startup_tests;
