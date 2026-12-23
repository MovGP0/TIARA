use super::*;
use crate::{AnalysisRequest, Edit, TextInsertionAction};
use tiara_circuit::schematic_document::Point;

struct LibraryFolder(PathBuf);

impl LibraryFolder {
    fn new() -> Self {
        let number = super::super::NEXT_DOCUMENT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../.temp")
            .join(format!("reload-library-{}-{number}", std::process::id()));
        std::fs::create_dir_all(root.join("Spicelib")).unwrap();
        Self(root)
    }

    fn catalogue(&self, names: &[&str]) {
        let text = std::iter::once("Owned maker".to_owned())
            .chain(
                names
                    .iter()
                    .map(|name| format!("SUBCKT {name} IN OUT DEV:Owned [OpAmp]")),
            )
            .collect::<Vec<_>>()
            .join("\n");
        std::fs::write(self.0.join("Spicelib/owned.tld"), text).unwrap();
    }
}

impl Drop for LibraryFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(self.0.join("Spicelib/owned.tld"));
        let _ = std::fs::remove_dir(self.0.join("Spicelib"));
        let _ = std::fs::remove_file(self.0.join("Dev.ddb"));
        let _ = std::fs::remove_file(self.0.join("DEVICES.DDB"));
        let _ = std::fs::remove_dir(&self.0);
    }
}

#[test]
fn rereads_symbols_for_every_open_circuit() {
    use crate::symbol_fixture::ddb;
    use tiara_circuit::ddb_device::UNITS_PER_SQUARE;

    let folder = LibraryFolder::new();
    let path = folder.0.join("Dev.ddb");
    std::fs::write(&path, ddb(&[("Owned", 4)], 0)).unwrap();
    folder.catalogue(&["FIRST"]);
    let library = crate::ComponentLibrary::at(Some(&folder.0));
    let query = crate::CatalogueQuery {
        text: String::new(),
        category: String::new(),
        offset: 0,
    };
    let model_id = library.search(&query).unwrap().entries[0].id;
    let model = library.model(model_id).unwrap();
    let revision = library.snapshot().revision;
    let mut workspace = Workspace::default();
    let owners = [
        workspace.snapshot().document_id,
        workspace.new_document(false).document_id,
    ];
    workspace.reread_symbol_database(&library);
    for (owner, x) in owners.iter().zip([10, 20]) {
        workspace.activate(owner).unwrap();
        let editor = workspace.active_mut();
        editor.place_model(model, Point::new(x, 15)).unwrap();
        editor.edit(Edit::SelectAll {}).unwrap();
    }
    let before = owners
        .iter()
        .map(|owner| workspace.activate(owner).unwrap())
        .collect::<Vec<_>>();
    let finder = workspace.active_mut().open_finder(&library).unwrap();

    std::fs::write(&path, ddb(&[("Owned", 4)], UNITS_PER_SQUARE)).unwrap();
    folder.catalogue(&["NEW"]);
    let active = workspace.reread_symbol_database(&library);
    assert_eq!(active.document_id, owners[1]);
    assert_eq!(library.snapshot().revision, revision);
    assert_eq!(library.model(model_id).unwrap().name, "FIRST");
    assert!(
        workspace
            .active_mut()
            .search_finder(&finder.session, &library)
            .is_ok()
    );

    for (owner, before) in owners.iter().zip(before) {
        let mut after = workspace.activate(owner).unwrap();
        assert!(after.symbols[0].available);
        assert_ne!(after.symbols[0].primitives, before.symbols[0].primitives);
        // The changed drawing invalidates both previously rendered
        // images. Restore the original geometry and recompute only the
        // derived keys before comparing the rest of the snapshot.
        #[cfg(feature = "desktop")]
        {
            assert!(after.picture_source.is_some());
            assert_ne!(after.picture_source, before.picture_source);
        }
        #[cfg(all(windows, feature = "desktop"))]
        {
            assert!(after.clipboard_source.is_some());
            assert_ne!(after.clipboard_source, before.clipboard_source);
        }
        after.symbols.clone_from(&before.symbols);
        #[cfg(feature = "desktop")]
        {
            after.picture_source = picture_export::picture_source(&after);
        }
        #[cfg(all(windows, feature = "desktop"))]
        {
            after.clipboard_source = clipboard::artwork_source(&after);
        }
        assert_eq!(
            serde_json::to_value(after).unwrap(),
            serde_json::to_value(before).unwrap()
        );
    }

    assert!(
        workspace
            .active_mut()
            .edit(Edit::Undo {})
            .unwrap()
            .parts
            .is_empty()
    );
    workspace.reread_symbol_database(&library);
    let restored = workspace.active_mut().edit(Edit::Redo {}).unwrap();
    assert!(restored.symbols[0].available);

    std::fs::remove_file(path).unwrap();
    workspace.reread_symbol_database(&library);
    for owner in &owners {
        let document = workspace.activate(owner).unwrap();
        assert_eq!(document.parts[0].pins, restored.parts[0].pins);
        assert!(!document.symbols[0].available);
        assert!(document.symbols[0].notices[0].contains("symbol unavailable"));
    }
}

#[test]
fn rereading_native_symbols_retains_the_original_terminal_layout() {
    use crate::symbol_fixture::ddb;
    use tiara_circuit::ddb_device::UNITS_PER_SQUARE;

    let folder = LibraryFolder::new();
    let path = folder.0.join("DEVICES.DDB");
    std::fs::write(&path, ddb(&[("9", 4)], 0)).unwrap();
    let library = crate::ComponentLibrary::at(Some(&folder.0));
    let mut workspace = Workspace::default();
    workspace
        .new_native_document(Some(folder.0.clone()))
        .unwrap();
    workspace.reread_symbol_database(&library);
    let original = workspace
        .active_mut()
        .edit(Edit::Place {
            kind: "R".into(),
            at: Point::new(8, 8),
        })
        .unwrap();
    assert!(original.symbols[0].available);
    assert_eq!(original.parts[0].pins.len(), 2);

    std::fs::write(&path, ddb(&[("9", 4)], UNITS_PER_SQUARE)).unwrap();
    let changed = workspace.reread_symbol_database(&library);
    assert_eq!(changed.parts, original.parts);
    assert!(changed.symbols[0].available);
    assert_ne!(
        changed.symbols[0].primitives,
        original.symbols[0].primitives
    );

    std::fs::write(&path, ddb(&[("9", 6)], 0)).unwrap();
    let incompatible = workspace.reread_symbol_database(&library);
    assert_eq!(incompatible.parts, original.parts);
    assert!(!incompatible.symbols[0].available);
    assert!(incompatible.symbols[0].notices[0].contains("saved pins differ"));
}

#[test]
fn library_reload_reads_changed_files_and_preserves_all_documents_and_analysis() {
    let folder = LibraryFolder::new();
    folder.catalogue(&["FIRST", "SECOND"]);
    let mut library = crate::ComponentLibrary::at(Some(&folder.0));
    let query = crate::CatalogueQuery {
        text: String::new(),
        category: String::new(),
        offset: 0,
    };
    let old = library.search(&query).unwrap();
    assert_eq!(library.model(old.entries[0].id).unwrap().name, "FIRST");
    let mut workspace = Workspace::default();
    let first = workspace.new_document(true).document_id;
    let request = workspace
        .active_mut()
        .prepare_analysis(AnalysisRequest::OperatingPoint)
        .unwrap();
    let run = request.execute().unwrap();
    workspace
        .active_mut()
        .finish_analysis(&request, run)
        .unwrap();
    let second = workspace.new_document(true).document_id;
    workspace.active_mut().edit(Edit::SelectAll {}).unwrap();
    workspace
        .active_mut()
        .edit(Edit::Move { dx: 1, dy: 2 })
        .unwrap();
    let owners = [first, second];
    let mut searches = Vec::new();
    let mut before = Vec::new();
    for owner in &owners {
        workspace.activate(owner).unwrap();
        let finder = workspace.active_mut().open_finder(&library).unwrap();
        workspace
            .active_mut()
            .change_finder_input(
                &finder.session,
                "resistor".into(),
                Some(tiara_core::component_finder::MatchPosition::Anywhere),
            )
            .unwrap();
        searches.push(
            workspace
                .active_mut()
                .search_finder(&finder.session, &library)
                .unwrap(),
        );
        before.push((
            serde_json::to_value(workspace.snapshot()).unwrap(),
            serde_json::to_value(workspace.active_mut().analysis_status()).unwrap(),
        ));
    }
    // The file reader sorts by name; the new part moves FIRST's old position.
    folder.catalogue(&["SECOND", "FIRST", "AARDVARK"]);
    let reloaded =
        workspace.replace_library(&mut library, crate::ComponentLibrary::at(Some(&folder.0)));
    assert_eq!(reloaded.library.total_models, 3);
    assert!(reloaded.message.starts_with("3 parts in 1 categories"));
    assert!(library.model(old.entries[0].id).is_err());
    let fresh = library.search(&query).unwrap();
    assert_eq!(library.model(fresh.entries[0].id).unwrap().name, "AARDVARK");
    for ((owner, search), (document, status)) in owners.iter().zip(searches).zip(before) {
        workspace.activate(owner).unwrap();
        assert_eq!(
            serde_json::to_value(workspace.snapshot()).unwrap(),
            document
        );
        assert_eq!(
            serde_json::to_value(workspace.active_mut().analysis_status()).unwrap(),
            status
        );
        assert!(
            workspace
                .active_mut()
                .search_finder(&search.session, &library)
                .is_err()
        );
        assert!(
            workspace
                .active_mut()
                .insert_finder(&search.session, &search.revision, &library)
                .is_err()
        );
    }
    let current = workspace.active_mut().open_finder(&library).unwrap();
    assert_eq!(current.history, ["resistor"]);
}

#[test]
fn reload_with_no_installation_reports_absence_without_editing_the_circuit() {
    let mut workspace = Workspace::default();
    workspace.new_document(true);
    let before = serde_json::to_value(workspace.snapshot()).unwrap();
    let mut library = crate::ComponentLibrary::default();
    let old_revision = library.snapshot().revision;
    let result = workspace.replace_library(&mut library, crate::ComponentLibrary::at(None));
    assert_eq!(result.message, "No installed library was found to read.");
    assert!(!result.library.installed);
    assert_ne!(result.library.revision, old_revision);
    assert_eq!(serde_json::to_value(result.document).unwrap(), before);
}

#[test]
fn library_reload_keeps_placed_model_identity_pins_and_rendering() {
    let mut workspace = Workspace::default();
    let mut entry = tiara_circuit::device_catalogue::read_line(
        "SUBCKT STORED LEFT RIGHT DEV:Owned [OpAmp]",
        "Owned maker",
    )
    .unwrap();
    entry.symbol = tiara_circuit::device_catalogue::Symbol::Automatic(entry.pins.clone());
    workspace
        .active_mut()
        .place_model(&entry, Point::new(12, 17))
        .unwrap();
    let before = serde_json::to_value(workspace.snapshot()).unwrap();
    assert!(!workspace.snapshot().symbols[0].primitives.is_empty());
    let mut library = crate::ComponentLibrary::default();
    let result = workspace.replace_library(&mut library, crate::ComponentLibrary::at(None));
    assert_eq!(serde_json::to_value(result.document).unwrap(), before);
    workspace.active_mut().edit(Edit::Undo {}).unwrap();
    assert!(workspace.snapshot().parts.is_empty());
    workspace.active_mut().edit(Edit::Redo {}).unwrap();
    assert_eq!(serde_json::to_value(workspace.snapshot()).unwrap(), before);
}

pub(super) struct TestFile(pub(super) PathBuf);

impl TestFile {
    pub(super) fn new() -> Result<Self, String> {
        Self::with_extension("tsm")
    }

    fn with_extension(extension: &str) -> Result<Self, String> {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../.temp");
        std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
        let number = super::super::NEXT_DOCUMENT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Ok(Self(folder.join(format!(
            "workspace-{}-{number}.{extension}",
            std::process::id()
        ))))
    }
}

#[test]
fn new_native_circuit_and_macro_have_separate_save_formats() -> Result<(), String> {
    let mut workspace = Workspace::default();
    workspace.active_mut().edit(Edit::Place {
        kind: "R".into(),
        at: Point::new(0, 0),
    })?;
    let draft = workspace.snapshot();
    let native = workspace.new_native_document(None)?;
    assert_eq!(native.format, super::super::Format::Tsc);
    assert!(native.parts.is_empty() && !native.modified);
    let save = workspace.prepare_save();
    assert!(save.native && save.path().is_none());
    assert_eq!(save.name, "Noname1.tsc");
    assert_eq!(
        workspace.finish_save(&save, None)?.document_id,
        native.document_id
    );
    assert!(workspace.prepare_save().path().is_none());
    let macro_tab = workspace.new_document(false);
    assert_eq!(macro_tab.format, super::super::Format::Tsm);
    assert_eq!(workspace.prepare_save().name, "Noname2.tsm");
    let preserved = workspace.activate(&draft.document_id)?;
    assert_eq!(preserved.parts, draft.parts);
    assert!(preserved.modified);
    Ok(())
}

#[test]
fn newly_authored_native_divider_saves_and_reopens_with_its_text_and_voltage() -> Result<(), String>
{
    let Some(installation) = std::env::var_os("TIARA_TINA_HOME").map(PathBuf::from) else {
        return Ok(());
    };
    let file = TestFile::with_extension("tsc")?;
    let mut workspace = Workspace::default();
    workspace.new_native_document(Some(installation))?;
    let editor = workspace.active_mut();
    for (kind, at, value) in [
        ("V", Point::new(10, 15), Some("10")),
        ("R", Point::new(15, 12), Some("2")),
        ("R", Point::new(26, 12), Some("8")),
        ("GND", Point::new(10, 22), None),
        ("GND", Point::new(33, 22), None),
    ] {
        let placed = editor.edit(Edit::Place {
            kind: kind.into(),
            at,
        })?;
        if let Some(value) = value {
            let part = placed.parts.last().ok_or("Missing newly placed part")?;
            editor.edit(Edit::Value {
                id: part.id.number(),
                value: value.into(),
            })?;
        }
    }
    for ((x1, y1), (x2, y2)) in [
        ((10, 15), (10, 12)),
        ((10, 12), (15, 12)),
        ((20, 12), (26, 12)),
        ((31, 12), (33, 12)),
        ((33, 12), (33, 22)),
        ((15, 15), (15, 22)),
        ((15, 22), (10, 22)),
    ] {
        editor.edit_with_wire_routing(
            Edit::Wire {
                from: Point::new(x1, y1),
                to: Point::new(x2, y2),
            },
            false,
        )?;
    }
    let text = editor.open_insert_text(&editor.interactive_owner(), Point::new(10, 7))?;
    let label = "Output at 8 V";
    workspace.change_insert_text(
        &text.session,
        TextInsertionAction::Accept { body: label.into() },
    )?;
    let expected_voltage = 10.0 * 8.0 / (2.0 + 8.0);
    assert!((native_divider_voltage(workspace.active_mut())? - expected_voltage).abs() < 1e-10);
    let save = workspace.prepare_save();
    assert!(workspace.finish_save(&save, None)?.modified);
    assert!(!file.0.exists());
    let saved = workspace.finish_save(&save, Some(&file.0))?;
    assert!(!saved.modified);
    let saved_bytes = std::fs::read(&file.0).map_err(|why| why.to_string())?;
    let checkpoint = serde_json::to_value(workspace.snapshot()).map_err(|why| why.to_string())?;
    assert!(
        workspace
            .active_mut()
            .edit(Edit::Place {
                kind: "D".into(),
                at: Point::new(40, 16)
            })
            .is_err()
    );
    assert_eq!(
        serde_json::to_value(workspace.snapshot()).map_err(|why| why.to_string())?,
        checkpoint
    );
    assert_eq!(
        std::fs::read(&file.0).map_err(|why| why.to_string())?,
        saved_bytes
    );

    let mut reopened = Workspace::default();
    let loaded = reopened.open(&file.0)?;
    assert_eq!(loaded.parts.len(), 5);
    assert_eq!(loaded.wires.len(), 7);
    let note = loaded.notes.first().ok_or("Missing saved text")?;
    assert_eq!(note.text, label);
    assert!((native_divider_voltage(reopened.active_mut())? - expected_voltage).abs() < 1e-10);
    reopened.active_mut().edit(Edit::Select {
        id: Some(note.id.number()),
    })?;
    assert!(
        reopened
            .active_mut()
            .edit(Edit::Move { dx: 1, dy: 0 })?
            .modified
    );
    assert!(!reopened.active_mut().edit(Edit::Undo {})?.modified);
    Ok(())
}

fn native_divider_voltage(editor: &Editor) -> Result<f64, String> {
    let node = tiara_circuit::spice_netlist::node_at(editor.sheet.document(), Point::new(20, 12))
        .ok_or("Divider output is missing")?;
    let output = editor.operating_point()?;
    let name = format!("V({node}) ");
    output
        .lines()
        .find_map(|line| line.strip_prefix(&name)?.trim().parse().ok())
        .ok_or_else(|| "Divider voltage is missing".into())
}

impl Drop for TestFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[test]
fn new_and_activation_keep_independent_edits_history_results_and_repeat() -> Result<(), String> {
    let mut workspace = Workspace::default();
    let first = workspace.new_document(true);
    workspace.active_mut().sheet.mark_saved();
    let prepared = workspace
        .active_mut()
        .prepare_analysis(AnalysisRequest::OperatingPoint)?;
    let run = prepared.execute()?;
    let run = workspace.active_mut().finish_analysis(&prepared, run)?;
    workspace.active_mut().edit(Edit::SelectAll {})?;
    workspace.active_mut().edit(Edit::Move { dx: 2, dy: 1 })?;
    let before = workspace.snapshot();
    assert!(before.modified && before.can_undo);
    let second = workspace.new_document(false);
    assert_eq!(second.documents.len(), 3);
    assert_eq!(second.name, "Noname2");
    assert!(!second.modified && !second.can_undo);
    assert!(!workspace.active_mut().analysis_status().can_repeat);
    workspace.active_mut().edit(Edit::Place {
        kind: "C".into(),
        at: Point::new(1, 2),
    })?;
    let returned = workspace.activate(&first.document_id)?;
    assert_eq!(returned.parts, before.parts);
    assert_eq!(returned.selected, before.selected);
    assert!(returned.can_undo && returned.modified);
    let status = workspace.active_mut().analysis_status();
    assert!(status.can_repeat);
    assert_eq!(status.result.ok_or("Missing retained result")?.id, run.id);
    workspace.active_mut().edit(Edit::Undo {})?;
    assert!(!workspace.snapshot().modified);
    assert_eq!(workspace.activate(&second.document_id)?.parts[0].kind, "C");
    assert!(workspace.activate("closed-document").is_err());
    assert_eq!(workspace.snapshot().document_id, second.document_id);
    Ok(())
}

#[test]
fn open_reuses_only_the_single_untouched_sheet_and_reactivates_without_reload() -> Result<(), String>
{
    let file = TestFile::new()?;
    let mut source = Editor::default();
    source.example();
    source.save(&file.0)?;
    let mut workspace = Workspace::default();
    let opened = workspace.open(&file.0)?;
    assert_eq!(opened.documents.len(), 1);
    workspace.active_mut().edit(Edit::SelectAll {})?;
    workspace.active_mut().edit(Edit::Move { dx: 3, dy: 0 })?;
    let contents = workspace.snapshot().parts;
    workspace.new_document(false);
    let alias = file
        .0
        .parent()
        .ok_or("Parent")?
        .join(".")
        .join(file.0.file_name().ok_or("Name")?);
    let activated = workspace.open(&alias)?;
    assert_eq!(activated.document_id, opened.document_id);
    assert_eq!(activated.documents.len(), 2);
    assert_eq!(activated.parts, contents);
    assert!(activated.modified);
    let before = serde_json::to_value(workspace.snapshot()).map_err(|error| error.to_string())?;
    assert!(
        workspace
            .open(Path::new("missing-workspace-file.tsm"))
            .is_err()
    );
    assert_eq!(
        serde_json::to_value(workspace.snapshot()).map_err(|error| error.to_string())?,
        before
    );
    let mut drawn = Workspace::default();
    drawn.active_mut().edit(Edit::Place {
        kind: "R".into(),
        at: Point::new(0, 0),
    })?;
    assert_eq!(drawn.open(&file.0)?.documents.len(), 2);
    let mut multiple = Workspace::default();
    multiple.new_document(false);
    assert_eq!(multiple.open(&file.0)?.documents.len(), 3);
    Ok(())
}

#[test]
fn save_picker_writes_its_owner_after_switching_and_refuses_other_open_paths() -> Result<(), String>
{
    let first_file = TestFile::new()?;
    let second_file = TestFile::new()?;
    let mut workspace = Workspace::default();
    let first = workspace.new_document(true);
    workspace.active_mut().edit(Edit::SelectAll {})?;
    workspace.active_mut().edit(Edit::Move { dx: 1, dy: 0 })?;
    let prepared = workspace.prepare_save();
    let second = workspace.new_document(false);
    workspace.active_mut().edit(Edit::Place {
        kind: "L".into(),
        at: Point::new(0, 0),
    })?;
    let saved = workspace.finish_save(&prepared, Some(&first_file.0))?;
    assert_eq!(saved.document_id, second.document_id);
    assert!(saved.modified);
    let loaded = tiara_core::macro_file::read(&first_file.0).map_err(|error| error.to_string())?;
    assert_eq!(loaded.circuit.parts().len(), first.parts.len());
    workspace.active_mut().save(&second_file.0)?;
    let bytes = std::fs::read(&second_file.0).map_err(|error| error.to_string())?;
    workspace.activate(&first.document_id)?;
    assert!(!workspace.snapshot().modified);
    let prepared = workspace.prepare_save();
    assert!(
        workspace
            .finish_save(&prepared, Some(&second_file.0))
            .is_err()
    );
    assert_eq!(
        std::fs::read(&second_file.0).map_err(|error| error.to_string())?,
        bytes
    );
    workspace.active_mut().edit(Edit::Place {
        kind: "C".into(),
        at: Point::new(8, 8),
    })?;
    assert!(
        workspace
            .finish_save(&prepared, Some(&first_file.0))
            .is_err()
    );
    assert!(workspace.finish_save(&prepared, None).is_ok());
    Ok(())
}

#[test]
fn exit_confirmation_covers_inactive_dirty_documents_and_rejects_new_work() -> Result<(), String> {
    let mut workspace = Workspace::default();
    workspace.active_mut().edit(Edit::Place {
        kind: "R".into(),
        at: Point::new(0, 0),
    })?;
    workspace.new_document(false);
    let prepared = workspace.prepare_close_all();
    assert_eq!(prepared.saves.len(), 1);
    assert_eq!(prepared.saves[0].name, "Noname.tsm");
    workspace.validate_close(&prepared)?;
    workspace.active_mut().edit(Edit::Place {
        kind: "L".into(),
        at: Point::new(0, 0),
    })?;
    assert!(workspace.validate_close(&prepared).is_err());
    let prepared = workspace.prepare_close_all();
    workspace.new_document(false);
    assert!(workspace.validate_close(&prepared).is_err());
    Ok(())
}

#[test]
fn save_all_writes_each_owner_skips_clean_named_circuits_and_keeps_the_active_tab()
-> Result<(), String> {
    let first_file = TestFile::new()?;
    let second_file = TestFile::new()?;
    let third_file = TestFile::new()?;
    let mut workspace = Workspace::default();
    workspace.active_mut().edit(Edit::Place {
        kind: "R".into(),
        at: Point::new(0, 0),
    })?;
    workspace.active_mut().save(&first_file.0)?;
    let id = workspace.snapshot().parts[0].id.number();
    workspace.active_mut().edit(Edit::Value {
        id,
        value: "2k".into(),
    })?;
    let second = workspace.new_document(false);
    workspace.active_mut().edit(Edit::Place {
        kind: "C".into(),
        at: Point::new(0, 0),
    })?;
    workspace.active_mut().save(&second_file.0)?;
    let clean_bytes = std::fs::read(&second_file.0).map_err(|error| error.to_string())?;
    workspace.new_document(false);
    workspace.activate(&second.document_id)?;
    let requests = workspace.prepare_save_all();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].path(), Some(first_file.0.as_path()));
    assert!(requests[1].path().is_none());
    for prepared in requests {
        let path = prepared.path().unwrap_or(&third_file.0);
        let snapshot = workspace.finish_save(&prepared, Some(path))?;
        assert_eq!(snapshot.document_id, second.document_id);
    }
    assert!(workspace.prepare_save_all().is_empty());
    assert!(
        workspace
            .snapshot()
            .documents
            .iter()
            .all(|tab| !tab.modified)
    );
    assert_eq!(
        std::fs::read(&second_file.0).map_err(|error| error.to_string())?,
        clean_bytes
    );
    assert_eq!(
        tiara_core::macro_file::read(&first_file.0)
            .map_err(|error| error.to_string())?
            .circuit
            .parts()[0]
            .value,
        "2k"
    );
    assert!(
        tiara_core::macro_file::read(&third_file.0)
            .map_err(|error| error.to_string())?
            .circuit
            .is_empty()
    );
    Ok(())
}

#[test]
fn save_all_cancel_failure_and_stale_source_keep_unsaved_work_and_prior_writes()
-> Result<(), String> {
    let first_file = TestFile::new()?;
    let mut workspace = Workspace::default();
    workspace.active_mut().edit(Edit::Place {
        kind: "R".into(),
        at: Point::new(0, 0),
    })?;
    let second = workspace.new_document(false);
    workspace.active_mut().edit(Edit::Place {
        kind: "C".into(),
        at: Point::new(0, 0),
    })?;
    let requests = workspace.prepare_save_all();
    workspace.finish_save(&requests[0], Some(&first_file.0))?;
    let written = std::fs::read(&first_file.0).map_err(|error| error.to_string())?;
    let cancelled = workspace.finish_save(&requests[1], None)?;
    assert_eq!(cancelled.document_id, second.document_id);
    assert!(!cancelled.documents[0].modified && cancelled.documents[1].modified);
    assert!(
        workspace
            .finish_save(&requests[1], Some(&first_file.0.join("bad.tsm")))
            .is_err()
    );
    assert!(workspace.snapshot().modified);
    workspace.active_mut().edit(Edit::Place {
        kind: "L".into(),
        at: Point::new(10, 0),
    })?;
    assert!(
        workspace
            .finish_save(&requests[1], Some(&first_file.0))
            .is_err()
    );
    assert_eq!(
        std::fs::read(&first_file.0).map_err(|error| error.to_string())?,
        written
    );
    assert_eq!(workspace.snapshot().parts.len(), 2);
    Ok(())
}

#[test]
fn macro_export_cannot_replace_another_open_circuit() -> Result<(), String> {
    let file = TestFile::new()?;
    let mut workspace = Workspace::default();
    workspace.active_mut().save(&file.0)?;
    let original = std::fs::read(&file.0).map_err(|error| error.to_string())?;
    workspace.new_document(true);
    let id = workspace.active_mut().sheet.document().parts()[1].id;
    workspace.active_mut().sheet.select(id, false);
    workspace.active_mut().enter_macro_scope()?;
    let prepared = workspace.active_mut().prepare_macro_export()?;
    assert!(workspace.export_macro(&prepared, Some(&file.0)).is_err());
    assert_eq!(workspace.export_macro(&prepared, None)?, None);
    assert_eq!(
        std::fs::read(&file.0).map_err(|error| error.to_string())?,
        original
    );
    Ok(())
}
