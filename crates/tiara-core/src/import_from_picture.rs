//! JSON transformations recovered from the Import From Picture workflow.

use serde_json::{Map, Value};
use std::fmt;
use std::path::{Path, PathBuf};

pub const LIBRARY_EVALUATION: &str = "serde_json is the maintained workspace mapping for lossless unknown-field preservation, JSON cloning, schema inspection, and serialization; std::fs supplies the recovered direct file reads and result write. Typed schema errors replace unchecked Delphi JSON casts without changing successful data transformations.";

pub const TRAINING_SYMBOL_DIRECTORY: &str =
    r"C:\Attila\Devel Files\Projects\Python\tesstrain\Symbols JPG";

pub const TRAINING_SYMBOLS: &[(u8, &str)] = &[
    (5, "voltmet"),
    (6, "ampmet"),
    (7, "wattmet"),
    (8, "resmet"),
    (9, "res"),
    (10, "cap"),
    (11, "ind"),
    (13, "csource"),
    (14, "vsource"),
    (15, "cgen"),
    (16, "vgen"),
    (21, "opamp"),
    (23, "diode"),
    (24, "btnpn"),
    (25, "btpnp"),
    (26, "enmos"),
    (27, "epmos"),
    (28, "dnmos"),
    (29, "dpmos"),
    (30, "njfet"),
    (31, "pjfet"),
];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum WorkflowStage {
    #[default]
    Loaded,
    WiresRemoved,
    AutoRouted,
    Scaled,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparedCircuit {
    pub adjusted_json_path: PathBuf,
    pub referenced_circuit_path: PathBuf,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorkspaceLogs {
    pub importer: Vec<String>,
    pub router: Vec<String>,
}

pub trait ImportBackend {
    /// Creates the adjusted JSON copy and resolves its referenced circuit.
    ///
    /// # Errors
    ///
    /// Returns an error when the selected JSON cannot be prepared.
    fn prepare_json(&mut self, selected_path: &Path) -> Result<PreparedCircuit, String>;

    /// Writes the active circuit JSON and the internal graph JSON.
    ///
    /// # Errors
    ///
    /// Returns an error when the active circuit cannot be enumerated or written.
    fn export_active_circuit(
        &mut self,
        target_path: &Path,
        graph_path: &Path,
    ) -> Result<(), String>;

    /// Replaces the working circuit and routing objects from JSON.
    ///
    /// # Errors
    ///
    /// Returns an error when conversion or routing fails.
    fn rebuild_workspace(
        &mut self,
        json_path: &Path,
        converted_circuit_path: &Path,
    ) -> Result<WorkspaceLogs, String>;

    /// Unlinks the `AutoRouter` wire set from the active circuit.
    ///
    /// # Errors
    ///
    /// Returns an error when no routing workspace exists or removal fails.
    fn remove_router_wires(&mut self) -> Result<(), String>;

    /// Refreshes the main design surface after workspace replacement.
    ///
    /// # Errors
    ///
    /// Returns an error when the application cannot refresh the design surface.
    fn refresh_design(&mut self) -> Result<(), String>;
}

pub trait TrainingSymbolRenderer {
    /// Creates one initialized training symbol schematic and writes its JPEG.
    ///
    /// # Errors
    ///
    /// Returns an error when the symbol cannot be constructed or rendered.
    fn render_symbol(&mut self, component_code: u8, target_path: &Path) -> Result<(), String>;
}

pub trait SettingStore {
    fn read_string(&self, section: &str, name: &str) -> Option<String>;
    fn read_integer(&self, section: &str, name: &str, default: i32) -> i32;

    /// Persists one string setting.
    ///
    /// # Errors
    ///
    /// Returns an error when the setting cannot be written.
    fn write_string(&mut self, section: &str, name: &str, value: &str) -> Result<(), String>;

    /// Persists one integer setting.
    ///
    /// # Errors
    ///
    /// Returns an error when the setting cannot be written.
    fn write_integer(&mut self, section: &str, name: &str, value: i32) -> Result<(), String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileDialogConfiguration {
    pub initial_directory: Option<PathBuf>,
    pub filter: &'static str,
    pub default_extension: &'static str,
    pub filter_index: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileDialogSelection {
    pub path: PathBuf,
    pub initial_directory: PathBuf,
    pub filter_index: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExternalImportSelection {
    pub picture_path: Option<PathBuf>,
    pub picture_display_name: String,
    pub netlist_path: Option<PathBuf>,
    pub netlist_display_name: String,
}

impl ExternalImportSelection {
    /// Ports Ghidra `FUN_01a2cbe0` at `0x01A2CBE0`.
    ///
    /// Returns the recovered CIR dialog configuration. A canceled selection
    /// preserves all prior state. An accepted selection stores the full path,
    /// displays its final component, and immediately persists `CIRFileName`.
    ///
    /// # Errors
    ///
    /// Returns an error when the accepted path cannot be persisted.
    pub fn select_netlist(
        &mut self,
        selection: Option<FileDialogSelection>,
        settings: &mut impl SettingStore,
    ) -> Result<FileDialogConfiguration, String> {
        let configuration = FileDialogConfiguration {
            initial_directory: settings
                .read_string("ImportPicExt", "InitialDir")
                .map(PathBuf::from),
            filter: "Spice netlist file (cir)|*.cir",
            default_extension: "cir",
            filter_index: 1,
        };

        if let Some(selection) = selection {
            self.netlist_display_name = display_name(&selection.path);
            self.netlist_path = Some(selection.path.clone());
            settings.write_string(
                "ImportPicExt",
                "CIRFileName",
                &selection.path.to_string_lossy(),
            )?;
        }

        Ok(configuration)
    }

    /// Ports Ghidra `FUN_01a2ce30` at `0x01A2CE30`.
    ///
    /// Returns the recovered PNG/JPEG dialog configuration. A canceled
    /// selection preserves prior state and writes no setting. An accepted
    /// selection stores the full path, displays its final component, and
    /// immediately persists the chooser state and `PicFileName`.
    ///
    /// # Errors
    ///
    /// Returns an error when an accepted chooser setting cannot be persisted.
    pub fn select_picture(
        &mut self,
        selection: Option<FileDialogSelection>,
        settings: &mut impl SettingStore,
    ) -> Result<FileDialogConfiguration, String> {
        let configuration = FileDialogConfiguration {
            initial_directory: settings
                .read_string("ImportPicExt", "InitialDir")
                .map(PathBuf::from),
            filter: "PNG file (png)|*.png|JPEG file (jpg)|*.jpg",
            default_extension: "png",
            filter_index: settings.read_integer("ImportPicExt", "FilterIndex", 1),
        };

        if let Some(selection) = selection {
            self.picture_display_name = display_name(&selection.path);
            self.picture_path = Some(selection.path.clone());
            settings.write_string(
                "ImportPicExt",
                "InitialDir",
                &selection.initial_directory.to_string_lossy(),
            )?;
            settings.write_integer("ImportPicExt", "FilterIndex", selection.filter_index)?;
            settings.write_string(
                "ImportPicExt",
                "PicFileName",
                &selection.path.to_string_lossy(),
            )?;
        }

        Ok(configuration)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportFromPictureWorkflow {
    session_root: PathBuf,
    current_circuit_path: PathBuf,
    selected_json_path: Option<PathBuf>,
    status_lines: Vec<String>,
    stage: WorkflowStage,
    conversion_sequence: u32,
}

impl ImportFromPictureWorkflow {
    #[must_use]
    pub const fn new(session_root: PathBuf, current_circuit_path: PathBuf) -> Self {
        Self {
            session_root,
            current_circuit_path,
            selected_json_path: None,
            status_lines: Vec::new(),
            stage: WorkflowStage::Loaded,
            conversion_sequence: 0,
        }
    }

    #[must_use]
    pub const fn stage(&self) -> WorkflowStage {
        self.stage
    }

    #[must_use]
    pub fn status_lines(&self) -> &[String] {
        &self.status_lines
    }

    #[must_use]
    pub fn selected_json_path(&self) -> Option<&Path> {
        self.selected_json_path.as_deref()
    }

    #[must_use]
    pub fn current_circuit_path(&self) -> &Path {
        &self.current_circuit_path
    }

    /// Ports Ghidra `FUN_01a2a8d0` at `0x01A2A8D0`.
    pub fn append_status_lines(&mut self, lines: impl IntoIterator<Item = String>) {
        self.status_lines.extend(lines);
    }

    /// Ports Ghidra `FUN_01a2a900` at `0x01A2A900`.
    pub fn append_status_line(&mut self, line: impl Into<String>) {
        self.status_lines.push(line.into());
    }

    /// Ports Ghidra `FUN_01a2a1c0` at `0x01A2A1C0`.
    ///
    /// Clears the status transcript and remembered JSON path before the
    /// selection result. Cancel therefore keeps the old backend workspace but
    /// leaves these two fields clear. An accepted path is remembered before
    /// preparation and validation.
    ///
    /// # Errors
    ///
    /// Returns an error from JSON preparation, workspace conversion, routing,
    /// or design refresh. State already applied before an error is retained.
    pub fn load_json(
        &mut self,
        selected_path: Option<PathBuf>,
        backend: &mut impl ImportBackend,
    ) -> Result<bool, ImportWorkflowError> {
        self.status_lines.clear();
        self.selected_json_path = None;
        let Some(selected_path) = selected_path else {
            return Ok(false);
        };

        self.selected_json_path = Some(selected_path.clone());
        let prepared = backend
            .prepare_json(&selected_path)
            .map_err(ImportWorkflowError::Backend)?;
        let logs = self.rebuild_workspace(
            &prepared.adjusted_json_path,
            Some(&prepared.referenced_circuit_path),
            backend,
        )?;
        self.append_status_lines(logs.importer);
        self.append_status_lines(logs.router);
        self.append_status_line("");
        Ok(true)
    }

    /// Ports Ghidra `FUN_01a2abe0` at `0x01A2ABE0`.
    ///
    /// Assigns a numbered converted circuit path before backend conversion and
    /// keeps that assignment if conversion fails. An empty JSON path skips
    /// replacement but still refreshes the design.
    ///
    /// # Errors
    ///
    /// Returns an error from workspace replacement or design refresh.
    pub fn rebuild_workspace(
        &mut self,
        json_path: &Path,
        referenced_circuit_path: Option<&Path>,
        backend: &mut impl ImportBackend,
    ) -> Result<WorkspaceLogs, ImportWorkflowError> {
        if json_path.as_os_str().is_empty() {
            backend
                .refresh_design()
                .map_err(ImportWorkflowError::Backend)?;
            return Ok(WorkspaceLogs::default());
        }

        self.conversion_sequence = self.conversion_sequence.saturating_add(1);
        let source_name = referenced_circuit_path
            .and_then(crate::imported_path::file_stem)
            .or_else(|| crate::imported_path::file_stem(&self.current_circuit_path))
            .and_then(|name| name.to_str())
            .unwrap_or("temp");
        let base = referenced_circuit_path
            .and_then(Path::parent)
            .filter(|path| !path.as_os_str().is_empty())
            .unwrap_or(&self.session_root);
        let converted = base.join(format!(
            "{source_name}_conv_{}.tsc",
            self.conversion_sequence
        ));
        self.current_circuit_path.clone_from(&converted);
        let logs = backend
            .rebuild_workspace(json_path, &converted)
            .map_err(ImportWorkflowError::Backend)?;
        backend
            .refresh_design()
            .map_err(ImportWorkflowError::Backend)?;
        Ok(logs)
    }

    /// Ports Ghidra `FUN_01a2b4d0` at `0x01A2B4D0` and delegates the shared
    /// exporter recovered at `FUN_01a2b2d0` (`0x01A2B2D0`).
    ///
    /// # Errors
    ///
    /// Returns an error when circuit enumeration or either JSON write fails.
    pub fn save_active_circuit(
        &self,
        backend: &mut impl ImportBackend,
    ) -> Result<PathBuf, ImportWorkflowError> {
        let target = self.session_temp_path("%s-json-saved.json");
        self.export_active_circuit_to(&target, backend)?;
        Ok(target)
    }

    /// Ports Ghidra `FUN_01a2b5d0` at `0x01A2B5D0`.
    ///
    /// Saves the pre-removal snapshot unless stage 1 is already active. A
    /// backend removal error leaves the stage unchanged.
    ///
    /// # Errors
    ///
    /// Returns an error when snapshot export or `AutoRouter` removal fails.
    pub fn remove_wires(
        &mut self,
        backend: &mut impl ImportBackend,
    ) -> Result<(), ImportWorkflowError> {
        if self.stage != WorkflowStage::WiresRemoved {
            let backup = self.session_temp_path("%s-json-wires-save.json");
            self.export_active_circuit_to(&backup, backend)?;
        }
        backend
            .remove_router_wires()
            .map_err(ImportWorkflowError::Backend)?;
        self.stage = WorkflowStage::WiresRemoved;
        backend
            .refresh_design()
            .map_err(ImportWorkflowError::Backend)
    }

    /// Ports Ghidra `FUN_01a2b7d0` at `0x01A2B7D0`.
    ///
    /// Exports the current circuit, restores the saved wires and graph when
    /// stage 1 is active, rebuilds the workspace, appends conversion logs and
    /// a separator, then records stage 2.
    ///
    /// # Errors
    ///
    /// Returns an error from export, JSON merge, conversion, routing, or
    /// design refresh. Earlier file and path changes are not rolled back.
    pub fn autoroute(
        &mut self,
        backend: &mut impl ImportBackend,
    ) -> Result<PathBuf, ImportWorkflowError> {
        let current = self.session_temp_path("%s-json-saved.json");
        self.export_active_circuit_to(&current, backend)?;
        let selected = if self.stage == WorkflowStage::WiresRemoved {
            let backup = self.session_temp_path("%s-json-wires-save.json");
            let result = self.session_temp_path("%s-json-res.json");
            merge_backup_components(&current, &backup, &result)?;
            result
        } else {
            current.clone()
        };
        let logs = self.rebuild_workspace(&selected, None, backend)?;
        self.append_status_lines(logs.importer);
        self.append_status_lines(logs.router);
        self.append_status_line("");
        self.stage = WorkflowStage::AutoRouted;
        Ok(selected)
    }

    /// Ports Ghidra `FUN_01a2ba80` at `0x01A2BA80`.
    ///
    /// Returns `Ok(None)` when Load JSON has not supplied a source path. On a
    /// loaded source, prepares a normalized copy, scales its circuit, writes
    /// `scaled_circuit.json`, rebuilds the workspace, replaces the status with
    /// route output and a separator, and records stage 3.
    ///
    /// # Errors
    ///
    /// Returns an error from JSON preparation, parsing, scaling, writing,
    /// conversion, routing, or design refresh.
    pub fn scale_loaded_circuit(
        &mut self,
        factor: f64,
        backend: &mut impl ImportBackend,
    ) -> Result<Option<PathBuf>, ImportWorkflowError> {
        let Some(selected) = self.selected_json_path.clone() else {
            return Ok(None);
        };
        let prepared = backend
            .prepare_json(&selected)
            .map_err(ImportWorkflowError::Backend)?;
        let mut root: Value =
            serde_json::from_slice(&std::fs::read(&prepared.adjusted_json_path)?)?;
        let circuit = root
            .get_mut("circuit")
            .ok_or_else(|| JsonTransformError::schema("circuit"))?;
        scale_circuit_coordinates(circuit, factor)?;
        let scaled = self
            .session_root
            .join("VhdlSession0")
            .join("Temp")
            .join("scaled_circuit.json");
        std::fs::write(&scaled, serde_json::to_vec(&root)?)?;
        let logs =
            self.rebuild_workspace(&scaled, Some(&prepared.referenced_circuit_path), backend)?;
        self.status_lines.clear();
        self.append_status_lines(logs.router);
        self.append_status_line("");
        self.stage = WorkflowStage::Scaled;
        Ok(Some(scaled))
    }

    /// Ports Ghidra `FUN_01a2bd30` at `0x01A2BD30` and invokes the fixed
    /// exporter recovered at `FUN_01a2c180` (`0x01A2C180`).
    ///
    /// # Errors
    ///
    /// Returns an error when any symbol schematic cannot be rendered.
    pub fn run_training_export(
        &self,
        renderer: &mut impl TrainingSymbolRenderer,
    ) -> Result<&'static str, ImportWorkflowError> {
        export_training_symbols(Path::new(TRAINING_SYMBOL_DIRECTORY), renderer)?;
        Ok("Symbols saved")
    }

    /// Ports Ghidra `FUN_01a2a060` at `0x01A2A060`.
    #[must_use]
    pub fn session_temp_path(&self, template: &str) -> PathBuf {
        build_session_temp_path(&self.session_root, &self.current_circuit_path, template)
    }

    /// Ports the circuit JSON coordinator at Ghidra `FUN_01a2b2d0`
    /// (`0x01A2B2D0`).
    fn export_active_circuit_to(
        &self,
        target: &Path,
        backend: &mut impl ImportBackend,
    ) -> Result<(), ImportWorkflowError> {
        let graph = self.session_root.join("VhdlSession0").join("graph.json");
        backend
            .export_active_circuit(target, &graph)
            .map_err(ImportWorkflowError::Backend)
    }
}

/// Ports Ghidra `FUN_01a2a060` at `0x01A2A060`.
#[must_use]
pub fn build_session_temp_path(
    session_root: &Path,
    current_circuit_path: &Path,
    template: &str,
) -> PathBuf {
    let stem = crate::imported_path::file_stem(current_circuit_path)
        .and_then(|stem| stem.to_str())
        .unwrap_or_default();
    session_root
        .join("VhdlSession0")
        .join("Temp")
        .join(template.replace("%s", stem))
}

/// Ports Ghidra `FUN_01a2c180` at `0x01A2C180`.
///
/// Does not create the target directory or roll back JPEG files when a later
/// symbol fails.
///
/// # Errors
///
/// Returns the first renderer error and leaves earlier files in place.
pub fn export_training_symbols(
    directory: &Path,
    renderer: &mut impl TrainingSymbolRenderer,
) -> Result<(), ImportWorkflowError> {
    for &(component_code, name) in TRAINING_SYMBOLS {
        renderer
            .render_symbol(component_code, &directory.join(format!("{name}.jpg")))
            .map_err(ImportWorkflowError::Backend)?;
    }
    Ok(())
}

fn display_name(path: &Path) -> String {
    crate::imported_path::file_name(path).map_or_default(|name| name.to_string_lossy().into_owned())
}

/// Ports Ghidra `FUN_01480530` at `0x01480530`.
///
/// Rebuilds `components`, scales component positions and eligible pin
/// coordinates, and leaves `graph`, `wires`, and unknown fields unchanged.
/// A missing or non-array `components` member is the recovered no-op path.
///
/// # Errors
///
/// Returns a schema error when a component position or an eligible pin does
/// not contain integer `x` and `y` coordinates.
pub fn scale_circuit_coordinates(
    circuit: &mut Value,
    factor: f64,
) -> Result<(), JsonTransformError> {
    let Some(components) = circuit.get("components").and_then(Value::as_array) else {
        return Ok(());
    };

    let mut scaled_components = components.clone();
    for (component_index, component) in scaled_components.iter_mut().enumerate() {
        let component = component
            .as_object_mut()
            .ok_or_else(|| JsonTransformError::schema(format!("components[{component_index}]")))?;
        let position_path = format!("components[{component_index}].position");
        let position = object_member_mut(component, "position", &position_path)?;
        scale_pair(position, factor, &position_path)?;

        let Some(pins) = component.get_mut("pins") else {
            continue;
        };
        let pins = pins.as_array_mut().ok_or_else(|| {
            JsonTransformError::schema(format!("components[{component_index}].pins"))
        })?;
        for (pin_index, pin) in pins.iter_mut().enumerate() {
            let Some(pin) = pin.as_object_mut() else {
                return Err(JsonTransformError::schema(format!(
                    "components[{component_index}].pins[{pin_index}]"
                )));
            };
            if !pin.contains_key("x") {
                continue;
            }
            let pin_path = format!("components[{component_index}].pins[{pin_index}]");
            scale_pair(pin, factor, &pin_path)?;
        }
    }

    let circuit = circuit
        .as_object_mut()
        .ok_or_else(|| JsonTransformError::schema("circuit"))?;
    circuit.insert("components".to_owned(), Value::Array(scaled_components));
    if let Some(graph) = circuit.remove("graph") {
        circuit.insert("graph".to_owned(), graph);
    }
    Ok(())
}

/// Ports Ghidra `FUN_01480910` at `0x01480910`.
///
/// Uses the backup document as the result base, replaces only its
/// `circuit.components` with a clone from the current export, and reattaches
/// the backup's own optional graph. Wires and all unknown fields stay sourced
/// from the backup.
///
/// # Errors
///
/// Returns an I/O, JSON parse/serialization, or required-schema error. The
/// result file is not opened until both inputs parse and merge successfully.
pub fn merge_backup_components(
    current_export_path: &Path,
    backup_path: &Path,
    result_path: &Path,
) -> Result<(), JsonTransformError> {
    let current_bytes = std::fs::read(current_export_path)?;
    let backup_bytes = std::fs::read(backup_path)?;
    let current: Value = serde_json::from_slice(&current_bytes)?;
    let mut backup: Value = serde_json::from_slice(&backup_bytes)?;
    merge_backup_components_value(&current, &mut backup)?;
    let result = serde_json::to_vec(&backup)?;
    std::fs::write(result_path, result)?;
    Ok(())
}

fn merge_backup_components_value(
    current: &Value,
    backup: &mut Value,
) -> Result<(), JsonTransformError> {
    let components = current
        .get("circuit")
        .and_then(|circuit| circuit.get("components"))
        .and_then(Value::as_array)
        .ok_or_else(|| JsonTransformError::schema("current.circuit.components"))?
        .clone();
    let backup_circuit = backup
        .get_mut("circuit")
        .and_then(Value::as_object_mut)
        .ok_or_else(|| JsonTransformError::schema("backup.circuit"))?;
    backup_circuit.insert("components".to_owned(), Value::Array(components));
    if let Some(graph) = backup_circuit.remove("graph") {
        backup_circuit.insert("graph".to_owned(), graph);
    }
    Ok(())
}

fn object_member_mut<'a>(
    object: &'a mut Map<String, Value>,
    member: &str,
    path: &str,
) -> Result<&'a mut Map<String, Value>, JsonTransformError> {
    object
        .get_mut(member)
        .and_then(Value::as_object_mut)
        .ok_or_else(|| JsonTransformError::schema(path))
}

fn scale_pair(
    coordinates: &mut Map<String, Value>,
    factor: f64,
    path: &str,
) -> Result<(), JsonTransformError> {
    let x = coordinate(coordinates, "x", path)?;
    let y = coordinate(coordinates, "y", path)?;
    coordinates.insert("x".to_owned(), Value::from(scale_integer(x, factor)));
    coordinates.insert("y".to_owned(), Value::from(scale_integer(y, factor)));
    Ok(())
}

fn coordinate(
    coordinates: &Map<String, Value>,
    member: &str,
    path: &str,
) -> Result<i32, JsonTransformError> {
    let value = coordinates
        .get(member)
        .and_then(Value::as_i64)
        .and_then(|value| i32::try_from(value).ok())
        .ok_or_else(|| JsonTransformError::schema(format!("{path}.{member}")))?;
    Ok(value)
}

fn scale_integer(value: i32, factor: f64) -> i32 {
    let scaled = f64::from(value) * factor;
    if scaled.is_nan() {
        0
    } else if scaled >= f64::from(i32::MAX) {
        i32::MAX
    } else if scaled <= f64::from(i32::MIN) {
        i32::MIN
    } else {
        scaled.trunc().to_string().parse::<i32>().unwrap_or(0)
    }
}

#[derive(Debug)]
pub enum ImportWorkflowError {
    Backend(String),
    Transform(JsonTransformError),
}

impl fmt::Display for ImportWorkflowError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Backend(error) => formatter.write_str(error),
            Self::Transform(error) => error.fmt(formatter),
        }
    }
}

impl std::error::Error for ImportWorkflowError {}

impl From<JsonTransformError> for ImportWorkflowError {
    fn from(value: JsonTransformError) -> Self {
        Self::Transform(value)
    }
}

impl From<std::io::Error> for ImportWorkflowError {
    fn from(value: std::io::Error) -> Self {
        Self::Transform(JsonTransformError::Io(value))
    }
}

impl From<serde_json::Error> for ImportWorkflowError {
    fn from(value: serde_json::Error) -> Self {
        Self::Transform(JsonTransformError::Json(value))
    }
}

#[derive(Debug)]
pub enum JsonTransformError {
    Io(std::io::Error),
    Json(serde_json::Error),
    Schema(String),
}

impl JsonTransformError {
    fn schema(path: impl Into<String>) -> Self {
        Self::Schema(path.into())
    }
}

impl fmt::Display for JsonTransformError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => error.fmt(formatter),
            Self::Json(error) => error.fmt(formatter),
            Self::Schema(path) => write!(formatter, "invalid circuit JSON at {path}"),
        }
    }
}

impl std::error::Error for JsonTransformError {}

impl From<std::io::Error> for JsonTransformError {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value)
    }
}

impl From<serde_json::Error> for JsonTransformError {
    fn from(value: serde_json::Error) -> Self {
        Self::Json(value)
    }
}

#[cfg(test)]
#[path = "import_from_picture_tests.rs"]
mod import_from_picture_tests;
