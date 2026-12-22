use super::*;
use crate::{AnalysisRequest, Edit};
use tiara_circuit::schematic_document::Point;

const SOURCE: &str = "Version 4\nSHEET 1 880 680\nWIRE 0 0 80 0\nSYMBOL res 32 64 R90\nSYMATTR InstName R1\nSYMATTR Value 4.7k\nSYMBOL voltage 96 64 M180\nSYMATTR InstName V1\nSYMATTR Value PULSE(0 5 0 1n 1n 5m 10m)\nFLAG 0 0 0\n";

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let token = NEXT_SESSION.fetch_add(1, Ordering::Relaxed);
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../.temp")
            .join(format!("ltspice-import-{}-{token}", std::process::id()));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn source(&self, text: &str) -> PathBuf {
        let path = self.0.join("source.asc");
        std::fs::write(&path, text).unwrap();
        path
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        for name in [
            "source.asc",
            "source.tsc",
            "saved.tsm",
            "settings.json",
            "blocked",
        ] {
            let _ = std::fs::remove_file(self.0.join(name));
        }
        let _ = std::fs::remove_dir(&self.0);
    }
}

fn open(workspace: &mut Workspace) -> String {
    workspace.open_ltspice_import().info.unwrap().session
}

fn prepare(workspace: &mut Workspace, token: &str, path: &Path) -> PreparedLtspiceImport {
    workspace
        .prepare_ltspice_import(token, &path.to_string_lossy())
        .unwrap()
}

fn snapshot(workspace: &Workspace) -> serde_json::Value {
    serde_json::to_value(workspace.snapshot()).unwrap()
}

#[test]
fn imported_file_appends_a_clean_owned_sheet_and_preserves_the_current_circuit_and_result() {
    let folder = Folder::new();
    let source = folder.source(SOURCE);
    let sibling = source.with_extension("tsc");
    std::fs::write(&sibling, b"existing sibling").unwrap();
    let mut workspace = Workspace::default();
    let old_id = workspace.new_document(true).document_id;
    let request = workspace
        .active_mut()
        .prepare_analysis(AnalysisRequest::OperatingPoint)
        .unwrap();
    let run = request.execute().unwrap();
    workspace
        .active_mut()
        .finish_analysis(&request, run)
        .unwrap();
    workspace.active_mut().edit(Edit::SelectAll {}).unwrap();
    workspace
        .active_mut()
        .edit(Edit::Move { dx: 2, dy: 3 })
        .unwrap();
    let old = snapshot(&workspace);
    assert!(workspace.active_mut().analysis_status().result.is_some());
    let old_status = serde_json::to_value(workspace.active_mut().analysis_status()).unwrap();
    let token = open(&mut workspace);
    let prepared = prepare(&mut workspace, &token, &source);
    let loaded = prepared.read();
    let imported = workspace
        .finish_ltspice_import(&prepared, loaded)
        .unwrap()
        .document
        .unwrap();
    assert_eq!(imported.documents.len(), 3);
    assert_ne!(imported.document_id, old_id);
    assert_eq!(imported.name, "Noname2");
    assert!(!imported.modified && !imported.can_undo && !imported.can_redo);
    assert!(imported.selected.is_empty());
    assert_eq!(imported.format, crate::Format::Tsm);
    assert_eq!(imported.macro_depth, 0);
    assert!(workspace.active_mut().path.is_none());
    assert!(!workspace.active_mut().native_file);
    assert_eq!(imported.wires.len(), 1);
    let resistor = imported
        .parts
        .iter()
        .find(|part| part.label == "R1")
        .unwrap();
    assert_eq!(resistor.at, Point::new(2, 4));
    assert_eq!(resistor.value, "4.7k");
    assert_eq!(resistor.rotation.degrees(), 90);
    assert!(resistor.pins.is_empty());
    assert!(workspace.active_mut().analysis_status().result.is_none());
    let saved = folder.0.join("saved.tsm");
    workspace.active_mut().save(&saved).unwrap();
    let mut reopened = crate::Editor::default();
    reopened.open(&saved).unwrap();
    assert_eq!(
        reopened.sheet.document().parts(),
        workspace.active_mut().sheet.document().parts()
    );
    workspace.activate(&old_id).unwrap();
    let mut restored = snapshot(&workspace);
    restored["documents"] = old["documents"].clone();
    assert_eq!(restored, old);
    assert_eq!(
        serde_json::to_value(workspace.active_mut().analysis_status()).unwrap(),
        old_status
    );
    assert_eq!(std::fs::read_to_string(source).unwrap(), SOURCE);
    assert_eq!(std::fs::read(sibling).unwrap(), b"existing sibling");
}

#[test]
fn missing_files_and_directories_do_not_change_settings_or_documents() {
    let folder = Folder::new();
    let settings = folder.0.join("settings.json");
    std::fs::write(
        &settings,
        br#"{"unknown":"keep","LT_ImportFileName":"old.asc"}"#,
    )
    .unwrap();
    let mut workspace = Workspace::default();
    workspace.configure_ltspice_import(&settings);
    let before = snapshot(&workspace);
    let token = open(&mut workspace);
    for path in [folder.0.join("missing.asc"), folder.0.clone()] {
        assert_eq!(
            workspace
                .prepare_ltspice_import(&token, &path.to_string_lossy())
                .unwrap_err(),
            "File not found"
        );
        assert_eq!(snapshot(&workspace), before);
    }
    assert_eq!(
        std::fs::read_to_string(&settings).unwrap(),
        r#"{"unknown":"keep","LT_ImportFileName":"old.asc"}"#
    );
    workspace.cancel_ltspice_import(&token).unwrap();
    assert_eq!(
        workspace.open_ltspice_import().info.unwrap().file_name,
        "old.asc"
    );
}

#[test]
fn a_parse_failure_remembers_the_source_without_appending_a_blank_tab_and_can_retry() {
    let folder = Folder::new();
    let source = folder.source("not a schematic");
    let settings = folder.0.join("settings.json");
    std::fs::write(&settings, br#"{"unknown":"keep"}"#).unwrap();
    let mut workspace = Workspace::default();
    workspace.configure_ltspice_import(&settings);
    let before = snapshot(&workspace);
    let token = open(&mut workspace);
    let prepared = prepare(&mut workspace, &token, &source);
    assert!(
        workspace
            .finish_ltspice_import(&prepared, prepared.read())
            .unwrap_err()
            .contains("not an LTspice")
    );
    assert_eq!(snapshot(&workspace), before);
    let values = UserSettings::read(&settings);
    assert_eq!(values.get(FILE_SETTING), source.to_str());
    assert_eq!(
        values.get(DIRECTORY_SETTING),
        Some(source_directory(&source).as_str())
    );
    assert_eq!(values.get("unknown"), Some("keep"));
    folder.source(SOURCE);
    let prepared = prepare(&mut workspace, &token, &source);
    assert!(
        workspace
            .finish_ltspice_import(&prepared, prepared.read())
            .unwrap()
            .document
            .is_some()
    );
    assert_eq!(workspace.open.len(), 2);
    assert!(!source.with_extension("tsc").exists());
}

#[test]
fn browsing_and_cancel_keep_typed_edits_separate_from_last_accepted_settings() {
    let mut workspace = Workspace::default();
    workspace.ltspice.settings.set(FILE_SETTING, "accepted.asc");
    workspace
        .ltspice
        .settings
        .set(DIRECTORY_SETTING, "remembered-folder");
    let token = open(&mut workspace);
    let browse = workspace
        .prepare_ltspice_browse(&token, "typed.asc".into())
        .unwrap();
    assert_eq!(browse.directory, Some(PathBuf::from("remembered-folder")));
    let reply = workspace.finish_ltspice_browse(&browse, None).unwrap();
    assert_eq!(reply.info.unwrap().file_name, "typed.asc");
    assert!(
        workspace
            .finish_ltspice_browse(&browse, Some(Path::new("stale.asc")))
            .is_err()
    );
    let browse = workspace
        .prepare_ltspice_browse(&token, "typed.asc".into())
        .unwrap();
    let reply = workspace
        .finish_ltspice_browse(&browse, Some(Path::new("chosen.asc")))
        .unwrap();
    assert_eq!(reply.info.unwrap().file_name, "chosen.asc");
    assert_eq!(
        workspace.ltspice.settings.get(FILE_SETTING),
        Some("accepted.asc")
    );
    workspace.cancel_ltspice_import(&token).unwrap();
    assert_eq!(
        workspace.open_ltspice_import().info.unwrap().file_name,
        "accepted.asc"
    );
}

#[test]
fn busy_and_stale_requests_cannot_change_edits_settings_or_append_documents_twice() {
    let folder = Folder::new();
    let source = folder.source(SOURCE);
    let mut workspace = Workspace::default();
    let token = open(&mut workspace);
    let pending = prepare(&mut workspace, &token, &source);
    assert!(workspace.prepare_ltspice_import(&token, "bad.asc").is_err());
    assert!(
        workspace
            .prepare_ltspice_browse(&token, "bad.asc".into())
            .is_err()
    );
    assert!(workspace.cancel_ltspice_import(&token).is_err());
    assert_eq!(
        workspace.ltspice.settings.get(FILE_SETTING),
        source.to_str()
    );
    let current = open(&mut workspace);
    assert!(
        workspace
            .finish_ltspice_import(&pending, pending.read())
            .is_err()
    );
    assert_eq!(workspace.open.len(), 1);
    let prepared = prepare(&mut workspace, &current, &source);
    workspace.new_document(true);
    workspace
        .finish_ltspice_import(&prepared, prepared.read())
        .unwrap();
    assert!(
        workspace
            .finish_ltspice_import(&prepared, prepared.read())
            .is_err()
    );
    assert_eq!(workspace.open.len(), 3);
    assert!(workspace.open[1].editor.sheet.document().parts().len() > 1);
}

#[test]
fn a_settings_write_failure_does_not_stop_import_or_overwrite_the_blocking_file() {
    let folder = Folder::new();
    let source = folder.source(SOURCE);
    let blocked = folder.0.join("blocked");
    std::fs::write(&blocked, b"keep").unwrap();
    let mut workspace = Workspace::default();
    workspace.configure_ltspice_import(&blocked.join("settings.json"));
    let token = open(&mut workspace);
    let prepared = prepare(&mut workspace, &token, &source);
    workspace
        .finish_ltspice_import(&prepared, prepared.read())
        .unwrap();
    assert_eq!(std::fs::read(blocked).unwrap(), b"keep");
    assert_eq!(
        workspace.open_ltspice_import().info.unwrap().file_name,
        source.to_string_lossy()
    );
}

#[test]
fn earlier_operations_in_the_same_session_cannot_complete_a_later_retry() {
    let folder = Folder::new();
    let source = folder.source(SOURCE);
    let mut workspace = Workspace::default();
    let token = open(&mut workspace);
    let old_browse = workspace
        .prepare_ltspice_browse(&token, "first.asc".into())
        .unwrap();
    workspace.finish_ltspice_browse(&old_browse, None).unwrap();
    let new_browse = workspace
        .prepare_ltspice_browse(&token, "second.asc".into())
        .unwrap();
    assert!(
        workspace
            .finish_ltspice_browse(&old_browse, Some(&source))
            .is_err()
    );
    assert_eq!(
        workspace
            .finish_ltspice_browse(&new_browse, None)
            .unwrap()
            .info
            .unwrap()
            .file_name,
        "second.asc"
    );
    let old_read = prepare(&mut workspace, &token, &source);
    assert!(
        workspace
            .finish_ltspice_import(&old_read, Err("read failed".into()))
            .is_err()
    );
    let new_read = prepare(&mut workspace, &token, &source);
    assert!(
        workspace
            .finish_ltspice_import(&old_read, old_read.read())
            .is_err()
    );
    assert_eq!(workspace.open.len(), 1);
    workspace
        .finish_ltspice_import(&new_read, new_read.read())
        .unwrap();
    assert_eq!(workspace.open.len(), 2);
}

#[test]
fn import_from_macro_scope_opens_a_top_level_sheet_without_changing_that_scope() {
    let folder = Folder::new();
    let source = folder.source(SOURCE);
    let mut workspace = Workspace::default();
    workspace.new_document(true);
    let editor = workspace.active_mut();
    let part = editor.sheet.document().parts()[0].id;
    editor.sheet.select(part, false);
    editor.enter_macro_scope().unwrap();
    let previous = snapshot(&workspace);
    assert_eq!(previous["macroDepth"], 1);
    let token = open(&mut workspace);
    let prepared = prepare(&mut workspace, &token, &source);
    let imported = workspace
        .finish_ltspice_import(&prepared, prepared.read())
        .unwrap()
        .document
        .unwrap();
    assert_eq!(imported.macro_depth, 0);
    workspace
        .activate(previous["documentId"].as_str().unwrap())
        .unwrap();
    let mut restored = snapshot(&workspace);
    restored["documents"] = previous["documents"].clone();
    assert_eq!(restored, previous);
}

#[test]
fn a_source_removed_after_prepare_fails_without_changing_an_existing_native_document() {
    let folder = Folder::new();
    let source = folder.source(SOURCE);
    let native = Path::new(env!("TIARA_EXAMPLES")).join("1st Steps/RLC_1.TSC");
    let mut workspace = Workspace::default();
    workspace.open(&native).unwrap();
    let before = snapshot(&workspace);
    let token = open(&mut workspace);
    let prepared = prepare(&mut workspace, &token, &source);
    std::fs::remove_file(source).unwrap();
    assert!(
        workspace
            .finish_ltspice_import(&prepared, prepared.read())
            .is_err()
    );
    assert_eq!(snapshot(&workspace), before);
    workspace.cancel_ltspice_import(&token).unwrap();
}

#[test]
fn the_import_source_cannot_be_overwritten_through_the_settings_file() {
    let folder = Folder::new();
    let settings = folder.0.join("settings.json");
    std::fs::write(&settings, SOURCE).unwrap();
    let mut workspace = Workspace::default();
    workspace.configure_ltspice_import(&settings);
    let token = open(&mut workspace);
    let before = snapshot(&workspace);
    let alias = folder.0.join("source.asc");
    std::fs::hard_link(&settings, &alias).unwrap();
    for path in [&settings, &alias] {
        assert!(
            workspace
                .prepare_ltspice_import(&token, &path.to_string_lossy())
                .unwrap_err()
                .contains("application settings")
        );
    }
    assert_eq!(std::fs::read_to_string(&settings).unwrap(), SOURCE);
    assert_eq!(snapshot(&workspace), before);
    assert!(workspace.ltspice.settings.get(FILE_SETTING).is_none());
    workspace.cancel_ltspice_import(&token).unwrap();
}
