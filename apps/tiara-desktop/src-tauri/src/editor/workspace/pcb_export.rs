//! Capture the active project and package catalogue before starting a worker.
//! The picker can outlive a tab or a library change.
use super::{DocumentContext, Editor, Workspace, output_path, packages::Libraries};
use std::{fs, path::Path};
use tiara_core::pcb_export::{self, Output};
use tiara_formats::atomic_file;

pub struct Export {
    context: DocumentContext,
    packages: Libraries,
    // The native panel registry is the sole owner. Closing the window
    // immediately restores the normal active-sheet restriction.
    pub(crate) detached: std::sync::Weak<()>,
    pub(crate) stem: String,
    pub(crate) path: Option<std::path::PathBuf>,
}

impl Workspace {
    pub(crate) fn prepare_pcb(&self, owner: &str) -> Result<Export, String> {
        let editor = self.active();
        if owner != editor.interactive_owner() {
            return Err("The active schematic changed. Restart PCB export.".into());
        }
        if editor.sheet.inside_macro() {
            return Err("Return to the top-level schematic before exporting a PCB.".into());
        }
        let name = self.open[self.active].name();
        Ok(Export {
            context: DocumentContext::capture(editor),
            packages: self.packages.for_export(),
            detached: std::sync::Weak::new(),
            path: editor.path.clone(),
            stem: Path::new(&name)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Board")
                .to_owned(),
        })
    }
}

impl Export {
    pub(crate) fn fpl_roots(&self) -> impl Iterator<Item = (&'static str, &Path)> {
        self.packages.fpl_roots()
    }

    pub(crate) fn board(&self) -> Result<tiara_circuit::pcb::Board, String> {
        self.packages.project(self.context.document())
    }

    pub(crate) fn renamed_board(
        &self,
        doc: &tiara_circuit::schematic_document::Document,
    ) -> Result<tiara_circuit::pcb::Board, String> {
        self.packages.project(doc)
    }

    pub(crate) fn linked_editor<'a>(&self, workspace: &'a Workspace) -> Result<&'a Editor, String> {
        let changed = "The schematic or PCB library changed. Restart PCB Design.";
        if !self.packages.same_catalogue(&workspace.packages) {
            return Err(changed.into());
        }
        workspace
            .open
            .iter()
            .enumerate()
            .filter(|(index, _)| *index == workspace.active || self.detached.strong_count() > 0)
            .map(|(_, tab)| &tab.editor)
            .find(|editor| editor.path == self.path && self.context.is_current(editor))
            .ok_or_else(|| changed.into())
    }

    pub(crate) fn check_owner(&self, workspace: &Workspace) -> Result<(), String> {
        self.linked_editor(workspace).map(|_| ())
    }

    pub(crate) fn encode(&self) -> Result<Output, String> {
        let board = self.board()?;
        pcb_export::encode(&board, self.packages.name())
    }

    pub(crate) fn write(
        &self,
        workspace: &Workspace,
        output: &Output,
        path: &Path,
        component_path: Option<&Path>,
    ) -> Result<(), String> {
        if !self.context.is_current(workspace.active())
            || workspace.packages.name() != self.packages.name()
        {
            return Err("The schematic or PCB library changed. Restart PCB export.".into());
        }
        let check = |file: &Path, extension: &str| {
            if !file
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case(extension))
            {
                return Err(format!("Choose a .{extension} file for PCB export."));
            }
            workspace.protect_output_path(file)?;
            match fs::symlink_metadata(file) {
                Ok(info) if !info.is_file() => {
                    Err(format!("{} is not a regular file.", file.display()))
                }
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
                _ => Ok(()),
            }
        };
        check(path, output.extension)?;
        match (&output.components, component_path) {
            (None, None) => write_file(path, &output.contents),
            (Some(list), Some(cmp)) => {
                check(cmp, "cmp")?;
                if cmp.exists() && output_path::same_destination(cmp, path)? {
                    return Err("Choose separate PCB component and connection files.".into());
                }
                write_pair(cmp, list, path, &output.contents)
            }
            _ => Err("Missing or unexpected REDAC component list.".into()),
        }
    }
}

fn write_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    atomic_file::write(path, bytes).map_err(|why| format!("{}: {why}", path.display()))
}

// The two destinations may be on different volumes. Keep the old component
// file beside its replacement until the connections have also been saved.
fn write_pair(cmp: &Path, list: &[u8], path: &Path, net: &[u8]) -> Result<(), String> {
    let backup = if cmp.try_exists().map_err(|e| e.to_string())? {
        let folder = tempfile::tempdir_in(cmp.parent().ok_or("Missing component list folder.")?)
            .map_err(|e| e.to_string())?;
        let original = folder.path().join("original.cmp");
        fs::copy(cmp, &original).map_err(|e| format!("Cannot back up {}: {e}", cmp.display()))?;
        Some((folder, original))
    } else {
        None
    };
    write_file(cmp, list)?;
    if let Err(why) = write_file(path, net) {
        if let Some((folder, original)) = backup {
            if let Err(error) = fs::rename(&original, cmp) {
                let _ = folder.keep();
                return Err(format!(
                    "{why}. Could not restore {} ({error}). Original saved at {}.",
                    cmp.display(),
                    original.display()
                ));
            }
        } else {
            fs::remove_file(cmp)
                .map_err(|error| format!("{why}. Could not remove {}: {error}", cmp.display()))?;
        }
        return Err(why);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
