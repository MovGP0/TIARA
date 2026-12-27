use super::{Editor, context::DocumentContext, has_extension, schematic_file};
use std::io::Write;
use std::path::{Path, PathBuf};
use tempfile::NamedTempFile;

pub struct PreparedTinaExport {
    pub suggested_name: String,
    source: DocumentContext,
    source_file: Option<PathBuf>,
    bytes: Vec<u8>,
}

impl Editor {
    pub(crate) fn prepare_tina_export(&mut self) -> Result<PreparedTinaExport, String> {
        if self.sheet.inside_macro() {
            return Err("Return to the full circuit before exporting to TINA.".into());
        }
        let bytes = schematic_file::export_circuit(self.sheet.document(), &mut self.symbols)?;
        let name = self
            .path
            .as_deref()
            .and_then(Path::file_stem)
            .and_then(std::ffi::OsStr::to_str)
            .unwrap_or("Circuit");
        Ok(PreparedTinaExport {
            suggested_name: format!("{name}.tsc"),
            source: DocumentContext::capture(self),
            source_file: self.path.clone(),
            bytes,
        })
    }

    pub(crate) fn export_tina_circuit(
        &self,
        prepared: &PreparedTinaExport,
        destination: Option<&Path>,
    ) -> Result<Option<PathBuf>, String> {
        let Some(destination) = destination else {
            return Ok(None);
        };
        if self.path != prepared.source_file || !prepared.source.is_current(self) {
            return Err("The circuit changed. Start Export TINA circuit again.".into());
        }
        let mut path = destination.to_owned();
        if path.extension().is_none() {
            path.set_extension("tsc");
        }
        if !has_extension(&path, "tsc") {
            return Err("Choose a TINA circuit (.tsc) file.".into());
        }
        self.protect_output_path(&path)?;
        if path.exists() {
            return Err("Choose a new file to preserve the existing circuit.".into());
        }
        let error = |why: std::io::Error| format!("{}: {why}", path.display());
        let mut file = NamedTempFile::new_in(path.parent().ok_or("Missing destination folder.")?)
            .map_err(error)?;
        file.write_all(&prepared.bytes).map_err(error)?;
        file.as_file().sync_all().map_err(error)?;
        file.persist_noclobber(&path)
            .map_err(|why| error(why.error))?;
        Ok(Some(path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::{Edit, Point};

    #[test]
    fn tina_copy_is_guarded_and_leaves_the_open_draft_alone() -> Result<(), String> {
        let dir = tempfile::tempdir().map_err(|why| why.to_string())?;
        let out = dir.path().join("export");
        let mut editor = Editor::default();
        let place = |x| Edit::Place {
            kind: "R".into(),
            at: Point::new(x, 0),
        };
        editor.edit(place(0))?;
        let stale = editor.prepare_tina_export()?;
        assert!(editor.export_tina_circuit(&stale, None)?.is_none());
        editor.edit(place(20))?;
        assert!(editor.export_tina_circuit(&stale, Some(&out)).is_err());
        let current = editor.prepare_tina_export()?;
        assert!(
            editor
                .export_tina_circuit(&current, Some(&out.with_extension("tsm")))
                .is_err()
        );
        let path = editor
            .export_tina_circuit(&current, Some(&out))?
            .ok_or("Missing TSC")?;
        assert_eq!(path, out.with_extension("tsc"));
        assert!(editor.path.is_none());
        assert!(editor.is_modified());
        assert!(editor.export_tina_circuit(&current, Some(&path)).is_err());
        let mut fresh = Editor::default();
        assert_eq!(fresh.open(&path)?.parts.len(), 2);
        assert!(fresh.native_file);
        let copy = fresh.prepare_tina_export()?;
        assert_eq!(copy.bytes, current.bytes);
        Ok(())
    }
}
