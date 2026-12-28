//! Discovery and non-overwriting library and design migration for earlier TINA installations.

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use tiara_formats::application_paths::{
    MIGRATED_SPICE_FOLDER, catalogue_directory, user_data_directory,
};

const CATALOG_EXTENSIONS: &str = ".ddb;.fpl;.3dl;.tcr";
const SPICE_LIBRARY_EXTENSIONS: &str = ".lib;.tld";
const DESIGN_EXTENSION: &str = ".tsc";
const IMPORT_LOG_NAME: &str = "Library Import.log";
const CATALOG_DATABASE_SUBFOLDER: &str = "DATABASES";
const TINA_HOME_VARIABLE: &str = "TIARA_TINA_HOME";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TinaFolders {
    pub tina: PathBuf,
    pub settings: PathBuf,
    pub catalog: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportRequest {
    pub previous: TinaFolders,
    pub current: TinaFolders,
    pub current_temporary: PathBuf,
    pub current_ini: PathBuf,
    pub catalog_database_subfolder: PathBuf,
    pub include_examples: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportDestination {
    pub folders: TinaFolders,
    pub temporary: PathBuf,
    pub ini: PathBuf,
    pub catalog_database_subfolder: PathBuf,
}

impl ImportDestination {
    #[must_use]
    pub fn standard() -> Self {
        Self::for_tiara_data_directory(&user_data_directory())
    }

    #[must_use]
    pub fn for_tiara_data_directory(data_directory: &Path) -> Self {
        Self {
            folders: TinaFolders {
                tina: std::env::current_exe()
                    .ok()
                    .and_then(|path| path.parent().map(Path::to_path_buf))
                    .unwrap_or_default(),
                settings: data_directory.to_path_buf(),
                catalog: catalogue_directory(data_directory),
            },
            temporary: data_directory.join("Temp"),
            ini: data_directory.join("TINA.INI"),
            catalog_database_subfolder: PathBuf::from(CATALOG_DATABASE_SUBFOLDER),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileSystemEntry {
    pub name: String,
    pub is_directory: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopiedFile {
    pub source: PathBuf,
    pub destination: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportOutcome {
    NothingToCopy,
    Copied {
        files: Vec<CopiedFile>,
        log_path: PathBuf,
        library_rebuild_requested: bool,
    },
}

impl ImportOutcome {
    #[must_use]
    pub fn log_path(&self) -> Option<&Path> {
        match self {
            Self::NothingToCopy => None,
            Self::Copied { log_path, .. } => Some(log_path),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportError {
    operation: &'static str,
    path: PathBuf,
    message: String,
}

impl ImportError {
    fn new(operation: &'static str, path: &Path, error: impl fmt::Display) -> Self {
        Self {
            operation,
            path: path.to_path_buf(),
            message: error.to_string(),
        }
    }
}

impl fmt::Display for ImportError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "Cannot {} {}: {}",
            self.operation,
            self.path.display(),
            self.message
        )
    }
}

impl std::error::Error for ImportError {}

pub trait MigrationHost {
    /// Lists direct children of a directory.
    ///
    /// # Errors
    ///
    /// Returns an error when the directory cannot be enumerated.
    fn read_directory(&self, directory: &Path) -> Result<Vec<FileSystemEntry>, ImportError>;

    fn is_file(&self, path: &Path) -> bool;

    /// Creates a directory and its missing parents.
    ///
    /// # Errors
    ///
    /// Returns an error when the directory cannot be created.
    fn create_directory_all(&mut self, directory: &Path) -> Result<(), ImportError>;

    /// Copies one complete file.
    ///
    /// # Errors
    ///
    /// Returns an error when the file cannot be copied.
    fn copy_file(&mut self, source: &Path, destination: &Path) -> Result<(), ImportError>;

    /// Saves the import log.
    ///
    /// # Errors
    ///
    /// Returns an error when the log cannot be saved.
    fn save_log(&mut self, path: &Path, lines: &[String]) -> Result<(), ImportError>;

    /// Requests a TINA library rebuild.
    ///
    /// # Errors
    ///
    /// Returns an error when the setting cannot be saved.
    fn request_library_rebuild(&mut self, ini_path: &Path) -> Result<(), ImportError>;

    /// Opens the import log in Notepad.
    ///
    /// # Errors
    ///
    /// Returns an error when Notepad cannot be started.
    fn open_log(&mut self, path: &Path) -> Result<(), ImportError>;
}

#[derive(Debug, Default)]
pub struct StandardMigrationHost;

impl MigrationHost for StandardMigrationHost {
    fn read_directory(&self, directory: &Path) -> Result<Vec<FileSystemEntry>, ImportError> {
        let entries = match fs::read_dir(directory) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(ImportError::new("read directory", directory, error)),
        };

        entries
            .map(|entry| {
                let entry = entry
                    .map_err(|error| ImportError::new("read directory entry", directory, error))?;
                let file_type = entry.file_type().map_err(|error| {
                    ImportError::new("read directory entry type", &entry.path(), error)
                })?;
                Ok(FileSystemEntry {
                    name: entry.file_name().to_string_lossy().into_owned(),
                    is_directory: file_type.is_dir(),
                })
            })
            .collect()
    }

    fn is_file(&self, path: &Path) -> bool {
        path.is_file()
    }

    fn create_directory_all(&mut self, directory: &Path) -> Result<(), ImportError> {
        fs::create_dir_all(directory)
            .map_err(|error| ImportError::new("create directory", directory, error))
    }

    fn copy_file(&mut self, source: &Path, destination: &Path) -> Result<(), ImportError> {
        let mut input = fs::File::open(source)
            .map_err(|error| ImportError::new("open source file", source, error))?;
        let mut output = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(destination)
            .map_err(|error| ImportError::new("create imported file", destination, error))?;
        let copied = io::copy(&mut input, &mut output);
        drop(output);
        if let Err(error) = copied {
            let _ = fs::remove_file(destination);
            return Err(ImportError::new("copy file to", destination, error));
        }
        Ok(())
    }

    fn save_log(&mut self, path: &Path, lines: &[String]) -> Result<(), ImportError> {
        fs::write(path, lines.join("\r\n"))
            .map_err(|error| ImportError::new("save log", path, error))
    }

    fn request_library_rebuild(&mut self, ini_path: &Path) -> Result<(), ImportError> {
        let contents = match fs::read_to_string(ini_path) {
            Ok(contents) => contents,
            Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
            Err(error) => return Err(ImportError::new("read settings", ini_path, error)),
        };
        let updated = set_ini_boolean(&contents, "Analysis Setup", "ForceReBuildLibrary", true);
        fs::write(ini_path, updated)
            .map_err(|error| ImportError::new("save settings", ini_path, error))
    }

    fn open_log(&mut self, path: &Path) -> Result<(), ImportError> {
        Command::new("notepad.exe")
            .arg(path)
            .spawn()
            .map(|_| ())
            .map_err(|error| ImportError::new("open log", path, error))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanRequest {
    pub source_root: PathBuf,
    pub extension_filter: String,
    pub destination_template: String,
    pub recursive: bool,
}

/// Configures one inventory scan and delegates discovery to the collector.
///
/// This is the original Rust implementation of Ghidra function `0x01C46ED0`,
/// symbol `FUN_01c46ed0`.
///
/// # Errors
///
/// Returns an error when the host cannot enumerate a scanned directory.
pub fn scan_import_inventory(
    host: &impl MigrationHost,
    request: &ScanRequest,
    output: &mut Vec<String>,
) -> Result<(), ImportError> {
    collect_import_candidates(host, request, Path::new(""), output)
}

/// Collects unique import paths from one directory tree.
///
/// This is the original Rust implementation of Ghidra function `0x01C469C0`,
/// symbol `FUN_01c469c0`.
///
/// Matching is case-insensitive. A matching TSC file also adds its TPC
/// companion when the companion exists.
///
/// # Errors
///
/// Returns an error when the host cannot enumerate a scanned directory.
pub fn collect_import_candidates(
    host: &impl MigrationHost,
    request: &ScanRequest,
    relative_directory: &Path,
    output: &mut Vec<String>,
) -> Result<(), ImportError> {
    let source_directory = request.source_root.join(relative_directory);
    let entries = host.read_directory(&source_directory)?;

    for entry in entries {
        // Inventory paths use backslashes as separators even on other hosts.
        if matches!(entry.name.as_str(), "." | "..") || entry.name.contains(['/', '\\', ':']) {
            continue;
        }
        if entry.is_directory {
            if request.recursive {
                collect_import_candidates(
                    host,
                    request,
                    &relative_directory.join(&entry.name),
                    output,
                )?;
            }
            continue;
        }

        let extension = normalized_extension(&entry.name);
        if extension_filter_matches(&request.extension_filter, extension.as_deref()) {
            add_unique_inventory_path(
                output,
                inventory_path(
                    &request.destination_template,
                    relative_directory,
                    &entry.name,
                ),
            );
        }

        if extension.as_deref() == Some(DESIGN_EXTENSION) {
            let companion_name = replace_extension(&entry.name, "tpc");
            let companion_source = source_directory.join(&companion_name);
            if host.is_file(&companion_source) {
                add_unique_inventory_path(
                    output,
                    inventory_path(
                        &request.destination_template,
                        relative_directory,
                        &companion_name,
                    ),
                );
            }
        }
    }

    Ok(())
}

/// Expands a supported leading folder token in an inventory path.
///
/// This is the original Rust implementation of Ghidra function `0x01C470B0`,
/// symbol `FUN_01c470b0`.
#[must_use]
pub fn expand_inventory_path(path: &str, folders: &TinaFolders) -> PathBuf {
    for (token, root) in [
        ("<TINADIR>", &folders.tina),
        ("<SETTINGSDIR>", &folders.settings),
        ("<CATALOGDIR>", &folders.catalog),
    ] {
        if path
            .get(..token.len())
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case(token))
        {
            return append_inventory_tail(root, &path[token.len()..]);
        }
    }

    PathBuf::from(path)
}

/// Imports missing files from an earlier installation.
///
/// This is the original Rust implementation of Ghidra function `0x01C454F0`,
/// symbol `FUN_01c454f0` (`TfrmSelectTinaFolder.btnOKClick`).
///
/// The implementation uses `std::fs` through [`MigrationHost`]. This keeps
/// filesystem, settings, and process effects replaceable for focused tests.
///
/// # Errors
///
/// Returns the first scan, directory, copy, settings, or log error. Files that
/// were copied before an error are not rolled back.
pub fn import_missing_files(
    host: &mut impl MigrationHost,
    request: &ImportRequest,
) -> Result<ImportOutcome, ImportError> {
    let source_inventory = build_inventory(host, request, &request.previous)?;
    let destination_inventory = build_inventory(host, request, &request.current)?;
    let mut copied_files = Vec::new();
    let mut log_lines = Vec::new();
    let mut library_rebuild_requested = false;

    for inventory_entry in source_inventory {
        if contains_inventory_path(&destination_inventory, &inventory_entry) {
            continue;
        }

        let source = expand_inventory_path(&inventory_entry, &request.previous);
        let destination = expand_inventory_path(&inventory_entry, &request.current);
        if let Some(parent) = destination.parent() {
            host.create_directory_all(parent)?;
        }
        host.copy_file(&source, &destination)?;

        library_rebuild_requested |= destination
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extension.eq_ignore_ascii_case("lib"));
        log_lines.push(format!(
            "File copied: {} -> {}",
            source.display(),
            destination.display()
        ));
        copied_files.push(CopiedFile {
            source,
            destination,
        });
    }

    if copied_files.is_empty() {
        return Ok(ImportOutcome::NothingToCopy);
    }

    if library_rebuild_requested {
        if let Some(parent) = request.current_ini.parent() {
            host.create_directory_all(parent)?;
        }
        host.request_library_rebuild(&request.current_ini)?;
    }
    let log_path = request.current_temporary.join(IMPORT_LOG_NAME);
    host.create_directory_all(&request.current_temporary)?;
    host.save_log(&log_path, &log_lines)?;

    Ok(ImportOutcome::Copied {
        files: copied_files,
        log_path,
        library_rebuild_requested,
    })
}

/// Opens a completed import log only after an affirmative answer.
///
/// # Errors
///
/// Returns an error when the host cannot open the log.
pub fn open_import_log(
    host: &mut impl MigrationHost,
    outcome: &ImportOutcome,
    answer_yes: bool,
) -> Result<(), ImportError> {
    if answer_yes && let Some(path) = outcome.log_path() {
        host.open_log(path)?;
    }
    Ok(())
}

fn build_inventory(
    host: &impl MigrationHost,
    request: &ImportRequest,
    folders: &TinaFolders,
) -> Result<Vec<String>, ImportError> {
    let mut output = Vec::new();
    let catalog_database_template = inventory_join(
        "<CATALOGDIR>",
        &request.catalog_database_subfolder.to_string_lossy(),
    );
    let scans = [
        ScanRequest {
            source_root: folders.catalog.clone(),
            extension_filter: CATALOG_EXTENSIONS.to_owned(),
            destination_template: "<CATALOGDIR>".to_owned(),
            recursive: false,
        },
        ScanRequest {
            source_root: folders.catalog.join(&request.catalog_database_subfolder),
            extension_filter: ".pdb".to_owned(),
            destination_template: catalog_database_template,
            recursive: false,
        },
        ScanRequest {
            source_root: folders.catalog.join(MIGRATED_SPICE_FOLDER),
            extension_filter: SPICE_LIBRARY_EXTENSIONS.to_owned(),
            destination_template: inventory_join("<CATALOGDIR>", MIGRATED_SPICE_FOLDER),
            recursive: false,
        },
    ];
    for scan in scans {
        scan_import_inventory(host, &scan, &mut output)?;
    }
    if request.include_examples {
        scan_import_inventory(
            host,
            &ScanRequest {
                source_root: folders.settings.join("User Examples"),
                extension_filter: DESIGN_EXTENSION.to_owned(),
                destination_template: "<SETTINGSDIR>\\User Examples".to_owned(),
                recursive: true,
            },
            &mut output,
        )?;
    }
    Ok(output)
}

fn normalized_extension(file_name: &str) -> Option<String> {
    let extension = Path::new(file_name).extension()?.to_str()?;
    let extension = format!(".{extension}").to_lowercase();
    (extension.chars().count() == 4).then_some(extension)
}

fn extension_filter_matches(filter: &str, extension: Option<&str>) -> bool {
    extension.is_some_and(|extension| {
        filter
            .split(';')
            .any(|candidate| candidate.eq_ignore_ascii_case(extension))
    })
}

fn replace_extension(file_name: &str, extension: &str) -> String {
    let mut path = PathBuf::from(file_name);
    path.set_extension(extension);
    path.to_string_lossy().into_owned()
}

fn inventory_path(template: &str, relative_directory: &Path, file_name: &str) -> String {
    let relative = relative_directory.to_string_lossy();
    inventory_join(&inventory_join(template, &relative), file_name)
}

fn inventory_join(left: &str, right: &str) -> String {
    let right = right.trim_matches(['\\', '/']);
    if right.is_empty() {
        return left.trim_end_matches(['\\', '/']).to_owned();
    }
    format!("{}\\{right}", left.trim_end_matches(['\\', '/']))
}

fn add_unique_inventory_path(output: &mut Vec<String>, candidate: String) {
    if !contains_inventory_path(output, &candidate) {
        output.push(candidate);
    }
}

fn contains_inventory_path(inventory: &[String], candidate: &str) -> bool {
    inventory
        .iter()
        .any(|item| item.to_lowercase() == candidate.to_lowercase())
}

fn append_inventory_tail(root: &Path, tail: &str) -> PathBuf {
    tail.trim_start_matches(['\\', '/'])
        .split(['\\', '/'])
        .filter(|component| !component.is_empty())
        .fold(root.to_path_buf(), |path, component| path.join(component))
}

fn set_ini_boolean(contents: &str, section: &str, key: &str, value: bool) -> String {
    let mut lines: Vec<String> = contents.lines().map(str::to_owned).collect();
    let section_header = format!("[{section}]");
    let setting = format!("{key}={value}");
    let section_start = lines
        .iter()
        .position(|line| line.trim().eq_ignore_ascii_case(&section_header));

    if let Some(section_start) = section_start {
        let section_end = lines[section_start + 1..]
            .iter()
            .position(|line| {
                let line = line.trim();
                line.starts_with('[') && line.ends_with(']')
            })
            .map_or(lines.len(), |offset| section_start + 1 + offset);
        if let Some(key_index) = lines[section_start + 1..section_end]
            .iter()
            .position(|line| {
                line.split_once('=')
                    .is_some_and(|(name, _)| name.trim().eq_ignore_ascii_case(key))
            })
        {
            lines[section_start + 1 + key_index] = setting;
        } else {
            lines.insert(section_end, setting);
        }
    } else {
        if !lines.is_empty() && !lines.last().is_some_and(String::is_empty) {
            lines.push(String::new());
        }
        lines.push(section_header);
        lines.push(setting);
    }

    let mut output = lines.join("\r\n");
    output.push_str("\r\n");
    output
}

/// The lowest installation version the browse row accepts.
pub const MINIMUM_INSTALLATION_VERSION: i32 = 8;

/// The executable the browse row requires inside a chosen folder.
pub const TINA_EXECUTABLE: &str = "tina.exe";

/// The setup file and key the browse row reads the program folder from.
pub const SETUP_FILE: &str = "setup.ini";
pub const SETUP_SECTION: &str = "Setup Settings";
pub const PROGRAM_FOLDER_KEY: &str = "Program Folder";

/// The registry location and values the browse row reads afterwards.
pub const REGISTRY_ROOT: &str = r"\SOFTWARE\DesignSoft\";
pub const SETTINGS_DIR_VALUE: &str = "SettingsDir";
pub const CATALOG_DIR_VALUE: &str = "CatalogDir";

/// The hint timing the installed-list hint handler assigns.
pub const INSTALLED_LIST_HINT_TIMING: u32 = 100;

/// The localized caption that marks the list's browse row.
pub const BROWSE_ROW_CAPTION_KEY: &str = "d.SelectTinaFolder_sBrowseTina";

/// The separators the browse row builds its detail line with.
///
/// Neither was recovered as a literal, so the caller supplies both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DetailSeparators {
    /// Joins the chosen folder to itself in the first detail line.
    pub folder: char,
    /// Joins the registry directories onto the detail line.
    pub registry: char,
    /// Ends the visible part of a detail line for the hint.
    pub hint_terminator: char,
}

pub trait InstalledListTeardownHost {
    /// Releases the private detail list.
    fn release_detail_list(&mut self);
}

/// Implements Ghidra function `FUN_01c44fe0` at `0x01C44FE0`.
///
/// Releases the private detail list that backs the installed-installation
/// hints. The recovered handler does nothing else, so a chosen folder that the
/// caller has not already read is lost with the form.
pub fn destroy_installed_list(host: &mut impl InstalledListTeardownHost) {
    host.release_detail_list();
}

pub trait TinaFolderBrowseHost {
    /// Opens the folder picker. `None` is the recovered cancel result.
    fn choose_folder(&mut self) -> Option<String>;

    /// Reports whether the folder holds the required executable.
    fn has_tina_executable(&mut self, folder: &str) -> bool;

    /// The installation version found in one folder.
    fn installation_version(&mut self, folder: &str) -> i32;

    /// Reads the program folder from the chosen installation's setup file.
    fn read_program_folder(&mut self, folder: &str) -> String;

    /// The folder this application is running from.
    fn current_folder(&mut self) -> String;

    fn set_last_row(&mut self, folder: &str);

    fn last_detail(&mut self) -> String;

    fn set_last_detail(&mut self, detail: &str);

    /// Reads the two directory values under the `DesignSoft` program folder.
    fn read_registry_directories(&mut self, program_folder: &str) -> Option<(String, String)>;
}

/// The outcome of one browse-row double-click.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BrowseOutcome {
    /// The double-click was not on the browse row.
    NotBrowseRow,
    /// The user cancelled the folder picker.
    Cancelled,
    /// The chosen folder is the one already running, so nothing was added.
    AlreadyCurrent(String),
    /// The chosen folder replaced the browse row.
    Chosen(String),
}

/// Implements Ghidra function `FUN_01c45000` at `0x01C45000`.
///
/// Lets the user point at another installation from the list's last row.
///
/// Only that last row browses; every other row is a listed installation and is
/// left alone. The picker repeats until the user cancels or picks a folder that
/// both holds the required executable and reports at least the recovered
/// minimum version, so an unsuitable folder silently re-opens the picker rather
/// than reporting an error.
///
/// The program folder is read from the chosen installation's setup file even
/// when the folder turns out to be the one already running; only a different
/// folder replaces the browse row, builds its detail line, and appends the two
/// registry directories when that key opens.
///
/// The recovered handler creates its registry reader before the comparison and
/// never destroys it, which this port keeps out of the model by leaving the
/// reader entirely behind the adapter.
pub fn browse_for_installation(
    is_browse_row: bool,
    separators: DetailSeparators,
    host: &mut impl TinaFolderBrowseHost,
) -> BrowseOutcome {
    if !is_browse_row {
        return BrowseOutcome::NotBrowseRow;
    }

    let folder = loop {
        let Some(candidate) = host.choose_folder() else {
            return BrowseOutcome::Cancelled;
        };
        if host.has_tina_executable(&candidate)
            && host.installation_version(&candidate) >= MINIMUM_INSTALLATION_VERSION
        {
            break candidate;
        }
    };

    let program_folder = host.read_program_folder(&folder);
    if folder == host.current_folder() {
        return BrowseOutcome::AlreadyCurrent(folder);
    }

    host.set_last_row(&folder);
    host.set_last_detail(&format!("{folder}{}{folder}", separators.folder));

    if let Some((settings_dir, catalog_dir)) = host.read_registry_directories(&program_folder) {
        let detail = host.last_detail();
        host.set_last_detail(&format!(
            "{detail}{0}{settings_dir}{0}{catalog_dir}",
            separators.registry
        ));
    }

    BrowseOutcome::Chosen(folder)
}

/// Implements Ghidra function `FUN_01c466d0` at `0x01C466D0`.
///
/// Keeps the accept button in step with the list selection.
///
/// Any listed installation enables it immediately. The browse row enables it
/// only once its text is no longer the localized browse caption, which is how a
/// folder the user has actually picked becomes acceptable while an untouched
/// browse row stays rejected.
#[must_use]
pub fn installed_list_accept_enabled(
    selected_index: usize,
    row_count: usize,
    last_row_text: &str,
    browse_caption: &str,
) -> bool {
    if row_count == 0 {
        return false;
    }
    if selected_index + 1 < row_count {
        return true;
    }
    last_row_text != browse_caption
}

pub trait InstalledListHintHost {
    /// The list row under the cursor.
    fn row_at_cursor(&mut self) -> Option<usize>;

    fn row_count(&mut self) -> usize;

    /// The detail line stored for one row.
    fn detail_line(&mut self, index: usize) -> String;
}

/// One hint request the installed list answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledListHint {
    pub text: String,
    pub timing: u32,
    pub show: bool,
}

/// Implements Ghidra function `FUN_01c46880` at `0x01C46880`.
///
/// Shows the stored detail line of the installation under the cursor, cut off
/// at the recovered terminator so only its visible part appears.
///
/// The browse row and empty space show no hint at all, which is why hovering
/// the last row never displays a stale detail line from a previous pick.
pub fn resolve_installed_list_hint(
    separators: DetailSeparators,
    host: &mut impl InstalledListHintHost,
) -> InstalledListHint {
    let hidden = InstalledListHint {
        text: String::new(),
        timing: 0,
        show: false,
    };

    let Some(index) = host.row_at_cursor() else {
        return hidden;
    };
    let row_count = host.row_count();
    if row_count == 0 || index + 1 >= row_count {
        return hidden;
    }

    let detail = host.detail_line(index);
    let text = detail
        .split(separators.hint_terminator)
        .next()
        .unwrap_or_default()
        .to_owned();
    InstalledListHint {
        text,
        timing: INSTALLED_LIST_HINT_TIMING,
        show: true,
    }
}

/// The registry key the installed-programs list lives under.
///
/// The `Wow6432Node` in the path is the 32-bit view, which is where a 32-bit
/// installer records itself on a 64-bit machine — so this finds the other
/// installations whatever the running build is.
pub const UNINSTALL_KEY: &str = r"SOFTWARE\Wow6432Node\Microsoft\Windows\CurrentVersion\Uninstall";

/// The value naming the product an uninstall entry belongs to.
pub const PRODUCT_GUID_VALUE: &str = "ProductGuid";
/// The value holding an entry's display name.
pub const DISPLAY_NAME_VALUE: &str = "DisplayName";
/// The value holding where it was installed.
pub const INSTALL_LOCATION_VALUE: &str = "InstallLocation";
/// The read access the registry is opened with.
pub const REGISTRY_READ_ACCESS: u32 = 0x0002_0019;

/// The product identifiers this build recognises as its own family.
///
/// Part of Ghidra function `FUN_01c44300` at `0x01C44300`.
///
/// Each release registers a different one, so the list is what decides which
/// versions can be imported from; an installation of a version newer than
/// this build is simply not seen.
pub const PRODUCT_GUIDS: [&str; 7] = [
    "{3D7D43D0-A5EE-4972-92DB-CD32A40A4976}",
    "{C9AF7B6C-A0FA-46D8-85CB-A0B418773659}",
    "{43FA4B8E-8906-43CC-95C7-1D3F7CE27F9E}",
    "{06E2580F-7A30-4FF6-9ACF-A9876F10D3F8}",
    "{96EECE06-DFF8-40BF-9EE3-99F445EB3D0A}",
    "{8BCACB8B-E2DA-4870-AEEC-300A52E50C65}",
    "{B1EC34D8-D2D6-4846-A58D-ED9F451527B4}",
];

/// Whether one uninstall entry belongs to this product family.
///
/// Part of Ghidra function `FUN_01c44300` at `0x01C44300`.
#[must_use]
pub fn is_known_product(guid: &str) -> bool {
    PRODUCT_GUIDS.contains(&guid)
}

/// One installation the dialog found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Installation {
    /// The name shown in the list.
    pub display_name: String,
    /// Where it was installed.
    pub install_location: String,
    /// Its own registry folder, read out of its `setup.ini`.
    pub program_folder: String,
    /// Where it keeps its settings, when the per-user key says.
    pub settings_dir: Option<String>,
    /// Where it keeps its catalogs.
    pub catalog_dir: Option<String>,
}

impl Installation {
    #[must_use]
    pub fn hint(&self) -> String {
        let mut paths = vec![self.install_location.as_str()];
        if let Some(settings) = self.settings_dir.as_deref() {
            paths.push(settings);
        }
        if let Some(catalog) = self.catalog_dir.as_deref() {
            paths.push(catalog);
        }
        paths.join("\n")
    }

    #[must_use]
    pub fn import_request(
        &self,
        destination: &ImportDestination,
        include_examples: bool,
    ) -> Option<ImportRequest> {
        Some(ImportRequest {
            previous: TinaFolders {
                tina: PathBuf::from(&self.install_location),
                settings: PathBuf::from(self.settings_dir.as_ref()?),
                catalog: PathBuf::from(self.catalog_dir.as_ref()?),
            },
            current: destination.folders.clone(),
            current_temporary: destination.temporary.clone(),
            current_ini: destination.ini.clone(),
            catalog_database_subfolder: destination.catalog_database_subfolder.clone(),
            include_examples,
        })
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct SetupDetails {
    program_folder: String,
    settings_directory: Option<String>,
    catalog_directory: Option<String>,
    display_name: Option<String>,
}

fn setup_details(installation: &Path) -> Option<SetupDetails> {
    let contents = fs::read_to_string(installation.join(SETUP_FILE)).ok()?;
    Some(SetupDetails {
        program_folder: setup_value(&contents, PROGRAM_FOLDER_KEY).unwrap_or_default(),
        settings_directory: setup_value(&contents, "Settings Folder"),
        catalog_directory: setup_value(&contents, "Shared Catalog Folder"),
        display_name: setup_value(&contents, "Start Menu Folder"),
    })
}

fn setup_value(contents: &str, key: &str) -> Option<String> {
    let mut in_setup = false;
    for line in contents.lines() {
        let line = line.trim();
        if line.starts_with('[') && line.ends_with(']') {
            in_setup = line[1..line.len() - 1].eq_ignore_ascii_case(SETUP_SECTION);
            continue;
        }
        if in_setup
            && let Some((name, value)) = line.split_once('=')
            && name.trim().eq_ignore_ascii_case(key)
        {
            let value = value.trim();
            if !value.is_empty() {
                return Some(value.to_owned());
            }
        }
    }
    None
}

/// `FUN_01c46f50` checks the executable's fixed file version. Read the PE
/// resources as data, including when browsing a Windows installation on Unix.
fn executable_major_version(path: &Path) -> Option<i32> {
    use std::io::Read;

    const MAX_IMAGE_BYTES: u64 = 256 * 1024 * 1024;
    const FIXED_FILE_SIGNATURE: u32 = 0xfeef_04bd;
    let file = fs::File::open(path).ok()?;
    let metadata = file.metadata().ok()?;
    if !metadata.is_file() || metadata.len() > MAX_IMAGE_BYTES {
        return None;
    }
    let mut image = Vec::new();
    image
        .try_reserve_exact(usize::try_from(metadata.len()).ok()?)
        .ok()?;
    file.take(metadata.len()).read_to_end(&mut image).ok()?;
    let pe = pelite::PeFile::from_bytes(&image).ok()?;
    let fixed = pe.resources().ok()?.version_info().ok()?.fixed()?;
    (fixed.dwSignature == FIXED_FILE_SIGNATURE).then_some(i32::from(fixed.dwFileVersion.Major))
}

fn same_folder(left: &Path, right: &Path) -> bool {
    left.to_string_lossy()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .eq_ignore_ascii_case(
            right
                .to_string_lossy()
                .replace('/', "\\")
                .trim_end_matches('\\'),
        )
}

#[derive(Debug, PartialEq, Eq)]
pub enum InstallationPick {
    Retry,
    AlreadyCurrent,
    Chosen(Installation),
}

/// A current-folder pick ends the dialog loop without changing the browse row.
#[must_use]
pub fn check_installation_folder(folder: &Path, current: &Path) -> InstallationPick {
    if same_folder(folder, current) || same_file::is_same_file(folder, current).unwrap_or(false) {
        return InstallationPick::AlreadyCurrent;
    }
    let executable = folder.join(TINA_EXECUTABLE);
    if !executable.is_file()
        || executable_major_version(&executable)
            .is_none_or(|major| major < MINIMUM_INSTALLATION_VERSION)
    {
        return InstallationPick::Retry;
    }
    let details = setup_details(folder).unwrap_or_default();
    let display_name = details
        .display_name
        .unwrap_or_else(|| folder.to_string_lossy().into_owned());
    let mut installation = Installation {
        display_name,
        install_location: folder.to_string_lossy().into_owned(),
        program_folder: details.program_folder,
        settings_dir: details.settings_directory,
        catalog_dir: details.catalog_directory,
    };
    if !installation.program_folder.is_empty() {
        let mut host = StandardInstallationScanHost::default();
        installation.settings_dir = host
            .user_value(&installation.program_folder, SETTINGS_DIR_VALUE)
            .or(installation.settings_dir);
        installation.catalog_dir = host
            .user_value(&installation.program_folder, CATALOG_DIR_VALUE)
            .or(installation.catalog_dir);
    }
    InstallationPick::Chosen(installation)
}

#[must_use]
pub fn installation_from_folder(folder: &Path, current: &Path) -> Option<Installation> {
    match check_installation_folder(folder, current) {
        InstallationPick::Chosen(installation) => Some(installation),
        InstallationPick::AlreadyCurrent | InstallationPick::Retry => None,
    }
}

#[must_use]
pub fn standard_installations() -> Vec<Installation> {
    let mut host = StandardInstallationScanHost::default();
    let current = PathBuf::from(host.current_install_location());
    let mut installations = discover_installations(&mut host);
    for installation in host.detected_installations() {
        if !installations.iter().any(|candidate| {
            same_folder(
                Path::new(&candidate.install_location),
                Path::new(&installation.install_location),
            )
        }) {
            installations.push(installation);
        }
    }
    if let Some(folder) = std::env::var_os(TINA_HOME_VARIABLE).map(PathBuf::from)
        && let Some(installation) = installation_from_folder(&folder, &current)
        && !installations.iter().any(|candidate| {
            same_folder(
                Path::new(&candidate.install_location),
                Path::new(&installation.install_location),
            )
        })
    {
        installations.push(installation);
    }
    installations
}

#[cfg(windows)]
#[derive(Debug, Default)]
struct StandardInstallationScanHost {
    setup_by_program: std::collections::HashMap<String, SetupDetails>,
}

#[cfg(windows)]
impl StandardInstallationScanHost {
    fn detected_installations(&mut self) -> Vec<Installation> {
        let current = PathBuf::from(self.current_install_location());
        let mut installations = Vec::new();
        for entry in self.uninstall_entries() {
            let Some(display_name) = self.uninstall_value(&entry, DISPLAY_NAME_VALUE) else {
                continue;
            };
            if !display_name.to_ascii_lowercase().contains("tina") {
                continue;
            }
            let Some(location) = self.uninstall_value(&entry, INSTALL_LOCATION_VALUE) else {
                continue;
            };
            let Some(mut installation) = installation_from_folder(Path::new(&location), &current)
            else {
                continue;
            };
            installation.display_name = display_name;
            installations.push(installation);
        }
        installations
    }
}

#[cfg(windows)]
impl InstallationScanHost for StandardInstallationScanHost {
    fn uninstall_entries(&mut self) -> Vec<String> {
        use winreg::RegKey;
        use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ};

        RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey_with_flags(UNINSTALL_KEY, KEY_READ)
            .ok()
            .map_or_default(|key| key.enum_keys().filter_map(Result::ok).collect())
    }

    fn uninstall_value(&mut self, entry: &str, value: &str) -> Option<String> {
        use winreg::RegKey;
        use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ};

        let path = format!(r"{UNINSTALL_KEY}\{entry}");
        RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey_with_flags(path, KEY_READ)
            .ok()?
            .get_value(value)
            .ok()
    }

    fn program_folder(&mut self, install_location: &str) -> String {
        let details = setup_details(Path::new(install_location)).unwrap_or_default();
        let program_folder = details.program_folder.clone();
        self.setup_by_program
            .insert(program_folder.clone(), details);
        program_folder
    }

    fn current_install_location(&mut self) -> String {
        std::env::current_exe()
            .ok()
            .and_then(|path| path.parent().map(Path::to_path_buf))
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    }

    fn user_value(&mut self, program_folder: &str, value: &str) -> Option<String> {
        use winreg::RegKey;
        use winreg::enums::{HKEY_CURRENT_USER, KEY_READ};

        let path = format!(r"SOFTWARE\DesignSoft\{program_folder}");
        let registry_value = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(path, KEY_READ)
            .ok()
            .and_then(|key| key.get_value(value).ok());
        registry_value.or_else(|| {
            let details = self.setup_by_program.get(program_folder)?;
            match value {
                SETTINGS_DIR_VALUE => details.settings_directory.clone(),
                CATALOG_DIR_VALUE => details.catalog_directory.clone(),
                _ => None,
            }
        })
    }
}

#[cfg(not(windows))]
#[derive(Debug, Default)]
struct StandardInstallationScanHost;

#[cfg(not(windows))]
impl StandardInstallationScanHost {
    fn detected_installations(&mut self) -> Vec<Installation> {
        Vec::new()
    }
}

#[cfg(not(windows))]
impl InstallationScanHost for StandardInstallationScanHost {
    fn uninstall_entries(&mut self) -> Vec<String> {
        Vec::new()
    }

    fn uninstall_value(&mut self, _entry: &str, _value: &str) -> Option<String> {
        None
    }

    fn program_folder(&mut self, install_location: &str) -> String {
        setup_details(Path::new(install_location))
            .map_or_else(String::new, |details| details.program_folder)
    }

    fn current_install_location(&mut self) -> String {
        std::env::current_exe()
            .ok()
            .and_then(|path| path.parent().map(Path::to_path_buf))
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    }

    fn user_value(&mut self, _program_folder: &str, _value: &str) -> Option<String> {
        None
    }
}

/// What discovering installations needs from the machine.
pub trait InstallationScanHost {
    /// The uninstall entries to look at.
    fn uninstall_entries(&mut self) -> Vec<String>;

    /// One value of one uninstall entry.
    fn uninstall_value(&mut self, entry: &str, value: &str) -> Option<String>;

    /// The program folder an installation records in its own `setup.ini`.
    fn program_folder(&mut self, install_location: &str) -> String;

    /// Where this build is installed, which is the one not offered.
    fn current_install_location(&mut self) -> String;

    /// One per-user value for one program folder, or `None` when the key is
    /// not there.
    fn user_value(&mut self, program_folder: &str, value: &str) -> Option<String>;
}

/// Implements Ghidra function `FUN_01c44300` at `0x01C44300`.
///
/// Handles `frmSelectTinaFolder.OnCreate`.
///
/// Finds the other installations of this product on the machine.
///
/// The dialog exists to import settings from a previous version, so the
/// installation that is *running* is deliberately left out — offering it
/// would mean importing a copy of what the user already has. Everything else
/// that registered one of the known product identifiers is offered.
///
/// Each installation is found in two places. The machine-wide uninstall entry
/// gives its name and where it lives; its own `setup.ini` then names the
/// registry folder under which the *user's* copy of that installation records
/// where it keeps settings and catalogs. So a per-machine install and a
/// per-user configuration are stitched together, which is why the folders
/// cannot simply be derived from the install path.
///
/// The recovered handler carries one defect this port keeps: the flag saying
/// an installation was accepted is not cleared between entries, so an
/// unrecognised entry following an accepted one re-runs the per-user lookup
/// with the previous entry's folder and appends its directories to the
/// previous installation a second time. [`Installation::settings_dir`] is
/// therefore written from whichever entry last ran that lookup.
#[must_use]
pub fn discover_installations(host: &mut impl InstallationScanHost) -> Vec<Installation> {
    let current = host.current_install_location();
    let mut found: Vec<Installation> = Vec::new();
    let mut accepted = false;
    let mut program_folder = String::new();

    for entry in host.uninstall_entries() {
        let recognised = host
            .uninstall_value(&entry, PRODUCT_GUID_VALUE)
            .is_some_and(|guid| is_known_product(&guid));

        if recognised {
            let display_name = host
                .uninstall_value(&entry, DISPLAY_NAME_VALUE)
                .unwrap_or_default();
            let install_location = host
                .uninstall_value(&entry, INSTALL_LOCATION_VALUE)
                .unwrap_or_default();
            program_folder = host.program_folder(&install_location);

            accepted = install_location != current;
            if accepted {
                found.push(Installation {
                    display_name,
                    install_location,
                    program_folder: program_folder.clone(),
                    settings_dir: None,
                    catalog_dir: None,
                });
            }
        }

        // The flag is not reset for an unrecognised entry, so this runs again
        // for the one after an accepted installation.
        if accepted {
            let settings = host.user_value(&program_folder, SETTINGS_DIR_VALUE);
            let catalogs = host.user_value(&program_folder, CATALOG_DIR_VALUE);
            if let (Some(settings), Some(catalogs)) = (settings, catalogs)
                && let Some(last) = found.last_mut()
            {
                last.settings_dir = Some(settings);
                last.catalog_dir = Some(catalogs);
            }
        }
    }

    found
}

#[cfg(test)]
#[path = "tina_migration_tests.rs"]
mod tina_migration_tests;
