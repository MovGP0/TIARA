//! Keep the original `KiCad` definitions alongside the resolved TIARA model.
//! Reparse a private staged library before publishing edits so inheritance,
//! search fields and cached drawings cannot diverge.
use super::super::Edit;
use super::search::owner;
use super::{Collection, Component, Path, Result, SymbolStore, error};
use crate::desktop::parts::LibraryFormat;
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
        let (slot, replacement) = match edit {
            Edit::Replace { id, .. } | Edit::Delete { id }
                if !(self.first_slot..self.end()).contains(id) =>
            {
                return Err("Select a current symbol in this library.".into());
            }
            Edit::Delete { .. } if self.entries == 1 => {
                return Err("Use Remove to delete the last symbol and its library.".into());
            }
            Edit::Delete { id } => (*id, None),
            Edit::Replace { id, text, fields } => {
                let _ = Symbols::definition_name(text)?;
                let definition = match fields {
                    Some(fields) => Symbols::edit_definition(text, fields)?,
                    None => text.clone(),
                };
                (*id, Some(definition))
            }
            Edit::Add { text } => {
                let _ = Symbols::definition_name(text)?;
                (self.end(), Some(text.clone()))
            }
            Edit::Rename { .. } => return Err("A rename does not replace a symbol.".into()),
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

    pub(in super::super) fn format(&self, library: &str, revision: usize) -> Result<LibraryFormat> {
        self.current(library, revision)?.format()
    }

    pub(in super::super) fn definition(&self, id: usize) -> Result<String> {
        let directory = self.read()?;
        if owner(&directory, id)?.format()? != LibraryFormat::KiCad {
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
        for slot in group.first_slot..group.end() {
            let row = self.stored(slot)?;
            let tiara_parts::SymbolSource::KiCad { definition, .. } = row.source else {
                return Err("Missing KiCad definition.".into());
            };
            // Legacy imports and databases created before source context
            // was stored have only bare definitions.
            let context = row.context.as_ref();
            if let Some(frame) = context {
                out.write_all(frame.before.as_bytes()).map_err(error)?;
            } else if slot == group.first_slot {
                writeln!(
                    out,
                    "(kicad_symbol_lib (version {}) (generator \"TIARA\")",
                    group.format_version
                )
                .map_err(error)?;
            }
            let text = change
                .filter(|c| c.slot == slot)
                .map_or(Some(definition.as_str()), |c| c.replacement.as_deref());
            if let Some(text) = text {
                out.write_all(text.as_bytes()).map_err(error)?;
            }
            if slot + 1 == group.end()
                && let Some(add) = change
                    .filter(|c| c.slot == group.end())
                    .and_then(|c| c.replacement.as_deref())
            {
                write!(out, "\n{add}").map_err(error)?;
            }
            if let Some(frame) = context {
                out.write_all(frame.after.as_bytes()).map_err(error)?;
            } else {
                writeln!(out).map_err(error)?;
                if slot + 1 == group.end() {
                    writeln!(out, ")").map_err(error)?;
                }
            }
        }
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
        conversion: Option<(LibraryFormat, bool)>,
    ) -> Result<()> {
        let _guard = self.writer.lock().map_err(error)?;
        let group = self.current(library, revision)?;
        let format = conversion.map_or(group.format()?, |(target, _)| target);
        if !destination
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case(format.extension()))
        {
            return Err(format!("Choose a .{} file.", format.extension()));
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
        } else if group.format()? == LibraryFormat::KiCad {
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
        if group.format()? != LibraryFormat::KiCad {
            return Err("Convert this library to KiCad and import the copy before editing.".into());
        }
        let update = if let Edit::Rename { name } = edit {
            let name = name.trim();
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
            Symbols::visit_library(&[file.path()], &mut |row| {
                validate(&name, &row.component)?;
                emit(row)
            })
        })?;
        drop(next);
        Ok((name, first + offset))
    }
}
