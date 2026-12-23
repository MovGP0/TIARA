use std::path::{Path, PathBuf};

use tiara_core::macro_file::{self, Macro};

use super::{Editor, context::DocumentContext, has_extension};

#[derive(Debug)]
pub struct PreparedMacroExport {
    pub suggested_name: String,
    what: Macro,
    source: DocumentContext,
    source_file: Option<PathBuf>,
}

impl Editor {
    /// Captures the active scope before the native save picker opens.
    /// # Errors
    /// Export is available only inside a macro or selected-part scope.
    pub fn prepare_macro_export(&self) -> Result<PreparedMacroExport, String> {
        if !self.sheet.inside_macro() {
            return Err("Enter a macro before exporting its circuit.".into());
        }
        let name = self
            .path
            .as_ref()
            .and_then(|path| path.file_stem())
            .map_or_else(
                || "Macro".into(),
                |name| name.to_string_lossy().into_owned(),
            );
        Ok(PreparedMacroExport {
            suggested_name: format!("{name}.tsm"),
            what: Macro {
                name: self
                    .sheet
                    .document()
                    .macro_interface()
                    .map_or(name, |interface| interface.name.clone()),
                circuit: self.sheet.document().clone(),
                ..Macro::default()
            },
            source: DocumentContext::capture(self),
            source_file: self.path.clone(),
        })
    }

    /// Writes the captured scope without changing the project save checkpoint.
    /// # Errors
    /// Refuses stale scope state, a wrong extension, replacement of the open
    /// project, and file-system failures. Cancellation writes nothing.
    pub fn export_macro(
        &self,
        prepared: &PreparedMacroExport,
        destination: Option<&Path>,
    ) -> Result<Option<PathBuf>, String> {
        let Some(destination) = destination else {
            return Ok(None);
        };
        if self.path != prepared.source_file || !prepared.source.is_current(self) {
            return Err("The macro or project changed. Start Export Macro again.".into());
        }
        let path = macro_file::with_extension(destination);
        if !has_extension(&path, macro_file::EXTENSION) {
            return Err("Export the macro as a TIARA macro (.tsm).".into());
        }
        self.protect_output_path(&path)?;
        macro_file::write(&path, &prepared.what)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        Ok(Some(path))
    }
}
