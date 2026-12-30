//! Schematic recovery captures never advance a user's save checkpoint.

use super::super::has_extension;
use super::{Editor, OpenDocument, Snapshot, Workspace};
use std::path::{Path, PathBuf};
use tiara_circuit::schematic_document::Sheet;
use tiara_core::{macro_file, schematic_file};
use tiara_format_ports::Export;

impl Workspace {
    /// Capture every changed, named project independently of the active tab.
    /// A failed encoder must not suppress the other tabs' recovery copies.
    pub(crate) fn autosave_schematics(&self) -> Vec<Result<(PathBuf, Vec<u8>), String>> {
        self.open
            .iter()
            .filter_map(|tab| {
                let editor = &tab.editor;
                let path = editor.path.as_deref()?;
                if path.file_stem()?.eq_ignore_ascii_case("Noname")
                    || !(has_extension(path, "tsc") || has_extension(path, "tsm"))
                    || !editor.is_modified()
                {
                    return None;
                }
                Some(
                    capture(editor)
                        .map(|bytes| (path.to_owned(), bytes))
                        .map_err(|why| format!("{}: {why}", path.display())),
                )
            })
            .collect()
    }

    /// Reopen captured bytes in a fresh, unsaved tab. As in normal Open,
    /// symbol references resolve through the configured symbol libraries.
    /// Keep the original checkpoint protected without making it a save destination.
    pub(crate) fn recover_schematic(
        &mut self,
        source: &Path,
        bytes: &[u8],
    ) -> Result<Snapshot, String> {
        let stem = source.file_stem().ok_or("Missing recovery filename.")?;
        let mut editor = self.fresh_editor();
        let document = if has_extension(source, "tsc") {
            editor.native_file = true;
            schematic_file::read_bytes_with_symbols(bytes, &mut editor.symbols)
                .map_err(|why| why.to_string())?
        } else if has_extension(source, "tsm") {
            editor.macro_metadata = macro_file::decode(bytes).map_err(|why| why.to_string())?;
            std::mem::take(&mut editor.macro_metadata.circuit)
        } else {
            return Err("Recover a .tsc circuit or a .tsm macro.".into());
        };
        editor.sheet = Sheet::imported(document);
        editor.recovered_from = Some(source.to_owned());
        editor.sheet.set_faults_enabled(self.faults_enabled);
        editor.refresh_symbol_projection();
        editor.refresh_automatic_rules();

        // Only switch tabs after all fallible decoding is complete.
        self.stop_interactive();
        self.open.push(OpenDocument {
            editor,
            unnamed: format!("Recovered {}", stem.to_string_lossy()),
        });
        self.active = self.open.len() - 1;
        Ok(self.snapshot())
    }
}

impl Editor {
    /// A recovered document's first save must create a new file. Stage native
    /// checkpoint updates on a clone until the file is atomically accepted.
    pub(in crate::editor) fn save_new_recovery(&mut self, path: &Path) -> Result<Snapshot, String> {
        use std::io::Write;
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let mut output = tempfile::NamedTempFile::new_in(parent).map_err(|why| why.to_string())?;
        if self.native_file {
            let mut candidate = self.sheet.clone();
            let staged = output.into_temp_path();
            schematic_file::write_with_compression(&staged, &mut candidate, self.tsc_compression)
                .map_err(|why| why.to_string())?;
            staged
                .persist_noclobber(path)
                .map_err(|why| format!("Save the recovered circuit to a new file. {why}"))?;
            self.sheet = candidate;
        } else {
            output
                .write_all(&capture(self)?)
                .and_then(|()| output.as_file().sync_all())
                .map_err(|why| why.to_string())?;
            output
                .persist_noclobber(path)
                .map_err(|why| format!("Save the recovered macro to a new file. {why}"))?;
            self.sheet.mark_saved();
        }
        self.path = Some(path.to_owned());
        Ok(self.snapshot())
    }
}

fn capture(editor: &Editor) -> Result<Vec<u8>, String> {
    // Fold any pending macro edits into a copy of the complete project.
    let circuit = editor.sheet.project_document();
    let mut bytes = Vec::new();
    if editor.native_file {
        editor
            .tsc_compression
            .export(&circuit, &mut bytes)
            .map_err(|why| why.to_string())?;
    } else {
        let project = macro_file::Macro {
            circuit,
            ..editor.macro_metadata.clone()
        };
        macro_file::Tsm
            .export(&project, &mut bytes)
            .map_err(|why| why.to_string())?;
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Edit;
    use std::fs;
    use tiara_circuit::schematic_document::{Pin, Point};

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn native_fixture() -> PathBuf {
        Path::new(env!("TIARA_TEST_FIXTURES")).join("analog/rlc.tsc")
    }

    fn add_resistor(workspace: &mut Workspace) -> Result<(), String> {
        workspace.active_mut().edit(Edit::Place {
            kind: "R".into(),
            at: Point::new(1, 3),
        })?;
        Ok(())
    }

    #[test]
    fn captures_all_dirty_named_tabs_except_the_exact_placeholder() -> TestResult {
        let dir = tempfile::tempdir()?;
        let mut workspace = Workspace::default();
        for name in ["First.tsm", "Noname2.TSM", "nOnAmE.TsM", "Clean.tsm"] {
            workspace.new_document(false);
            workspace.active_mut().save(&dir.path().join(name))?;
            if name != "Clean.tsm" {
                add_resistor(&mut workspace)?;
            }
        }
        workspace.new_document(false);
        add_resistor(&mut workspace)?;
        let before = serde_json::to_value(workspace.snapshot())?;
        let captures = workspace
            .autosave_schematics()
            .into_iter()
            .collect::<Result<Vec<_>, _>>()?;
        assert_eq!(captures.len(), 2);
        for ((path, bytes), name) in captures.iter().zip(["First.tsm", "Noname2.TSM"]) {
            assert_eq!(path, &dir.path().join(name));
            assert_eq!(macro_file::decode(bytes)?.circuit.parts()[0].kind, "R");
            assert!(macro_file::read(path)?.circuit.is_empty());
        }
        assert_eq!(serde_json::to_value(workspace.snapshot())?, before);
        Ok(())
    }

    #[test]
    fn tsc_compression_applies_to_existing_and_future_tabs_only_on_save() -> TestResult {
        use schematic_file::TscCompression::{Raw, Zlib};
        let dir = tempfile::tempdir()?;
        let first = dir.path().join("first.tsc");
        let second = dir.path().join("second.tsc");
        let original = fs::read(native_fixture())?;
        fs::write(&first, &original)?;
        fs::write(&second, &original)?;
        let records = tiara_format_tsc::decode(&original)?.records;
        let mut workspace = Workspace::default();
        let tab = workspace.open(&first)?;
        workspace.configure_tsc_compression(Zlib);
        assert!(!workspace.snapshot().modified);
        assert_eq!(fs::read(&first)?, original);
        workspace.open(&second)?;
        for path in [&second, &first] {
            if path == &first {
                workspace.activate(&tab.document_id)?;
            }
            assert!(workspace.save_existing()?.is_some());
            let saved = tiara_format_tsc::decode(&fs::read(path)?)?;
            assert!(saved.compressed());
            assert_eq!(saved.records, records);
        }
        workspace.configure_tsc_compression(Raw);
        let copy = dir.path().join("copy.tsc");
        workspace.finish_save(&workspace.prepare_save(), Some(&copy))?;
        let saved = tiara_format_tsc::decode(&fs::read(&copy)?)?;
        assert!(!saved.compressed());
        assert_eq!(saved.records, records);
        assert!(tiara_format_tsc::decode(&fs::read(first)?)?.compressed());
        Ok(())
    }

    #[test]
    fn native_recovery_is_detached_and_autosave_does_not_move_the_checkpoint() -> TestResult {
        let dir = tempfile::tempdir()?;
        let source = dir.path().join("Filter.TSC");
        fs::copy(native_fixture(), &source)?;
        let saved = fs::read(&source)?;
        let mut workspace = Workspace::default();
        let initial = workspace.open(&source)?;
        workspace.configure_tsc_compression(schematic_file::TscCompression::Zlib);
        let id = initial
            .parts
            .iter()
            .find(|p| p.kind == "R")
            .ok_or("Missing resistor")?
            .id;
        workspace.active_mut().edit(Edit::Select {
            id: Some(id.number()),
        })?;
        workspace.active_mut().edit(Edit::Value {
            id: id.number(),
            value: "2k".into(),
        })?;
        let before = serde_json::to_value(workspace.snapshot())?;
        let (path, bytes) = workspace
            .autosave_schematics()
            .pop()
            .ok_or("Missing native capture")??;
        assert_eq!(source, path);
        assert_ne!(bytes, saved);
        assert!(tiara_format_tsc::decode(&bytes)?.compressed());
        assert_eq!(serde_json::to_value(workspace.snapshot())?, before);
        assert_eq!(workspace.prepare_save().path(), Some(source.as_path()));
        assert!(!workspace.active_mut().edit(Edit::Undo {})?.modified);
        assert!(workspace.autosave_schematics().is_empty());
        assert!(workspace.active_mut().edit(Edit::Redo {})?.modified);
        let recovered = workspace.recover_schematic(&path, &bytes)?;
        assert_ne!(recovered.document_id, initial.document_id);
        assert!(recovered.modified && !recovered.can_undo && !recovered.can_redo);
        assert_eq!(recovered.documents.len(), 2);
        assert!(
            recovered
                .parts
                .iter()
                .any(|p| p.kind == "R" && p.value == "2k")
        );
        assert!(workspace.save_existing()?.is_none());
        let save = workspace.prepare_save();
        assert!(save.native && save.path().is_none());
        assert_eq!(save.name, "Recovered Filter.tsc");
        assert!(workspace.finish_save(&save, Some(&source)).is_err());
        workspace.configure_tsc_compression(schematic_file::TscCompression::Raw);
        let copy = dir.path().join("Copy.tsc");
        assert!(!workspace.finish_save(&save, Some(&copy))?.modified);
        let raw = tiara_format_tsc::decode(&fs::read(&copy)?)?;
        assert!(!raw.compressed());
        assert_eq!(raw.records, tiara_format_tsc::decode(&bytes)?.records);
        workspace.configure_tsc_compression(schematic_file::TscCompression::Zlib);
        workspace.save_existing()?;
        assert_eq!(fs::read(copy)?, bytes);
        assert_eq!(fs::read(&source)?, saved);
        assert!(workspace.activate(&initial.document_id)?.modified);
        assert!(!workspace.active_mut().edit(Edit::Undo {})?.modified);
        Ok(())
    }

    #[test]
    fn fresh_workspace_keeps_the_original_and_its_alias_protected_after_save_as() -> TestResult {
        let dir = tempfile::tempdir()?;
        for extension in ["tsc", "tsm"] {
            let source = dir.path().join(format!("Source.{extension}"));
            let alias = dir.path().join(format!("Alias.{extension}"));
            let occupied = dir.path().join(format!("Existing.{extension}"));
            let copy = dir.path().join(format!("Restored.{extension}"));
            if extension == "tsc" {
                fs::copy(native_fixture(), &source)?;
            } else {
                macro_file::write(&source, &macro_file::Macro::default())?;
            }
            fs::hard_link(&source, &alias)?;
            fs::write(&occupied, b"preserve")?;
            let original = fs::read(&source)?;
            let mut workspace = Workspace::default();
            let recovered = workspace.recover_schematic(&source, &original)?;
            let first = workspace.prepare_save();
            assert!(first.path().is_none() && workspace.save_existing()?.is_none());
            for path in [&source, &alias, &occupied] {
                assert!(workspace.finish_save(&first, Some(path)).is_err());
                assert!(workspace.prepare_save().path().is_none() && workspace.snapshot().modified);
            }
            assert_eq!(fs::read(&occupied)?, b"preserve");
            assert!(!workspace.finish_save(&first, Some(&copy))?.modified);
            assert!(workspace.save_existing()?.is_some());
            for path in [&source, &alias] {
                assert!(workspace.protect_output_path(path).is_err());
                assert!(workspace.active_mut().save(path).is_err());
            }
            assert_eq!(workspace.prepare_save().path(), Some(copy.as_path()));
            assert_eq!(fs::read(&source)?, original);
            workspace.new_document(false);
            workspace.protect_output_path(&source)?;
            workspace.activate(&recovered.document_id)?;
            assert!(
                workspace
                    .active_mut()
                    .open(&dir.path().join("Missing.tsc"))
                    .is_err()
            );
            assert!(workspace.protect_output_path(&source).is_err());
            workspace.active_mut().open(&source)?;
            assert!(workspace.active().recovered_from.is_none());
            workspace.recover_schematic(&source, &original)?;
            workspace.active_mut().new_document();
            assert!(workspace.active().recovered_from.is_none());
        }
        Ok(())
    }

    #[test]
    fn captures_pending_inner_edits_with_macro_inputs_and_metadata() -> TestResult {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("Gain.tsm");
        let mut outer = Sheet::default();
        let input = Pin::new("IN", Point::new(-2, 0));
        let instance = outer.place_pinned("Macro", Point::new(5, 5), vec![input.clone()]);
        let mut inner = Sheet::default();
        inner.place("R", Point::new(3, 5));
        assert!(outer.set_macro_body(instance, inner.project_document()));
        let project = macro_file::Macro {
            name: "Gain block".into(),
            label: "U".into(),
            parameters: "Gain=3".into(),
            circuit: outer.project_document(),
        };
        macro_file::write(&path, &project)?;
        let saved = fs::read(&path)?;
        let mut workspace = Workspace::default();
        let source = workspace.open(&path)?;
        let editor = workspace.active_mut();
        editor.sheet.select(instance, false);
        editor.enter_macro_scope()?;
        editor.edit(Edit::Place {
            kind: "C".into(),
            at: Point::new(15, 2),
        })?;
        let active = serde_json::to_value(workspace.snapshot())?;
        let (_, bytes) = workspace
            .autosave_schematics()
            .pop()
            .ok_or("Missing macro capture")??;
        assert_eq!(serde_json::to_value(workspace.snapshot())?, active);
        assert_eq!(workspace.snapshot().macro_depth, 1);
        assert!(!workspace.active_mut().edit(Edit::Undo {})?.modified);
        assert!(workspace.autosave_schematics().is_empty());
        let recovered = workspace.recover_schematic(&path, &bytes)?;
        assert_ne!(source.document_id, recovered.document_id);
        assert!(recovered.modified && !recovered.can_undo);
        assert_eq!(recovered.macro_depth, 0);
        assert_eq!(recovered.parts[0].pins, [input]);
        let save = workspace.prepare_save();
        assert!(!save.native && save.path().is_none());
        assert_eq!(save.name, "Recovered Gain.tsm");
        let copy = dir.path().join("copy.tsm");
        workspace.finish_save(&save, Some(&copy))?;
        let reopened = macro_file::read(&copy)?;
        assert_eq!(reopened.name, project.name);
        assert_eq!(reopened.label, project.label);
        assert_eq!(reopened.parameters, project.parameters);
        let body = reopened
            .circuit
            .macro_body(instance)
            .ok_or("Missing recovered body")?;
        assert_eq!(body.parts().len(), 2);
        assert_eq!(body.parts()[1].kind, "C");
        assert_eq!(fs::read(path)?, saved);
        Ok(())
    }

    #[test]
    fn failures_leave_every_tab_unchanged_and_do_not_block_other_captures() -> TestResult {
        let dir = tempfile::tempdir()?;
        let mut workspace = Workspace::default();
        let path = dir.path().join("Unsupported.tsc");
        fs::copy(native_fixture(), &path)?;
        let saved = fs::read(&path)?;
        workspace.open(&path)?;
        // Bypass normal interactive checks to exercise the writer's own refusal.
        workspace
            .active_mut()
            .sheet
            .place("Unknown device", Point::new(1, 2));
        workspace.new_document(false);
        let good = dir.path().join("Other.tsm");
        workspace.active_mut().save(&good)?;
        add_resistor(&mut workspace)?;
        let before = serde_json::to_value(workspace.snapshot())?;
        let results = workspace.autosave_schematics();
        assert_eq!(results.len(), 2);
        assert!(
            results[0]
                .as_ref()
                .is_err_and(|e| e.contains("Unsupported.tsc"))
        );
        assert!(results[1].as_ref().is_ok_and(|(file, _)| file == &good));
        for file in [&path, &good, &dir.path().join("Wrong.txt")] {
            assert!(workspace.recover_schematic(file, b"broken").is_err());
        }
        assert_eq!(serde_json::to_value(workspace.snapshot())?, before);
        assert_eq!(fs::read(path)?, saved);
        Ok(())
    }
}
