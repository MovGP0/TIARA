pub mod shell;

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use iced::widget::{button, column, row, text, text_input};
use iced::{Element, Task};

pub const TITLE: &str = "LTSpice Import";
pub const SCREENSHOT: &str = "screenshots/LTSpice_Import.png";
pub const FORM_RESOURCE: &str = "LTSpiceImportDlg";

/// `TLTSpiceImportDlg.FormCreate`, which is what the original runs when the
/// window is made.
pub const ORIGINAL_FUNCTION: Option<&str> = Some("01b8fda0");

pub const IMPORT_DIRECTORY_SETTING: &str = "LT_ImportDir";
pub const IMPORT_FILE_SETTING: &str = "LT_ImportFileName";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportError {
    FileNotFound,
    Settings(String),
    Dialog(String),
    Schematic(String),
}

impl fmt::Display for ImportError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FileNotFound => formatter.write_str("File not found"),
            Self::Settings(message) | Self::Dialog(message) | Self::Schematic(message) => {
                formatter.write_str(message)
            }
        }
    }
}

impl std::error::Error for ImportError {}

pub trait UserSettings {
    /// Reads one current-user string setting.
    ///
    /// # Errors
    ///
    /// Returns an error when the settings store cannot complete the read.
    fn read_user_setting(&mut self, name: &str) -> Result<Option<String>, ImportError>;

    /// Attempts to write one current-user string setting.
    ///
    /// The recovered settings writer ignores an unavailable registry branch,
    /// so this operation is deliberately best-effort.
    fn write_user_setting_best_effort(&mut self, name: &str, value: &str);
}

pub trait FileChooser {
    /// Opens a file chooser with an optional initial directory.
    ///
    /// `Ok(None)` is the normal Cancel result.
    ///
    /// # Errors
    ///
    /// Returns an error when the chooser cannot open or read its result.
    fn choose_file(
        &mut self,
        initial_directory: Option<&Path>,
    ) -> Result<Option<PathBuf>, ImportError>;
}

#[derive(Debug, Default)]
pub struct RfdFileChooser;

impl FileChooser for RfdFileChooser {
    fn choose_file(
        &mut self,
        initial_directory: Option<&Path>,
    ) -> Result<Option<PathBuf>, ImportError> {
        let mut dialog = rfd::FileDialog::new();
        if let Some(initial_directory) = initial_directory {
            dialog = dialog.set_directory(initial_directory);
        }
        Ok(dialog.pick_file())
    }
}

pub trait LtspiceSchematicPort {
    fn is_accessible_file(&self, path: &Path) -> bool;

    /// Creates a new active schematic.
    ///
    /// # Errors
    ///
    /// Returns an error when the new schematic cannot be created.
    fn create_new_schematic(&mut self) -> Result<(), ImportError>;

    /// Converts the `LTspice` source into the active schematic.
    ///
    /// # Errors
    ///
    /// Returns an error when parsing or model construction fails.
    fn import_ltspice_source(&mut self, source: &Path) -> Result<(), ImportError>;

    /// Updates the current document path and application caption.
    ///
    /// # Errors
    ///
    /// Returns an error when the document identity cannot be updated.
    fn set_current_document_path(&mut self, path: &Path) -> Result<(), ImportError>;

    /// Assigns the path to the new active document model.
    ///
    /// # Errors
    ///
    /// Returns an error when the active document cannot be updated.
    fn assign_active_document_path(&mut self, path: &Path) -> Result<(), ImportError>;

    /// Invalidates the main schematic view.
    ///
    /// # Errors
    ///
    /// Returns an error when the refresh request cannot be sent.
    fn invalidate_schematic_view(&mut self) -> Result<(), ImportError>;
}

pub trait LtspiceImportServices: UserSettings + LtspiceSchematicPort + Send {}

impl<T> LtspiceImportServices for T where T: UserSettings + LtspiceSchematicPort + Send {}

/// Selects an `LTspice` source and updates the edit value only after acceptance.
///
/// This is the original Rust implementation of Ghidra function `0x01B8FE70`,
/// symbol `FUN_01b8fe70` (`TLTSpiceImportDlg.sbFileOpenClick`).
///
/// The maintained `rfd` crate supplies the native dialog in
/// [`RfdFileChooser`]. The settings and chooser ports keep the accepted and
/// cancelled branches testable without a live window.
///
/// # Errors
///
/// Returns an error from the settings reader or file chooser. The current edit
/// value remains unchanged when either operation fails or the user cancels.
pub fn select_ltspice_source(
    settings: &mut impl UserSettings,
    chooser: &mut impl FileChooser,
    current_file_name: &mut String,
) -> Result<bool, ImportError> {
    let initial_directory = settings
        .read_user_setting(IMPORT_DIRECTORY_SETTING)?
        .map(PathBuf::from);
    let Some(selected) = chooser.choose_file(initial_directory.as_deref())? else {
        return Ok(false);
    };

    *current_file_name = selected.to_string_lossy().into_owned();
    Ok(true)
}

/// Validates and imports an `LTspice` schematic into a new TINA schematic.
///
/// This is the original Rust implementation of Ghidra function `0x01B90000`,
/// symbol `FUN_01b90000` (`TLTSpiceImportDlg.bOKClick`).
///
/// # Errors
///
/// Returns [`ImportError::FileNotFound`] before any later effect when the path
/// is not an accessible non-directory file. Later adapter errors propagate.
/// Completed earlier effects are not rolled back.
pub fn import_ltspice_schematic(
    services: &mut impl LtspiceImportServices,
    source: &Path,
) -> Result<PathBuf, ImportError> {
    if !services.is_accessible_file(source) {
        return Err(ImportError::FileNotFound);
    }

    services.write_user_setting_best_effort(
        IMPORT_DIRECTORY_SETTING,
        &source_directory_setting(source),
    );
    services.write_user_setting_best_effort(IMPORT_FILE_SETTING, &source.to_string_lossy());
    services.create_new_schematic()?;
    services.import_ltspice_source(source)?;

    let document_path = source.with_extension("tsc");
    services.set_current_document_path(&document_path)?;
    services.assign_active_document_path(&document_path)?;
    services.invalidate_schematic_view()?;
    Ok(document_path)
}

/// The recovered one-shot latch that the close query consumes.
///
/// Only the create and close-query handlers reach this latch in the recovered
/// dialog, and both of them clear it. No recovered path sets it, so every
/// recovered close request is allowed. The latch is kept here because the
/// recovered close query still reads it before it clears it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CloseVeto(pub bool);

/// The state the recovered create handler establishes for one dialog session.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportDialogState {
    pub close_veto: CloseVeto,
    /// The recovered per-session path field, which the create handler clears.
    pub staged_source: String,
    /// The file-name edit value.
    pub file_name: String,
}

/// Implements Ghidra function `FUN_01b8fda0` at `0x01B8FDA0`.
///
/// Prepares one dialog session: it clears the close-veto latch, clears the
/// staged source path, and restores the last accepted import path into the
/// file-name edit. A settings read that fails or finds nothing leaves the edit
/// value as designed, which is empty. The handler validates nothing, opens no
/// chooser, and imports nothing.
///
/// # Errors
///
/// Returns the settings adapter error. The latch and the staged path are
/// already cleared when a read fails, so the session still starts closable.
pub fn create_import_dialog_state(
    settings: &mut impl UserSettings,
) -> Result<ImportDialogState, ImportError> {
    let mut state = ImportDialogState::default();
    let restored = settings.read_user_setting(IMPORT_FILE_SETTING)?;
    if let Some(restored) = restored {
        state.file_name = restored;
    }
    Ok(state)
}

/// Implements Ghidra function `FUN_01b8fd80` at `0x01B8FD80`.
///
/// Allows the close only while the one-shot veto latch is clear, then clears
/// the latch so a single veto never blocks a second attempt. The recovered
/// handler checks no file, writes no setting, and shows no message.
pub const fn query_import_dialog_close(state: &mut ImportDialogState) -> bool {
    let can_close = !state.close_veto.0;
    state.close_veto = CloseVeto(false);
    can_close
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum ImportStatus {
    #[default]
    Idle,
    SelectingFile,
    Importing,
    Completed(PathBuf),
    Failed(String),
}

impl ImportStatus {
    const fn is_busy(&self) -> bool {
        matches!(self, Self::SelectingFile | Self::Importing)
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    FileNameChanged(String),
    SelectFilePressed,
    FileSelectionFinished(Result<Option<PathBuf>, ImportError>),
    ImportPressed,
    ImportFinished(Result<PathBuf, ImportError>),
    CancelPressed,
}

#[derive(Debug)]
pub struct Window<S> {
    services: Arc<Mutex<S>>,
    file_name: String,
    status: ImportStatus,
    cancelled: bool,
}

impl<S> Window<S>
where
    S: LtspiceImportServices + 'static,
{
    #[must_use]
    pub fn new(services: S, restored_file_name: impl Into<String>) -> Self {
        Self {
            services: Arc::new(Mutex::new(services)),
            file_name: restored_file_name.into(),
            status: ImportStatus::Idle,
            cancelled: false,
        }
    }

    /// The services the window was given, so the shell can ask them what
    /// the last import left behind.
    #[must_use]
    pub fn services(&self) -> Arc<Mutex<S>> {
        Arc::clone(&self.services)
    }

    #[must_use]
    pub fn file_name(&self) -> &str {
        &self.file_name
    }

    #[must_use]
    pub const fn status(&self) -> &ImportStatus {
        &self.status
    }

    #[must_use]
    pub const fn is_cancelled(&self) -> bool {
        self.cancelled
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::FileNameChanged(value) => {
                self.file_name = value;
                Task::none()
            }
            Message::SelectFilePressed => self.select_file(),
            Message::FileSelectionFinished(result) => {
                self.finish_file_selection(result);
                Task::none()
            }
            Message::ImportPressed => self.start_import(),
            Message::ImportFinished(result) => {
                self.status = match result {
                    Ok(path) => ImportStatus::Completed(path),
                    Err(error) => ImportStatus::Failed(error.to_string()),
                };
                Task::none()
            }
            Message::CancelPressed => {
                self.cancelled = true;
                Task::none()
            }
        }
    }

    fn select_file(&mut self) -> Task<Message> {
        if self.status.is_busy() {
            return Task::none();
        }
        self.status = ImportStatus::SelectingFile;
        let initial_directory = match self.services.lock() {
            Ok(mut services) => services.read_user_setting(IMPORT_DIRECTORY_SETTING),
            Err(error) => Err(ImportError::Settings(error.to_string())),
        };

        Task::perform(
            choose_ltspice_file(initial_directory),
            Message::FileSelectionFinished,
        )
    }

    fn finish_file_selection(&mut self, result: Result<Option<PathBuf>, ImportError>) {
        match result {
            Ok(Some(path)) => {
                self.file_name = path.to_string_lossy().into_owned();
                self.status = ImportStatus::Idle;
            }
            Ok(None) => self.status = ImportStatus::Idle,
            Err(error) => self.status = ImportStatus::Failed(error.to_string()),
        }
    }

    fn start_import(&mut self) -> Task<Message> {
        if self.status.is_busy() {
            return Task::none();
        }
        self.status = ImportStatus::Importing;
        let source = PathBuf::from(&self.file_name);
        let services = Arc::clone(&self.services);

        Task::perform(
            async move {
                let mut services = services
                    .lock()
                    .map_err(|error| ImportError::Schematic(error.to_string()))?;
                import_ltspice_schematic(&mut *services, &source)
            },
            Message::ImportFinished,
        )
    }

    #[must_use]
    pub fn view(&self) -> Element<'_, Message> {
        let busy = self.status.is_busy();
        let select_button = if busy {
            button("Select file")
        } else {
            button("Select file").on_press(Message::SelectFilePressed)
        };
        let import_button = if busy {
            button("OK")
        } else {
            button("OK").on_press(Message::ImportPressed)
        };
        let status = match &self.status {
            ImportStatus::Idle => String::new(),
            ImportStatus::SelectingFile => "Select an LTspice file".to_owned(),
            ImportStatus::Importing => "Import in progress".to_owned(),
            ImportStatus::Completed(path) => format!("Imported as {}", path.display()),
            ImportStatus::Failed(message) => message.clone(),
        };

        column![
            text("LTspice Import"),
            row![
                text("File name:"),
                text_input("", &self.file_name).on_input(Message::FileNameChanged),
                select_button,
            ]
            .spacing(8),
            text("Messages:"),
            text(status),
            row![
                import_button,
                button("Cancel").on_press(Message::CancelPressed),
            ]
            .spacing(8),
        ]
        .spacing(10)
        .into()
    }
}

fn source_directory_setting(source: &Path) -> String {
    let Some(parent) = source
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    else {
        return String::new();
    };
    let mut directory = parent.to_string_lossy().into_owned();
    if !directory.ends_with(['\\', '/']) {
        directory.push(std::path::MAIN_SEPARATOR);
    }
    directory
}

/// The window as the shell holds it: its own services, and nothing typed in
/// it yet.
impl Default for Window<shell::Services> {
    fn default() -> Self {
        Self::new(shell::Services::new(None), String::new())
    }
}

async fn choose_ltspice_file(
    initial_directory: Result<Option<String>, ImportError>,
) -> Result<Option<PathBuf>, ImportError> {
    let initial_directory = initial_directory?.map(PathBuf::from);
    let mut dialog = rfd::AsyncFileDialog::new();
    if let Some(initial_directory) = initial_directory {
        dialog = dialog.set_directory(initial_directory);
    }
    Ok(dialog
        .pick_file()
        .await
        .map(|file| file.path().to_path_buf()))
}

#[cfg(test)]
mod ltspice_import_tests;
