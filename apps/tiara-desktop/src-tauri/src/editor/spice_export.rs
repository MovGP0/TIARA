use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use tiara_simulation::analysis_request::AnalysisSettings;
use tiara_simulation::spice_export::{
    AnalysisKind, AnalysisSelection, DEFAULT_EXTENSION, ExportContext, ExportJob, MacroMode,
    ProgressReporter, SpiceExporter, SpiceTarget, StdFileWriter, StockCircuitExporter,
    StockExportAnalyses, analysis_selection, proposed_file_name,
};

use super::{Editor, context::DocumentContext, has_extension};

static NEXT_EXPORT: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpiceExportOptions {
    pub target: SpiceTarget,
    pub macro_mode: MacroMode,
    pub transient: bool,
    pub dc_transfer: bool,
    pub ac_transfer: bool,
}

impl Default for SpiceExportOptions {
    fn default() -> Self {
        Self {
            target: SpiceTarget::Tina,
            macro_mode: MacroMode::Reference,
            transient: true,
            dc_transfer: false,
            ac_transfer: false,
        }
    }
}

impl SpiceExportOptions {
    fn selection(self) -> AnalysisSelection {
        let mut selected = AnalysisSelection::default();
        selected.set(AnalysisKind::Transient, self.transient);
        selected.set(AnalysisKind::DcTransfer, self.dc_transfer);
        selected.set(AnalysisKind::AcTransfer, self.ac_transfer);
        selected
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpiceExportInfo {
    pub session: String,
    pub source_name: String,
    pub options: SpiceExportOptions,
    pub targets: Vec<TargetChoice>,
    pub blocked: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct TargetChoice {
    pub target: SpiceTarget,
    pub label: String,
    pub reason: Option<String>,
}

#[derive(Debug)]
pub(super) struct Session {
    id: String,
    source: DocumentContext,
    path: Option<PathBuf>,
    name: String,
    settings: AnalysisSettings,
    offered: Vec<SpiceTarget>,
    pending: Option<String>,
}

/// Captures only identity and choices before the save picker. Conversion is
/// deferred until a destination is accepted, as in the reference click path.
#[derive(Debug)]
pub struct PreparedSpiceExport {
    session: String,
    operation: String,
    options: SpiceExportOptions,
    pub suggested_name: String,
    pub initial_directory: PathBuf,
}

fn token() -> String {
    format!(
        "spice-export-{}",
        NEXT_EXPORT.fetch_add(1, Ordering::Relaxed)
    )
}

impl Editor {
    /// # Errors
    /// Matches the reference component-presence guard for export commands.
    pub fn open_spice_export(&mut self) -> Result<SpiceExportInfo, String> {
        self.open_spice_export_with_targets(false)
    }

    /// # Errors
    /// Uses the captured setting to filter target visibility for this dialog.
    pub fn open_spice_export_with_targets(
        &mut self,
        extended: bool,
    ) -> Result<SpiceExportInfo, String> {
        self.open_spice_export_named(self.snapshot().name, extended)
    }

    pub(super) fn open_spice_export_named(
        &mut self,
        name: String,
        extended: bool,
    ) -> Result<SpiceExportInfo, String> {
        if self.sheet.document().parts().is_empty() {
            return Err("Add a component before opening Export Netlist.".into());
        }
        let id = token();
        let blocked = self.spice_export_blocked();
        let offered = SpiceTarget::offered(extended);
        let selected = if self.native_file {
            // Native analysis records and their reference defaults are unknown.
            AnalysisSelection::transient_default()
        } else {
            analysis_selection(&self.analysis_settings, &AnalysisSettings::default())?
        };
        self.spice_export = Some(Session {
            id: id.clone(),
            source: DocumentContext::capture(self),
            path: self.path.clone(),
            name: name.clone(),
            settings: self.analysis_settings.clone(),
            offered: offered.clone(),
            pending: None,
        });
        Ok(SpiceExportInfo {
            session: id,
            source_name: name,
            options: SpiceExportOptions {
                transient: selected.contains(AnalysisKind::Transient),
                dc_transfer: selected.contains(AnalysisKind::DcTransfer),
                ac_transfer: selected.contains(AnalysisKind::AcTransfer),
                ..SpiceExportOptions::default()
            },
            targets: offered
                .into_iter()
                .map(|target| TargetChoice {
                    target,
                    label: target.to_string(),
                    reason: (!StockCircuitExporter::supports(target))
                        .then(|| format!("{target} export is not available yet.")),
                })
                .collect(),
            blocked,
        })
    }

    fn spice_export_blocked(&self) -> Option<String> {
        if self.native_file {
            Some("Native circuit export is not available yet.".into())
        } else if self.sheet.document().has_spice_command_data() {
            Some(tiara_circuit::spice_commands::PROCESSING_UNSUPPORTED.to_owned())
        } else if self.sheet.inside_macro() {
            Some("Macro scope export is not available yet. Return to the main circuit.".into())
        } else if !self.macro_metadata.parameters.is_empty() {
            Some("Parameterized macro export is not available yet.".into())
        } else {
            None
        }
    }

    fn spice_session(&self, id: &str) -> Result<&Session, String> {
        let session = self
            .spice_export
            .as_ref()
            .filter(|session| session.id == id)
            .ok_or("This Export Netlist session is no longer active.")?;
        if session.path != self.path || !session.source.is_current(self) {
            return Err(
                "The circuit, scope or source file changed. Close and reopen Export Netlist."
                    .into(),
            );
        }
        Ok(session)
    }

    /// # Errors
    /// Refuses a stale session before opening the picker. This captures choices
    /// without validating analysis fields, converting devices or writing files.
    pub fn prepare_spice_export(
        &mut self,
        id: &str,
        options: SpiceExportOptions,
        user_examples_directory: &Path,
    ) -> Result<PreparedSpiceExport, String> {
        let session = self.spice_session(id)?;
        if !session.offered.contains(&options.target) {
            return Err("This target is not offered in the active Export Netlist dialog.".into());
        }
        let source = session
            .path
            .as_deref()
            .unwrap_or_else(|| Path::new(&session.name));
        let prepared = PreparedSpiceExport {
            session: id.into(),
            operation: token(),
            options,
            suggested_name: proposed_file_name(source, options.target, DEFAULT_EXTENSION),
            initial_directory: session
                .path
                .as_deref()
                .and_then(Path::parent)
                .filter(|path| path.is_dir())
                .map_or_else(|| user_examples_directory.to_path_buf(), Path::to_path_buf),
        };
        if let Some(session) = &mut self.spice_export {
            session.pending = Some(prepared.operation.clone());
        }
        Ok(prepared)
    }

    /// # Errors
    /// Refuses stale/superseded requests, selected settings changes, unsupported
    /// conversions, non-CIR destinations and I/O errors. Cancellation does not
    /// validate the circuit or analyses, display progress, or write anything.
    pub fn export_spice(
        &mut self,
        prepared: &PreparedSpiceExport,
        destination: Option<&Path>,
        progress: &mut impl ProgressReporter,
    ) -> Result<Option<PathBuf>, String> {
        let Some(destination) = destination else {
            self.clear_spice_operation(prepared);
            return Ok(None);
        };
        let session = self.spice_session(&prepared.session)?;
        if session.pending.as_deref() != Some(&prepared.operation) {
            return Err("The export request changed. Start Export again.".into());
        }
        let selected = prepared.options.selection();
        if !self.export_settings_match(&session.settings, selected) {
            return Err(
                "Selected analysis settings changed. Close and reopen Export Netlist.".into(),
            );
        }
        if let Some(reason) = self.spice_export_blocked() {
            return Err(reason);
        }
        self.protect_output_path(destination)?;
        if !has_extension(destination, "cir") {
            return Err("Save the SPICE netlist as a circuit file (.cir).".into());
        }
        let requests = self.prepare_export_analyses(selected)?;
        let requests = StockExportAnalyses {
            transient: requests.transient,
            dc_transfer: requests.dc_transfer,
            ac_transfer: requests.ac_transfer,
        };
        let title = Path::new(&session.name)
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        SpiceExporter::export(
            &ExportJob {
                output_path: destination,
                target: prepared.options.target,
                analyses: selected,
                macro_mode: prepared.options.macro_mode,
                context: ExportContext {
                    graph: self.sheet.document(),
                    analysis_state: &requests,
                    export_object: &title,
                },
            },
            &mut StockCircuitExporter,
            &mut StdFileWriter,
            progress,
        )
        .map_err(|error| error.to_string())?;
        self.clear_spice_operation(prepared);
        Ok(Some(destination.to_path_buf()))
    }

    fn clear_spice_operation(&mut self, prepared: &PreparedSpiceExport) {
        if let Some(session) = &mut self.spice_export
            && session.id == prepared.session
            && session.pending.as_deref() == Some(&prepared.operation)
        {
            session.pending = None;
        }
    }

    pub fn close_spice_export(&mut self, id: &str) {
        if self
            .spice_export
            .as_ref()
            .is_some_and(|session| session.id == id)
        {
            self.spice_export = None;
        }
    }
}

#[cfg(test)]
mod tests;
