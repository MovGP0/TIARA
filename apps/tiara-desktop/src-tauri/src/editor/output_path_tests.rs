use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use super::{Editor, Workspace};
use crate::ComponentLibrary;

static NEXT_FILE: AtomicU64 = AtomicU64::new(1);

pub(super) struct TestFile(pub(super) PathBuf);

impl TestFile {
    pub(super) fn new(extension: &str) -> Self {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../.temp");
        std::fs::create_dir_all(&folder).unwrap();
        Self(folder.join(format!(
            "export-alias-{}-{}.{}",
            std::process::id(),
            NEXT_FILE.fetch_add(1, Ordering::Relaxed),
            extension
        )))
    }

    pub(super) fn alias(&self, extension: &str) -> Self {
        let alias = Self::new(extension);
        std::fs::hard_link(&self.0, &alias.0).unwrap();
        alias
    }
}

impl Drop for TestFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn saved_editor(path: &Path) -> Editor {
    let mut editor = Editor::default();
    editor.example();
    editor.save(path).unwrap();
    editor
}

#[test]
fn standalone_equation_save_replaces_the_destination_with_valid_raw_text() {
    let output = TestFile::new("teq");
    let workspace = Workspace::default();
    std::fs::write(&output.0, b"previous file").unwrap();
    let previous = output.alias("teq");
    let before = serde_json::to_value(workspace.snapshot()).unwrap();

    assert!(
        workspace
            .write_equation_document(&output.0, "invalid\0")
            .is_err()
    );
    assert_eq!(std::fs::read(&output.0).unwrap(), b"previous file");

    let source = "Ω \\s(b) 😀\n";
    workspace
        .write_equation_document(&output.0, source)
        .unwrap();
    assert_eq!(tiara_text::equation_file::read(&output.0).unwrap(), source);
    assert_eq!(std::fs::read(&output.0).unwrap(), source.as_bytes());
    assert_eq!(std::fs::read(&previous.0).unwrap(), b"previous file");
    workspace.write_equation_document(&output.0, "").unwrap();
    assert!(std::fs::read(&output.0).unwrap().is_empty());
    assert_eq!(serde_json::to_value(workspace.snapshot()).unwrap(), before);
}

#[test]
fn standalone_equation_save_checks_inactive_open_circuit_aliases() {
    let circuit = TestFile::new("tsm");
    saved_editor(&circuit.0);
    let alias = circuit.alias("teq");
    let before = std::fs::read(&circuit.0).unwrap();
    let mut workspace = Workspace::default();
    workspace.open(&circuit.0).unwrap();
    workspace.new_document(true);

    assert!(
        workspace
            .write_equation_document(&alias.0, "source")
            .unwrap_err()
            .contains("open circuit")
    );
    assert_eq!(std::fs::read(&circuit.0).unwrap(), before);
    assert_eq!(std::fs::read(&alias.0).unwrap(), before);
}

#[test]
fn text_save_as_writes_the_captured_memo_without_accepting_it_or_saving_the_circuit() {
    let output = TestFile::new("teq");
    let mut workspace = Workspace::default();
    let editor = workspace.active_mut();
    let session = editor
        .open_insert_text(
            &editor.interactive_owner(),
            tiara_circuit::schematic_document::Point::new(2, 3),
        )
        .unwrap()
        .session;
    let before = serde_json::to_value(workspace.snapshot()).unwrap();
    let source = "Ω \\s(b) 😀\n";
    let request = workspace
        .active_mut()
        .prepare_text_file_save(&session, source.into())
        .unwrap();
    let handle = workspace
        .stage_text_file_save(&request, Some(&output.0))
        .unwrap()
        .unwrap();
    workspace
        .write_text_file_save(&session, &handle, tiara_text::equation_file::write)
        .unwrap();
    assert_eq!(std::fs::read(&output.0).unwrap(), source.as_bytes());
    assert_eq!(serde_json::to_value(workspace.snapshot()).unwrap(), before);
}

#[test]
fn text_save_as_refuses_every_open_circuit_and_its_hard_link_aliases_before_output() {
    let source = TestFile::new("tsm");
    saved_editor(&source.0);
    let alias = source.alias("teq");
    let before = std::fs::read(&source.0).unwrap();
    let mut workspace = Workspace::default();
    workspace.open(&source.0).unwrap();
    workspace.new_document(true);
    let editor = workspace.active_mut();
    let entry = editor
        .open_insert_text(
            &editor.interactive_owner(),
            tiara_circuit::schematic_document::Point::new(0, 0),
        )
        .unwrap()
        .session;
    let request = workspace
        .active_mut()
        .prepare_text_file_save(&entry, "source".into())
        .unwrap();
    for path in [&source.0, &alias.0] {
        assert!(
            workspace
                .stage_text_file_save(&request, Some(path))
                .unwrap_err()
                .contains("open circuit")
        );
    }
    assert_eq!(std::fs::read(&source.0).unwrap(), before);
}

#[test]
fn text_save_as_rechecks_a_destination_that_became_an_open_circuit_alias_after_selection() {
    let source = TestFile::new("tsm");
    saved_editor(&source.0);
    let output = TestFile::new("teq");
    let before = std::fs::read(&source.0).unwrap();
    let mut workspace = Workspace::default();
    workspace.open(&source.0).unwrap();
    let editor = workspace.active_mut();
    let entry = editor
        .open_insert_text(
            &editor.interactive_owner(),
            tiara_circuit::schematic_document::Point::new(0, 0),
        )
        .unwrap()
        .session;
    let request = workspace
        .active_mut()
        .prepare_text_file_save(&entry, "source".into())
        .unwrap();
    let handle = workspace
        .stage_text_file_save(&request, Some(&output.0))
        .unwrap()
        .unwrap();
    std::fs::hard_link(&source.0, &output.0).unwrap();
    assert!(
        workspace
            .write_text_file_save(&entry, &handle, |_, _| panic!(
                "Protected output must not write"
            ))
            .unwrap_err()
            .contains("open circuit")
    );
    assert_eq!(std::fs::read(&source.0).unwrap(), before);
}

fn enter_scope(editor: &mut Editor) {
    let id = editor.snapshot().parts[0].id;
    editor.sheet.select(id, false);
    editor.enter_macro_scope().unwrap();
}

#[test]
fn file_identity_includes_hard_links_without_merging_distinct_files() {
    let source = TestFile::new("tsm");
    saved_editor(&source.0);
    let alias = source.alias("tsm");
    let other = TestFile::new("tsm");
    std::fs::copy(&source.0, &other.0).unwrap();
    assert!(super::output_path::same_file(&source.0, &alias.0));
    assert!(!super::output_path::same_file(&source.0, &other.0));
}

#[test]
fn netlist_save_as_writes_real_utf8_output_without_changing_schematic_data() {
    let output = TestFile::new("cir");
    let workspace = Workspace::default();
    let before = serde_json::to_value(workspace.snapshot()).unwrap();
    let text = "* netlist Ω\nR1 1 0 1k\n.END\n";
    workspace.write_netlist_file(&output.0, text).unwrap();
    assert_eq!(std::fs::read(&output.0).unwrap(), text.as_bytes());
    assert_eq!(serde_json::to_value(workspace.snapshot()).unwrap(), before);
}

#[cfg(feature = "desktop")]
#[test]
fn picture_export_protects_a_hard_link_to_a_different_circuit()
-> Result<(), Box<dyn std::error::Error>> {
    let source = TestFile::new("tsm");
    saved_editor(&source.0);
    let alias = source.alias("png");
    let before = std::fs::read(&source.0)?;
    let mut workspace = Workspace::default();
    workspace.open(&source.0)?;
    let snapshot = workspace.new_document(true);
    let key = snapshot.picture_source.ok_or("Missing picture source")?;
    let error = workspace
        .write_picture(&key, &alias.0, b"would replace open circuit")
        .err()
        .ok_or("Overwrite accepted")?;
    assert!(error.contains("open circuit"));
    assert_eq!(std::fs::read(&source.0)?, before);
    assert_eq!(std::fs::read(&alias.0)?, before);
    Ok(())
}

#[test]
fn netlist_save_as_protects_every_open_circuit_and_its_hard_link_aliases() {
    let source = TestFile::new("tsm");
    saved_editor(&source.0);
    let alias = source.alias("cir");
    let before = std::fs::read(&source.0).unwrap();
    let mut workspace = Workspace::default();
    workspace.open(&source.0).unwrap();
    workspace.new_document(true);
    let snapshot = serde_json::to_value(workspace.snapshot()).unwrap();
    for path in [&source.0, &alias.0] {
        assert!(
            workspace
                .write_netlist_file(path, "must not overwrite a circuit")
                .is_err()
        );
        assert_eq!(std::fs::read(&source.0).unwrap(), before);
    }
    assert_eq!(
        serde_json::to_value(workspace.snapshot()).unwrap(),
        snapshot
    );
}

#[test]
fn netlist_save_as_rejected_alias_keeps_the_draft_and_a_real_file_retry_can_succeed() {
    use crate::netlist_editor::{
        NetlistEditorAction, NetlistEditorCommand, NetlistEditorState, NetlistSavePlan,
    };

    let source = TestFile::new("tsm");
    saved_editor(&source.0);
    let alias = source.alias("cir");
    let output = TestFile::new("cir");
    let original = std::fs::read(&source.0).unwrap();
    let mut workspace = Workspace::default();
    workspace.open(&source.0).unwrap();
    workspace.new_document(true);
    let mut editor = NetlistEditorState::default();
    let info = editor
        .handle(NetlistEditorAction::Open, Some("source"))
        .unwrap()
        .unwrap();
    let info = editor
        .handle(
            NetlistEditorAction::Change {
                session: info.session,
                revision: info.revision,
                command: NetlistEditorCommand::Text {
                    selection: None,
                    text: "* retained Ω draft\n.END\n".into(),
                },
            },
            None,
        )
        .unwrap()
        .unwrap();
    let prepared = editor
        .prepare_save_as(&info.session, info.revision)
        .unwrap();
    assert!(
        editor
            .finish_save(prepared, Some(&alias.0), |request| {
                workspace.write_netlist_file(&request.path, &request.text)
            })
            .is_err()
    );
    assert_eq!(std::fs::read(&source.0).unwrap(), original);
    let retry = editor
        .prepare_save_as(&info.session, info.revision)
        .unwrap();
    assert_eq!(retry.request.path, Path::new("noname.cir"));
    assert_eq!(retry.request.text, info.text);
    let saved = editor
        .finish_save(retry, Some(&output.0), |request| {
            workspace.write_netlist_file(&request.path, &request.text)
        })
        .unwrap()
        .unwrap();
    assert_eq!(saved.text, info.text);
    assert!(!saved.modified);
    assert_eq!(std::fs::read_to_string(&output.0).unwrap(), info.text);
    assert_eq!(std::fs::read(&source.0).unwrap(), original);
    let changed = editor
        .handle(
            NetlistEditorAction::Change {
                session: saved.session,
                revision: saved.revision,
                command: NetlistEditorCommand::Text {
                    selection: None,
                    text: "* normal Save Ω\n.END\n".into(),
                },
            },
            None,
        )
        .unwrap()
        .unwrap();
    let NetlistSavePlan::Write(prepared) = editor
        .prepare_save(&changed.session, changed.revision)
        .unwrap()
    else {
        panic!("An owned file must save without a selector");
    };
    assert!(!prepared.request.update_path);
    assert_eq!(prepared.request.path, output.0);
    let result = editor
        .finish_save(prepared, Some(&output.0), |request| {
            workspace.write_netlist_file(&request.path, &request.text)
        })
        .unwrap()
        .unwrap();
    assert!(!result.modified);
    assert_eq!(std::fs::read_to_string(&output.0).unwrap(), changed.text);
    assert_eq!(std::fs::read(&source.0).unwrap(), original);
}

#[test]
fn direct_macro_output_refuses_a_hard_link_to_its_project() {
    let source = TestFile::new("tsm");
    let mut editor = saved_editor(&source.0);
    enter_scope(&mut editor);
    let prepared = editor.prepare_macro_export().unwrap();
    let alias = source.alias("tsm");
    let before = std::fs::read(&source.0).unwrap();
    let snapshot = serde_json::to_value(editor.snapshot()).unwrap();
    assert!(editor.export_macro(&prepared, Some(&alias.0)).is_err());
    assert_eq!(editor.export_macro(&prepared, None).unwrap(), None);
    assert_eq!(std::fs::read(&source.0).unwrap(), before);
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), snapshot);
}

#[test]
fn direct_report_output_refuses_hard_links_to_its_project() {
    let source = TestFile::new("tsm");
    let mut editor = saved_editor(&source.0);
    let alias = source.alias("txt");
    let before = std::fs::read(&source.0).unwrap();
    let snapshot = serde_json::to_value(editor.snapshot()).unwrap();
    let report = editor.open_materials();
    let prepared = editor
        .prepare_materials_export(&report.session, &report.revision)
        .unwrap();
    assert!(editor.export_materials(&prepared, Some(&alias.0)).is_err());
    assert_eq!(editor.export_materials(&prepared, None).unwrap(), None);
    assert_eq!(std::fs::read(&source.0).unwrap(), before);
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), snapshot);
}

#[test]
fn direct_inventory_output_refuses_hard_links_to_its_project() {
    let source = TestFile::new("tsm");
    let mut editor = saved_editor(&source.0);
    let alias = source.alias("txt");
    let before = std::fs::read(&source.0).unwrap();
    let snapshot = serde_json::to_value(editor.snapshot()).unwrap();
    let library = ComponentLibrary::default();
    let finder = editor.open_finder(&library).unwrap();
    let prepared = editor.prepare_finder_export(&finder.session).unwrap();
    assert!(editor.export_finder(&prepared, Some(&alias.0)).is_err());
    assert_eq!(editor.export_finder(&prepared, None).unwrap(), None);
    assert_eq!(std::fs::read(&source.0).unwrap(), before);
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), snapshot);
}

#[test]
fn workspace_macro_output_protects_hard_link_aliases_of_other_open_circuits() {
    let other = TestFile::new("tsm");
    saved_editor(&other.0);
    let alias = other.alias("tsm");
    let before = std::fs::read(&other.0).unwrap();
    let mut workspace = Workspace::default();
    workspace.open(&other.0).unwrap();
    workspace.new_document(true);
    enter_scope(workspace.active_mut());
    let prepared = workspace.active_mut().prepare_macro_export().unwrap();
    assert!(workspace.export_macro(&prepared, Some(&alias.0)).is_err());
    assert_eq!(std::fs::read(&other.0).unwrap(), before);
}

#[test]
fn workspace_report_output_protects_other_circuits_even_with_text_aliases() {
    let other = TestFile::new("tsm");
    saved_editor(&other.0);
    let alias = other.alias("txt");
    let before = std::fs::read(&other.0).unwrap();
    let mut workspace = Workspace::default();
    workspace.open(&other.0).unwrap();
    workspace.new_document(true);
    let report = workspace.open_materials();
    let prepared = workspace
        .active_mut()
        .prepare_materials_export(&report.session, &report.revision)
        .unwrap();
    assert!(
        workspace
            .export_materials(&prepared, Some(&alias.0))
            .is_err()
    );
    assert_eq!(std::fs::read(&other.0).unwrap(), before);
}

#[test]
fn workspace_inventory_output_protects_other_circuits_even_with_text_aliases() {
    let other = TestFile::new("tsm");
    saved_editor(&other.0);
    let alias = other.alias("txt");
    let before = std::fs::read(&other.0).unwrap();
    let mut workspace = Workspace::default();
    workspace.open(&other.0).unwrap();
    workspace.new_document(true);
    let library = ComponentLibrary::default();
    let finder = workspace.active_mut().open_finder(&library).unwrap();
    let prepared = workspace
        .active_mut()
        .prepare_finder_export(&finder.session)
        .unwrap();
    assert!(workspace.export_finder(&prepared, Some(&alias.0)).is_err());
    assert_eq!(std::fs::read(&other.0).unwrap(), before);
}

#[test]
fn open_reactivates_hard_link_aliases() {
    let source = TestFile::new("tsm");
    saved_editor(&source.0);
    let alias = source.alias("tsm");
    let mut workspace = Workspace::default();
    let opened = workspace.open(&source.0).unwrap();
    let reactivated = workspace.open(&alias.0).unwrap();
    assert_eq!(reactivated.document_id, opened.document_id);
    assert_eq!(reactivated.documents.len(), 1);
}

#[test]
fn save_cannot_replace_a_hard_link_to_another_open_file() {
    let source = TestFile::new("tsm");
    saved_editor(&source.0);
    let alias = source.alias("tsm");
    let mut workspace = Workspace::default();
    workspace.open(&source.0).unwrap();
    workspace.new_document(true);
    let prepared = workspace.prepare_save();
    let before = std::fs::read(&source.0).unwrap();
    assert!(workspace.finish_save(&prepared, Some(&alias.0)).is_err());
    assert_eq!(std::fs::read(&source.0).unwrap(), before);
}

#[test]
fn unreadable_source_identity_stops_existing_output_but_does_not_block_cancellation() {
    let source = TestFile::new("tsm");
    let mut editor = saved_editor(&source.0);
    let output = TestFile::new("txt");
    std::fs::write(&output.0, "keep output").unwrap();
    let report = editor.open_materials();
    let prepared = editor
        .prepare_materials_export(&report.session, &report.revision)
        .unwrap();
    let snapshot = serde_json::to_value(editor.snapshot()).unwrap();
    std::fs::remove_file(&source.0).unwrap();
    assert!(
        editor
            .export_materials(&prepared, Some(&output.0))
            .unwrap_err()
            .contains("Cannot verify the output destination")
    );
    assert_eq!(editor.export_materials(&prepared, None).unwrap(), None);
    assert_eq!(std::fs::read_to_string(&output.0).unwrap(), "keep output");
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), snapshot);
    let new_output = TestFile::new("txt");
    assert_eq!(
        editor
            .export_materials(&prepared, Some(&new_output.0))
            .unwrap(),
        Some(new_output.0.clone())
    );
}
