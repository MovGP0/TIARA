use super::*;
use crate::{AnalysisRequest, Edit, Workspace};
use std::path::PathBuf;
use std::sync::atomic::AtomicU64;

static NEXT: AtomicU64 = AtomicU64::new(1);

struct TestFile(PathBuf);

impl TestFile {
    fn new(extension: &str) -> Self {
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../.temp");
        std::fs::create_dir_all(&folder).unwrap();
        Self(folder.join(format!(
            "back-annotation-{}-{number}.{extension}",
            std::process::id()
        )))
    }
}

impl Drop for TestFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn snapshot(editor: &Editor) -> serde_json::Value {
    serde_json::to_value(editor.snapshot()).unwrap()
}

fn parsed(text: &str) -> Result<Option<BackAnnotation>, String> {
    back_annotation::from_text(text)
        .map(Some)
        .map_err(|error| error.to_string())
}

#[test]
fn board_batch_rewrites_pin_addresses_in_one_undo_and_survives_reopen() -> Result<(), String> {
    use tiara_circuit::schematic_document::{Point, virtual_connections::ConnectionEnd};
    let circuit = TestFile::new("tsm");
    let output = TestFile::new("tsm");
    let ban = TestFile::new("ban");
    let mut editor = Editor::default();
    editor.example();
    let id = editor.sheet.part_called("R2").ok_or("Missing R2")?;
    let pin = ConnectionEnd { id, pin: Some(1) };
    editor
        .sheet
        .add_virtual_label(pin, "R1.2", Point::default())?;
    editor
        .sheet
        .add_virtual_label(pin, "@R1.2", Point::new(1, 0))?;
    editor.sheet.select(id, false);
    editor.save(&circuit.0)?;
    let before = editor.sheet.project_document();
    let prior = before.virtual_connections().1;
    assert_eq!(prior.len(), 1);
    let batch = BTreeMap::from([("R1".into(), "R8".into()), ("R2".into(), "R9".into())]);
    #[cfg(feature = "desktop")]
    let bytes = {
        let preview = editor.preview_board_references(&batch)?;
        assert!(preview.parts().iter().any(|part| part.label == "R9"));
        assert!(editor.sheet.document().same_contents(&before));
        editor.encode_board_references(&batch)?
    };
    #[cfg(not(feature = "desktop"))]
    let bytes = back_annotation::encode_references(editor.board_stem()?, &batch)?;
    std::fs::write(&ban.0, bytes).map_err(|why| why.to_string())?;
    let prepared = editor.prepare_back_annotation();
    let reply = editor.finish_back_annotation(&prepared, PreparedBackAnnotation::read(&ban.0))?;
    assert!(reply.changed);
    assert_eq!(editor.sheet.part_called("R9"), Some(id));
    let (labels, links) = editor.sheet.document().virtual_connections();
    assert_eq!(links, prior);
    assert_eq!(labels[0].label, "R8.2");
    assert_eq!(labels[1].label, "@R1.2");
    assert!(
        editor
            .sheet
            .document()
            .virtual_connection_errors()
            .is_empty()
    );
    editor.edit(Edit::Undo {})?;
    assert!(editor.sheet.document().same_contents(&before));
    editor.edit(Edit::Redo {})?;
    editor.save(&output.0)?;
    let mut reopened = Editor::default();
    reopened.open(&output.0)?;
    assert_eq!(reopened.sheet.part_called("R9"), Some(id));
    assert_eq!(
        reopened.sheet.document().virtual_connections().0[0].label,
        "R8.2"
    );
    assert!(
        reopened
            .sheet
            .document()
            .virtual_connection_errors()
            .is_empty()
    );
    Ok(())
}

#[test]
fn wrong_circuit_occupied_target_and_missing_source_never_partially_apply() -> Result<(), String> {
    let circuit = TestFile::new("tsm");
    let mut editor = Editor::default();
    editor.example();
    editor.save(&circuit.0)?;
    let before = snapshot(&editor);
    let stem = editor.board_stem()?.to_owned();
    for (name, source, target) in [
        ("Elsewhere", "R2", "R9"),
        (&stem, "R2", "v1"),
        (&stem, "R4", "R9"),
    ] {
        let changes = BTreeMap::from([("R1".into(), "R8".into()), (source.into(), target.into())]);
        let bytes = back_annotation::encode_references(name, &changes)?;
        let prepared = editor.prepare_back_annotation();
        let data = String::from_utf8(bytes).map_err(|why| why.to_string())?;
        assert!(
            editor
                .finish_back_annotation(&prepared, parsed(&data))
                .is_err()
        );
        assert_eq!(snapshot(&editor), before);
    }
    let prepared = editor.prepare_back_annotation();
    let legacy = "[Circuit]\nName=Board\n[Components]\nR1=\n[R1]\nReference=R2\n";
    assert!(
        editor
            .finish_back_annotation(&prepared, parsed(legacy))
            .is_err()
    );
    assert_eq!(snapshot(&editor), before);
    Ok(())
}

#[cfg(feature = "desktop")]
#[test]
fn linked_export_rejects_stale_value_even_with_the_same_stem() -> Result<(), String> {
    let circuit = TestFile::new("tsm");
    let mut editor = Editor::default();
    editor.example();
    let batch = BTreeMap::from([("R1".into(), "R8".into())]);
    assert!(editor.encode_board_references(&batch).is_err());
    editor.save(&circuit.0)?;
    let ban = String::from_utf8(editor.encode_board_references(&batch)?)
        .map_err(|why| why.to_string())?;
    let mut reopened = Editor::default();
    reopened.open(&circuit.0)?;
    let id = reopened.sheet.part_called("R1").ok_or("Missing R1")?;
    let prepared = reopened.prepare_back_annotation();
    assert!(
        reopened
            .finish_back_annotation(
                &prepared,
                parsed(&ban.replace("Reference=R8", "Reference=R9"))
            )
            .is_err_and(|e| e.contains("changed"))
    );
    reopened.sheet.set_value(id, "2k");
    let before = snapshot(&reopened);
    let prepared = reopened.prepare_back_annotation();
    assert!(
        reopened
            .finish_back_annotation(&prepared, parsed(&ban))
            .is_err_and(|e| e.contains("changed"))
    );
    assert_eq!(snapshot(&reopened), before);
    reopened.sheet.undo();
    reopened.sheet.select(id, false);
    let prepared = reopened.prepare_back_annotation();
    assert!(
        reopened
            .finish_back_annotation(&prepared, parsed(&ban))?
            .changed
    );
    assert_eq!(reopened.sheet.part_called("R8"), Some(id));
    Ok(())
}

#[test]
fn board_references_update_real_parts_in_source_order_with_one_undo_per_rename() {
    let mut editor = Editor::default();
    editor.example();
    let before = snapshot(&editor);
    let prepared = editor.prepare_back_annotation();
    let reply = editor.finish_back_annotation(&prepared, parsed("[Circuit]\nName=Board\n[Components]\nR1=\nR7=\nQ9=\n[R1]\nReference=R7\nPackage=R0805\n[R7]\nReference=R8\nPinswap=1,2\nGateswap=A,B\n[Q9]\nReference=Q1\n")).unwrap();
    assert!(reply.changed);
    assert_eq!(
        reply.message.as_deref(),
        Some(
            "2 renamed from Board, 1 not on this sheet, 2 carrying a package or a swap the sheet cannot hold yet"
        )
    );
    assert!(editor.sheet.part_called("R1").is_none());
    assert!(editor.sheet.part_called("R8").is_some());
    editor.edit(Edit::Undo {}).unwrap();
    assert!(editor.sheet.part_called("R7").is_some());
    editor.edit(Edit::Undo {}).unwrap();
    let mut restored = snapshot(&editor);
    assert_eq!(restored["canRedo"], true);
    restored["canRedo"] = before["canRedo"].clone();
    assert_eq!(restored, before);
    editor.edit(Edit::Redo {}).unwrap();
    assert!(editor.sheet.part_called("R7").is_some());
}

#[test]
fn absent_references_and_unsupported_changes_only_report_without_editing() {
    let mut editor = Editor::default();
    editor.example();
    let before = snapshot(&editor);
    let prepared = editor.prepare_back_annotation();
    let reply = editor.finish_back_annotation(&prepared, parsed("[Circuit]\nName=OtherCircuit\n[Components]\nR1=\nR9=\n[R1]\nPackage=R0805\nPinswap=1,2\n[R9]\nReference=R10\n")).unwrap();
    assert!(!reply.changed);
    assert_eq!(
        reply.message.as_deref(),
        Some(
            "0 renamed from OtherCircuit, 1 not on this sheet, 1 carrying a package or a swap the sheet cannot hold yet"
        )
    );
    assert_eq!(snapshot(&editor), before);
}

#[test]
fn cancellation_and_reader_errors_leave_document_history_selection_and_results_intact() {
    let mut editor = Editor::default();
    editor.example();
    let request = editor
        .prepare_analysis(AnalysisRequest::OperatingPoint)
        .unwrap();
    let run = request.execute().unwrap();
    editor.finish_analysis(&request, run).unwrap();
    assert!(editor.analysis_status().result.is_some());
    let result = serde_json::to_value(editor.analysis_status()).unwrap();
    editor.edit(Edit::SelectAll {}).unwrap();
    let before = snapshot(&editor);
    let prepared = editor.prepare_back_annotation();
    let reply = editor.finish_back_annotation(&prepared, Ok(None)).unwrap();
    assert!(reply.message.is_none());
    assert!(!reply.changed);
    assert_eq!(snapshot(&editor), before);
    let prepared = editor.prepare_back_annotation();
    assert!(
        editor
            .finish_back_annotation(&prepared, Err("read failed".into()))
            .is_err()
    );
    assert_eq!(snapshot(&editor), before);
    assert_eq!(
        serde_json::to_value(editor.analysis_status()).unwrap(),
        result
    );
}

#[test]
fn a_changed_sheet_or_scope_cannot_receive_an_old_file_result() {
    let mut editor = Editor::default();
    editor.example();
    let prepared = editor.prepare_back_annotation();
    editor.edit(Edit::SelectAll {}).unwrap();
    editor.edit(Edit::Move { dx: 2, dy: 3 }).unwrap();
    let before = snapshot(&editor);
    let text = "[Circuit]\nName=Board\n[Components]\nR1=\n[R1]\nReference=R7\n";
    assert!(
        editor
            .finish_back_annotation(&prepared, parsed(text))
            .unwrap_err()
            .contains("changed")
    );
    assert_eq!(snapshot(&editor), before);
    let prepared = editor.prepare_back_annotation();
    let part = editor.sheet.document().parts()[0].id;
    editor.sheet.select(part, false);
    editor.enter_macro_scope().unwrap();
    let before = snapshot(&editor);
    assert!(
        editor
            .finish_back_annotation(&prepared, parsed(text))
            .is_err()
    );
    assert_eq!(snapshot(&editor), before);
}

#[test]
fn a_new_active_document_is_not_renamed_and_the_original_tab_is_preserved() {
    let mut workspace = Workspace::default();
    let first = workspace.new_document(true).document_id;
    let prepared = workspace.active_mut().prepare_back_annotation();
    workspace.new_document(true);
    let before = serde_json::to_value(workspace.snapshot()).unwrap();
    assert!(
        workspace
            .finish_back_annotation(
                &prepared,
                parsed("[Circuit]\nName=Board\n[Components]\nR1=\n[R1]\nReference=R9\n")
            )
            .is_err()
    );
    assert_eq!(serde_json::to_value(workspace.snapshot()).unwrap(), before);
    workspace.activate(&first).unwrap();
    assert!(workspace.active_mut().sheet.part_called("R1").is_some());
}

#[test]
fn duplicate_noop_completion_cannot_add_another_undo_step() {
    let mut editor = Editor::default();
    editor.example();
    let prepared = editor.prepare_back_annotation();
    let text = "[Circuit]\nName=Board\n[Components]\nR1=\n[R1]\nReference=R1\n";
    let reply = editor
        .finish_back_annotation(&prepared, parsed(text))
        .unwrap();
    assert!(!reply.changed);
    assert_eq!(reply.message.as_deref(), Some("1 renamed from Board"));
    let before = snapshot(&editor);
    assert!(
        editor
            .finish_back_annotation(&prepared, parsed(text))
            .unwrap_err()
            .contains("already finished")
    );
    assert_eq!(snapshot(&editor), before);
}

#[test]
fn a_label_file_uses_latin1_and_owned_save_persists_only_the_reference_change() {
    let source = TestFile::new("ban");
    let saved = TestFile::new("tsm");
    let bytes = b"[Circuit]\nName=Board\n[Components]\nR1=\n[R1]\nReference=R\xc4\n";
    std::fs::write(&source.0, bytes).unwrap();
    let mut workspace = Workspace::default();
    workspace.new_document(true);
    let prepared = workspace.active_mut().prepare_back_annotation();
    let reply = workspace
        .finish_back_annotation(&prepared, PreparedBackAnnotation::read(&source.0))
        .unwrap();
    assert!(!reply.document.document_id.is_empty());
    assert_eq!(reply.document.documents.len(), 2);
    assert!(workspace.active_mut().sheet.part_called("RÄ").is_some());
    workspace.active_mut().save(&saved.0).unwrap();
    let mut reopened = Editor::default();
    reopened.open(&saved.0).unwrap();
    assert_eq!(
        reopened.sheet.document().parts(),
        workspace.active_mut().sheet.document().parts()
    );
    assert_eq!(std::fs::read(&source.0).unwrap(), bytes);
}

#[test]
fn native_references_round_trip_without_writing_the_source_and_keep_values_and_pins() {
    let source = Path::new(env!("TIARA_TEST_FIXTURES")).join("analog/rlc.tsc");
    let original = std::fs::read(&source).unwrap();
    let saved = TestFile::new("tsc");
    let mut editor = Editor::default();
    editor.open(&source).unwrap();
    let part = editor.sheet.document().parts()[0].clone();
    let prepared = editor.prepare_back_annotation();
    let annotation = BackAnnotation {
        circuit: "RLC".into(),
        mode: back_annotation::ReferenceMode::External,
        changes: vec![back_annotation::Change {
            part: part.label,
            reference: Some("X7".into()),
            ..back_annotation::Change::default()
        }],
    };
    editor
        .finish_back_annotation(&prepared, Ok(Some(annotation)))
        .unwrap();
    editor.save(&saved.0).unwrap();
    let mut reopened = Editor::default();
    reopened.open(&saved.0).unwrap();
    let updated = reopened
        .sheet
        .document()
        .parts()
        .iter()
        .find(|part| part.label == "X7")
        .unwrap();
    assert_eq!(updated.value, part.value);
    assert_eq!(updated.pins, part.pins);
    assert_eq!(updated.at, part.at);
    assert_eq!(std::fs::read(source).unwrap(), original);
}

#[test]
fn malformed_and_missing_files_are_named_without_schematic_changes() {
    let source = TestFile::new("ban");
    let mut editor = Editor::default();
    editor.example();
    let before = snapshot(&editor);
    assert!(
        PreparedBackAnnotation::read(&source.0)
            .unwrap_err()
            .contains(&source.0.display().to_string())
    );
    std::fs::write(&source.0, b"not a board file").unwrap();
    let prepared = editor.prepare_back_annotation();
    assert!(
        editor
            .finish_back_annotation(&prepared, PreparedBackAnnotation::read(&source.0))
            .unwrap_err()
            .contains("not a back-annotation")
    );
    assert_eq!(snapshot(&editor), before);
}

#[test]
fn modern_native_references_keep_their_verified_long_string_support() {
    let source = Path::new(env!("TIARA_TEST_FIXTURES")).join("analog/rlc.tsc");
    let saved = TestFile::new("tsc");
    let mut editor = Editor::default();
    editor.open(&source).unwrap();
    let prepared = editor.prepare_back_annotation();
    let label = "R".repeat(300);
    let annotation = BackAnnotation {
        circuit: "RLC".into(),
        mode: back_annotation::ReferenceMode::External,
        changes: vec![back_annotation::Change {
            part: editor.sheet.document().parts()[0].label.clone(),
            reference: Some(label.clone()),
            ..back_annotation::Change::default()
        }],
    };
    editor
        .finish_back_annotation(&prepared, Ok(Some(annotation)))
        .unwrap();
    editor.save(&saved.0).unwrap();
    let mut reopened = Editor::default();
    reopened.open(&saved.0).unwrap();
    assert!(reopened.sheet.part_called(&label).is_some());
}

#[test]
fn a_macro_body_is_updated_without_renaming_its_host_or_other_root_parts() {
    use tiara_circuit::schematic_document::{Point, Sheet};
    let mut editor = Editor::default();
    editor.example();
    let host = editor.sheet.part_called("R1").unwrap();
    let mut body = Sheet::default();
    body.place("R", Point::new(2, 3));
    assert!(editor.sheet.set_macro_body(host, body.project_document()));
    let root_parts = editor.sheet.document().parts().to_vec();
    editor.sheet.select(host, false);
    editor.enter_macro_scope().unwrap();
    let prepared = editor.prepare_back_annotation();
    editor
        .finish_back_annotation(
            &prepared,
            parsed("[Circuit]\nName=Body\n[Components]\nR1=\n[R1]\nReference=R8\n"),
        )
        .unwrap();
    assert!(editor.sheet.part_called("R8").is_some());
    editor.leave_macro_scope().unwrap();
    assert_eq!(editor.sheet.document().parts(), root_parts);
    let updated = editor.sheet.document().macro_body(host).unwrap();
    assert_eq!(updated.parts()[0].label, "R8");
}

#[test]
fn reference_updates_keep_the_source_behavior_for_locked_parts() {
    let mut editor = Editor::default();
    editor.example();
    let part_id = editor.sheet.part_called("R1").unwrap();
    editor.sheet.select(part_id, false);
    editor.sheet.set_selection_locked(true);
    let prepared = editor.prepare_back_annotation();
    editor
        .finish_back_annotation(
            &prepared,
            parsed("[Circuit]\nName=Board\n[Components]\nR1=\n[R1]\nReference=R8\n"),
        )
        .unwrap();
    let renamed = editor
        .sheet
        .document()
        .parts()
        .iter()
        .find(|part| part.id == part_id)
        .unwrap();
    assert_eq!(renamed.label, "R8");
    assert!(renamed.locked);
}

#[test]
fn a_native_ground_caption_refusal_leaves_the_complete_editor_unchanged() {
    let source = Path::new(env!("TIARA_TEST_FIXTURES")).join("analog/rlc.tsc");
    let original_bytes = std::fs::read(&source).unwrap();
    let mut editor = Editor::default();
    editor.open(&source).unwrap();
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    let prepared = editor.prepare_back_annotation();
    let ground = editor
        .sheet
        .document()
        .parts()
        .iter()
        .find(|part| part.kind == "GND")
        .unwrap()
        .label
        .clone();
    let annotation = BackAnnotation {
        circuit: "RLC".into(),
        mode: back_annotation::ReferenceMode::External,
        changes: vec![
            back_annotation::Change {
                part: editor.sheet.document().parts()[0].label.clone(),
                reference: Some("R7".into()),
                ..back_annotation::Change::default()
            },
            back_annotation::Change {
                part: ground,
                reference: Some("EARTH".into()),
                ..back_annotation::Change::default()
            },
        ],
    };
    assert!(
        editor
            .finish_back_annotation(&prepared, Ok(Some(annotation)))
            .is_err()
    );
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
    assert_eq!(std::fs::read(source).unwrap(), original_bytes);
}
