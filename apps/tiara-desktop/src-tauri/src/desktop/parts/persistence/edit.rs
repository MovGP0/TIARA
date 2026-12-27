//! Keep the original `KiCad` definitions alongside the resolved TIARA model.
//! Reparse a private staged library before publishing edits so inheritance,
//! search fields and cached drawings cannot diverge.
use super::super::Edit;
use super::search::owner;
use super::{Collection, Component, Path, Result, SymbolStore, error};
use std::io::{BufWriter, Write};
use tempfile::NamedTempFile;
use tiara_format_kicad_symbol::Symbols;

struct Change {
    slot: usize,
    replacement: Option<String>,
}

impl Collection {
    pub(super) const fn end(&self) -> usize {
        self.first_slot + self.entries
    }

    fn replacement(&self, edit: &Edit) -> Result<Change> {
        let slot = if edit.action == "add" {
            self.end()
        } else {
            edit.id
                .filter(|id| (self.first_slot..self.end()).contains(id))
                .ok_or("Select a current symbol in this library.")?
        };
        let replacement = match edit.action.as_str() {
            "delete" if self.entries == 1 => {
                return Err("Use Remove to delete the last symbol and its library.".into());
            }
            "delete" => None,
            "add" | "replace" => {
                let text = edit.text.as_deref().ok_or("Missing KiCad definition.")?;
                let _ = Symbols::definition_name(text)?;
                Some(if let Some(fields) = &edit.fields {
                    Symbols::edit_definition(text, fields)?
                } else {
                    text.to_owned()
                })
            }
            _ => return Err("Unknown symbol edit.".into()),
        };
        Ok(Change { slot, replacement })
    }
}

impl SymbolStore {
    pub(super) fn current(&self, library: &str, revision: usize) -> Result<Collection> {
        self.read()?
            .get(&revision)
            .filter(|g| g.library == library)
            .cloned()
            .ok_or_else(|| "Library changed. Refresh and retry.".into())
    }

    pub(in super::super) fn format(&self, library: &str, revision: usize) -> Result<String> {
        Ok(self.current(library, revision)?.source_kind)
    }

    pub(in super::super) fn definition(&self, id: usize) -> Result<String> {
        let directory = self.read()?;
        if owner(&directory, id)?.source_kind != "kicad_sym" {
            return Err("Only KiCad libraries have editable symbol definitions.".into());
        }
        self.raw(id)
    }

    fn raw(&self, id: usize) -> Result<String> {
        match self.stored(id)?.source {
            tiara_parts::SymbolSource::KiCad { definition, .. } => Ok(definition),
            _ => Err("This library has no KiCad source.".into()),
        }
    }

    // The writer lock protects this snapshot from reclamation. Ordinary
    // searches continue using the published generation throughout the write.
    fn write_to(
        &self,
        group: &Collection,
        change: Option<&Change>,
        file: &mut NamedTempFile,
    ) -> Result<()> {
        let mut out = BufWriter::new(file);
        writeln!(
            out,
            "(kicad_symbol_lib (version {}) (generator \"TIARA\")",
            group.format_version
        )
        .map_err(error)?;
        for slot in group.first_slot..=group.end() {
            if let Some(update) = change.filter(|c| c.slot == slot) {
                if let Some(text) = &update.replacement {
                    writeln!(out, "{text}").map_err(error)?;
                }
            } else if slot < group.end() {
                writeln!(out, "{}", self.raw(slot)?).map_err(error)?;
            }
        }
        writeln!(out, ")").map_err(error)?;
        out.flush().map_err(error)
    }

    pub(in super::super) fn export(
        &self,
        library: &str,
        revision: usize,
        destination: &Path,
    ) -> Result<()> {
        self.export_as(library, revision, destination, None)
    }

    pub(in super::super) fn export_as(
        &self,
        library: &str,
        revision: usize,
        destination: &Path,
        conversion: Option<(&str, bool)>,
    ) -> Result<()> {
        let _guard = self.writer.lock().map_err(error)?;
        let group = self.current(library, revision)?;
        let format = conversion.map_or(group.source_kind.as_str(), |(target, _)| target);
        if !destination
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case(format))
        {
            return Err(format!("Choose a .{format} file."));
        }
        if destination.exists() || destination == Path::new(&group.source_path) {
            return Err("Choose a new file to keep the original library intact.".into());
        }
        let mut file =
            NamedTempFile::new_in(destination.parent().ok_or("Missing destination folder.")?)
                .map_err(error)?;
        if let Some((target, accepted)) = conversion {
            let preview = self.convert(&group, target, file.as_file_mut())?;
            if !accepted && !preview.warnings.is_empty() {
                return Err("Review and accept the conversion warnings before exporting.".into());
            }
        } else if group.source_kind == "kicad_sym" {
            self.write_to(&group, None, &mut file)?;
        } else {
            self.export_archive(&group, &mut file)?;
        }
        file.as_file().sync_all().map_err(error)?;
        file.persist_noclobber(destination).map_err(error)?;
        Ok(())
    }

    pub(in super::super) fn change(
        &self,
        library: &str,
        revision: usize,
        edit: &Edit,
        validate: &mut dyn FnMut(&str, &Component) -> Result<()>,
    ) -> Result<(String, usize)> {
        let mut next = self.writer.lock().map_err(error)?;
        let mut group = self.current(library, revision)?;
        if group.source_kind != "kicad_sym" {
            return Err("Convert this library to KiCad and import the copy before editing.".into());
        }
        let update = if edit.action == "rename" {
            let name = edit.name.as_deref().unwrap_or_default().trim();
            if name.is_empty()
                || name.len() > 255
                || name.contains([':', '/', '\\'])
                || name.chars().any(char::is_control)
            {
                return Err("Enter a library name without paths or colons.".into());
            }
            if self.read()?.values().any(|g| g.library == name) {
                return Err("This library name is already in use.".into());
            }
            name.clone_into(&mut group.library);
            None
        } else {
            Some(group.replacement(edit)?)
        };
        let mut file = NamedTempFile::new().map_err(error)?;
        self.write_to(&group, update.as_ref(), &mut file)?;
        let offset = update
            .as_ref()
            .filter(|c| c.replacement.is_some())
            .map_or(0, |c| c.slot - group.first_slot);
        let name = group.library.clone();
        group.first_slot = *next;
        group.entries = 0;
        group.edited = true;
        group.published = false;
        let first = self.stage(&mut next, group, Some(revision), &[], |emit| {
            Symbols::visit_definitions(file.path(), &mut |part, source, version| {
                validate(&name, &part)?;
                emit(part, source, version)
            })
        })?;
        drop(next);
        Ok((name, first + offset))
    }
}
