use std::path::{Path, PathBuf};

use tiara_core::macro_file::{self, Macro};

use super::{
    Editor, context::DocumentContext, has_extension, selected_ids, selected_unlocked_component,
};

#[derive(Debug)]
pub struct PreparedMacroExport {
    pub suggested_name: String,
    what: Macro,
    source: DocumentContext,
    source_file: Option<PathBuf>,
    selected: Option<u32>,
}

impl Editor {
    /// Captures the active scope before the native save picker opens.
    /// # Errors
    /// Requires an open scope or a single selected macro with a definition.
    pub fn prepare_macro_export(&self) -> Result<PreparedMacroExport, String> {
        let document = self.sheet.document();
        let (circuit, selected) = if self.sheet.inside_macro() {
            (document, None)
        } else {
            let missing = "Enter a macro or select one TIARA macro before exporting.";
            let selection = selected_ids(document);
            let &[id] = selection.as_slice() else {
                return Err(missing.into());
            };
            let part = selected_unlocked_component(document, id)?;
            if self.native_file || part.kind != "Macro" || part.hidden {
                return Err(missing.into());
            }
            let body = document.macro_body(part.id).ok_or(missing)?;
            if !body
                .macro_interface()
                .is_some_and(|interface| interface.matches_pins(&part.pins))
            {
                return Err("The macro has no matching terminal mapping.".into());
            }
            (body, Some(id))
        };
        let name = self
            .path
            .as_ref()
            .and_then(|path| path.file_stem())
            .map_or_else(
                || "Macro".into(),
                |name| name.to_string_lossy().into_owned(),
            );
        let interface = circuit.macro_interface();
        Ok(PreparedMacroExport {
            suggested_name: selected
                .map_or_else(|| format!("{name}.tsm"), |id| format!("Macro-{id}.tsm")),
            what: Macro {
                name: interface.map_or(name, |i| i.name.clone()),
                circuit: circuit.clone(),
                label: interface.map_or_else(String::new, |_| circuit.macro_label().to_owned()),
                parameters: match interface.map(|i| &i.source) {
                    Some(tiara_circuit::macro_interface::Source::Spice { defaults, .. }) => {
                        defaults.clone()
                    }
                    _ => String::new(),
                },
            },
            source: DocumentContext::capture(self),
            source_file: self.path.clone(),
            selected,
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
        if self.path != prepared.source_file
            || !prepared.source.is_current(self)
            || prepared
                .selected
                .is_some_and(|id| selected_ids(self.sheet.document()) != [id])
        {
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
