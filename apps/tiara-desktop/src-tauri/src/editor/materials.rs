use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::Serialize;
use tiara_core::bill_of_materials::{self as bom, OrderBy, ReportGrid, ReportSettings};

use super::{Editor, context::DocumentContext, has_extension};

static NEXT_REPORT: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MaterialsReport {
    pub session: String,
    pub revision: String,
    pub source_name: String,
    pub settings: ReportSettings,
    pub grid: ReportGrid,
    pub bom_headings: bom::ParameterHeadings,
    pub can_export: bool,
    pub help_available: bool,
    pub error: Option<String>,
    #[serde(skip)]
    rows: Vec<String>,
}

#[derive(Debug)]
pub(super) struct Session {
    source: DocumentContext,
    report: MaterialsReport,
}

#[derive(Debug)]
pub struct PreparedMaterialsExport {
    source: DocumentContext,
    session: String,
    revision: String,
    bytes: Vec<u8>,
    pub suggested_name: String,
}

fn token() -> String {
    format!("materials-{}", NEXT_REPORT.fetch_add(1, Ordering::Relaxed))
}

impl Editor {
    /// Opens the recovered LOM controls, including an explicit collection error.
    pub fn open_materials(&mut self) -> MaterialsReport {
        self.open_materials_named(self.snapshot().name)
    }

    pub(super) fn open_materials_named(&mut self, source_name: String) -> MaterialsReport {
        let report = self.build_materials(
            token(),
            ReportSettings {
                order_by: OrderBy::Value,
                ..ReportSettings::default()
            },
            source_name,
        );
        self.materials = Some(Session {
            source: DocumentContext::capture(self),
            report: report.clone(),
        });
        report
    }

    fn build_materials(
        &self,
        session: String,
        settings: ReportSettings,
        source_name: String,
    ) -> MaterialsReport {
        let (rows, error) = match bom::from_document(self.sheet.document()) {
            Ok(records) => (bom::generate_report_rows(&records, &settings), None),
            Err(error) => (Vec::new(), Some(error)),
        };
        MaterialsReport {
            session,
            revision: token(),
            source_name,
            grid: bom::build_report_grid_with_headings(&rows, &settings, &self.bom_headings),
            bom_headings: self.bom_headings.clone(),
            can_export: !rows.is_empty(),
            help_available: true,
            error,
            settings,
            rows,
        }
    }

    /// # Errors
    /// A changed document, scope, or session requires a new dialog.
    pub fn create_materials(
        &mut self,
        session: &str,
        settings: ReportSettings,
    ) -> Result<MaterialsReport, String> {
        let source_name = self.materials_session(session)?.report.source_name.clone();
        let report = self.build_materials(session.to_owned(), settings, source_name);
        if let Some(pending) = &mut self.materials {
            pending.report = report.clone();
        }
        Ok(report)
    }

    fn materials_session(&self, session: &str) -> Result<&Session, String> {
        let pending = self
            .materials
            .as_ref()
            .filter(|pending| pending.report.session == session)
            .ok_or("This Bill of Materials session is no longer active.")?;
        if !pending.source.is_current(self) {
            return Err("The circuit or scope changed. Close and reopen Bill of Materials.".into());
        }
        Ok(pending)
    }

    /// # Errors
    /// Refuses empty, unsupported, stale, or superseded reports.
    pub fn validate_materials_output(&self, session: &str, revision: &str) -> Result<(), String> {
        let report = &self.materials_session(session)?.report;
        if report.revision != revision {
            return Err("The Bill of Materials report changed. Use the current report.".into());
        }
        if !report.can_export {
            return Err("Create a non-empty Bill of Materials report first.".into());
        }
        Ok(())
    }

    /// # Errors
    /// Refuses unsupported output before a native file picker is opened.
    pub fn prepare_materials_export(
        &self,
        session: &str,
        revision: &str,
    ) -> Result<PreparedMaterialsExport, String> {
        self.validate_materials_output(session, revision)?;
        let report = &self.materials_session(session)?.report;
        let mut bytes = Vec::new();
        bom::write_report_text(&mut bytes, &report.grid.headers, &report.rows)
            .map_err(|error| error.to_string())?;
        let name = Path::new(&report.source_name)
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy();
        Ok(PreparedMaterialsExport {
            source: DocumentContext::capture(self),
            session: session.to_owned(),
            revision: revision.to_owned(),
            bytes,
            suggested_name: format!("{name}-materials.txt"),
        })
    }

    /// # Errors
    /// Refuses stale source/report state, a non-text path, and file errors.
    /// Cancellation writes nothing. The recovered text write is non-atomic.
    pub fn export_materials(
        &self,
        prepared: &PreparedMaterialsExport,
        path: Option<&Path>,
    ) -> Result<Option<PathBuf>, String> {
        let Some(path) = path else {
            return Ok(None);
        };
        if !prepared.source.is_current(self) {
            return Err("The circuit or scope changed while Save Report was active.".into());
        }
        self.validate_materials_output(&prepared.session, &prepared.revision)?;
        if !has_extension(path, "txt") {
            return Err("Save the Bill of Materials as a text file (.txt).".into());
        }
        self.protect_output_path(path)?;
        std::fs::write(path, &prepared.bytes)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        Ok(Some(path.to_path_buf()))
    }

    pub fn close_materials(&mut self, session: &str) {
        if self
            .materials
            .as_ref()
            .is_some_and(|pending| pending.report.session == session)
        {
            self.materials = None;
        }
    }
}

#[cfg(test)]
#[path = "materials_tests.rs"]
mod tests;
