use super::*;
use crate::{AnalysisRequest, Edit};
use std::path::Path;

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let token = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../.temp")
            .join(format!("converter-window-{}-{token}", std::process::id()));
        std::fs::create_dir_all(path.join("Examples")).unwrap();
        Self(path)
    }

    fn catalogue(&self, names: &str) {
        let text = format!(
            r#"<catalog><manufacturer name="Owned"><converter name="Example" topology="1" vinmin="3" vinmax="12" voutmin="1" voutmax="5" iout="2" freqmin="50k" freqmax="500k">{names}</converter></manufacturer></catalog>"#
        );
        std::fs::write(self.0.join("converters.xml"), text).unwrap();
    }

    fn example(&self, name: &str) -> PathBuf {
        let path = self.0.join("Examples").join(name);
        let mut editor = crate::Editor::default();
        editor.example();
        editor.save(&path).unwrap();
        path
    }

    fn open(&self, workspace: &mut Workspace) -> ConverterInfo {
        let task = workspace_task(self, workspace);
        complete_search(workspace, task).info.unwrap()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        for name in ["a.tsm", "b.tsm", "alias.tsm", "native.tsc", "roundtrip.tsc"] {
            let _ = std::fs::remove_file(self.0.join("Examples").join(name));
        }
        let _ = std::fs::remove_file(self.0.join("converters.xml"));
        let _ = std::fs::remove_dir(self.0.join("Examples"));
        let _ = std::fs::remove_dir(&self.0);
    }
}

fn workspace_task(folder: &Folder, workspace: &mut Workspace) -> ConverterTask {
    workspace
        .begin_converters(Some(folder.0.clone()), None)
        .unwrap()
}

fn complete_search(workspace: &mut Workspace, task: ConverterTask) -> ConverterReply {
    match task.job {
        ConverterJob::Search(prepared) => workspace
            .finish_converter_search(prepared.execute())
            .unwrap(),
        ConverterJob::Ready(reply) => *reply,
        ConverterJob::Files(_) => panic!("Expected catalogue work"),
    }
}

fn selected(workspace: &mut Workspace, info: ConverterInfo) -> ConverterTask {
    workspace
        .converters_action(ConverterAction::OpenSelected {
            context: info.context,
            filters: info.filters,
        })
        .unwrap()
}

fn files(task: ConverterTask) -> PreparedConverterFiles {
    match task.job {
        ConverterJob::Files(prepared) => *prepared,
        _ => panic!("Expected circuit files"),
    }
}

fn ready(task: ConverterTask) -> ConverterReply {
    match task.job {
        ConverterJob::Ready(reply) => *reply,
        _ => panic!("Expected a dialog reply"),
    }
}

fn snapshot(workspace: &Workspace) -> serde_json::Value {
    serde_json::to_value(workspace.snapshot()).unwrap()
}

#[test]
fn catalogue_controls_search_real_filters_and_retain_edits_across_close() {
    let folder = Folder::new();
    folder.catalogue("a.tsm");
    let mut workspace = Workspace::default();
    let info = folder.open(&mut workspace);
    assert_eq!(info.manufacturers, ["All Manufacturers", "Owned"]);
    assert_eq!(info.selected_row, Some(0));
    assert_eq!(info.rows.len(), 1);
    let mut filters = info.filters;
    filters.values = ["3", "12", "5", "2", "50k", "500k"].map(str::to_owned);
    filters.manufacturer = "Owned".into();
    let task = workspace
        .converters_action(ConverterAction::Search {
            context: info.context,
            filters,
        })
        .unwrap();
    let info = complete_search(&mut workspace, task).info.unwrap();
    assert_eq!(info.rows.len(), 1);
    let mut filters = info.filters;
    filters.values[3] = "3".into();
    let task = workspace
        .converters_action(ConverterAction::Search {
            context: info.context,
            filters,
        })
        .unwrap();
    let info = complete_search(&mut workspace, task).info.unwrap();
    assert!(info.rows.is_empty());
    let mut filters = info.filters;
    filters.automotive = true;
    ready(
        workspace
            .converters_action(ConverterAction::Cancel {
                context: info.context,
                filters,
            })
            .unwrap(),
    );
    let info = folder.open(&mut workspace);
    assert_eq!(info.filters.values[3], "3");
    assert!(info.filters.automotive);
    assert!(info.rows.is_empty());
}

#[test]
fn missing_catalogue_and_numeric_errors_can_retry_with_a_current_context() {
    let folder = Folder::new();
    let mut workspace = Workspace::default();
    let info = folder.open(&mut workspace);
    assert!(info.error.is_some());
    assert!(info.rows.is_empty());
    folder.catalogue("a.tsm");
    let task = workspace
        .converters_action(ConverterAction::Search {
            context: info.context,
            filters: info.filters,
        })
        .unwrap();
    let info = complete_search(&mut workspace, task).info.unwrap();
    assert!(info.error.is_none());
    assert_eq!(info.rows.len(), 1);
    let mut filters = info.filters;
    filters.values[0] = "invalid".into();
    let task = workspace
        .converters_action(ConverterAction::Search {
            context: info.context,
            filters,
        })
        .unwrap();
    let info = complete_search(&mut workspace, task).info.unwrap();
    assert!(info.error.unwrap().contains("Min Input Voltage"));
}

#[test]
fn stale_search_row_and_duplicate_completions_cannot_replace_current_rows() {
    let folder = Folder::new();
    folder.catalogue("a.tsm");
    let mut workspace = Workspace::default();
    let task = workspace_task(&folder, &mut workspace);
    let ConverterJob::Search(old) = task.job else {
        panic!("Expected search")
    };
    let completed = old.clone().execute();
    let info = workspace
        .finish_converter_search(completed.clone())
        .unwrap()
        .info
        .unwrap();
    assert!(workspace.finish_converter_search(completed).is_err());
    let original = info.context.clone();
    let task = workspace
        .converters_action(ConverterAction::Select {
            context: info.context,
            filters: info.filters.clone(),
            row: 0,
        })
        .unwrap();
    assert!(ready(task).info.is_some());
    assert!(
        workspace
            .converters_action(ConverterAction::Select {
                context: original,
                filters: info.filters,
                row: 0
            })
            .is_err()
    );
    folder.open(&mut workspace);
    assert!(workspace.finish_converter_search(old.execute()).is_err());
}

#[test]
fn multiple_files_open_atomically_and_keep_the_existing_dirty_circuit_and_result() {
    let folder = Folder::new();
    folder.catalogue("a.tsm&#13;&#10;b.tsm");
    let first = folder.example("a.tsm");
    let second = folder.example("b.tsm");
    let bytes = std::fs::read(&first).unwrap();
    let mut workspace = Workspace::default();
    let old_id = workspace.new_document(true).document_id;
    workspace.active_mut().edit(Edit::SelectAll {}).unwrap();
    workspace
        .active_mut()
        .edit(Edit::Move { dx: 1, dy: 2 })
        .unwrap();
    let request = workspace
        .active_mut()
        .prepare_analysis(AnalysisRequest::OperatingPoint)
        .unwrap();
    let run = request.execute().unwrap();
    workspace
        .active_mut()
        .finish_analysis(&request, run)
        .unwrap();
    let before = snapshot(&workspace);
    let result = serde_json::to_value(workspace.active_mut().analysis_status()).unwrap();
    let info = folder.open(&mut workspace);
    let prepared = files(selected(&mut workspace, info));
    let loaded = prepared.load();
    assert_eq!(snapshot(&workspace), before);
    let reply = workspace.finish_converter_files(&prepared, loaded).unwrap();
    let document = reply.document.unwrap();
    assert_eq!(document.name, "b.tsm");
    assert_eq!(document.documents.len(), 4);
    assert!(!document.modified && !document.can_undo);
    assert!(document.selected.is_empty());
    assert_eq!(
        workspace.active_mut().path.as_deref(),
        Some(second.as_path())
    );
    workspace.activate(&old_id).unwrap();
    let mut restored = snapshot(&workspace);
    restored["documents"] = before["documents"].clone();
    assert_eq!(restored, before);
    assert_eq!(
        serde_json::to_value(workspace.active_mut().analysis_status()).unwrap(),
        result
    );
    assert_eq!(std::fs::read(first).unwrap(), bytes);
    assert!(
        workspace
            .finish_converter_files(&prepared, prepared.load())
            .is_err()
    );
}

#[test]
fn converter_completion_uses_rules_changed_while_files_were_loading() {
    let folder = Folder::new();
    folder.catalogue("a.tsm");
    let path = folder.example("a.tsm");
    let mut source = crate::Editor::default();
    source
        .edit(Edit::Place {
            kind: "R".into(),
            at: tiara_circuit::schematic_document::Point::new(0, 0),
        })
        .unwrap();
    source.save(&path).unwrap();
    let mut workspace = Workspace::default();
    let info = folder.open(&mut workspace);
    let prepared = files(selected(&mut workspace, info));
    let loaded = prepared.load();
    let mut rules =
        tiara_core::electrical_rules::ElectricalRulesSettings::built_in_defaults().rules;
    rules.warn_unconnected_pins = false;
    workspace.configure_analysis_erc(rules);
    workspace.finish_converter_files(&prepared, loaded).unwrap();
    assert!(
        !workspace
            .active_mut()
            .check_rules()
            .rows
            .iter()
            .any(|row| row.message.ends_with("is joined to nothing"))
    );
}

#[test]
fn an_invalid_second_file_publishes_no_partial_tab_and_retries_after_repair() {
    let folder = Folder::new();
    folder.catalogue("a.tsm&#13;&#10;b.tsm");
    folder.example("a.tsm");
    let bad = folder.0.join("Examples/b.tsm");
    std::fs::write(&bad, b"not a circuit").unwrap();
    let mut workspace = Workspace::default();
    let before = snapshot(&workspace);
    let info = folder.open(&mut workspace);
    let prepared = files(selected(&mut workspace, info));
    let reply = workspace
        .finish_converter_files(&prepared, prepared.load())
        .unwrap();
    let info = reply.info.unwrap();
    assert!(info.error.is_some());
    assert_eq!(snapshot(&workspace), before);
    folder.example("b.tsm");
    let prepared = files(selected(&mut workspace, info));
    let document = workspace
        .finish_converter_files(&prepared, prepared.load())
        .unwrap()
        .document
        .unwrap();
    assert_eq!(document.documents.len(), 2);
}

#[test]
fn declining_any_missing_example_cancels_all_paths_even_after_a_later_yes() {
    let folder = Folder::new();
    folder.catalogue("missing-one.tsm&#13;&#10;a.tsm&#13;&#10;missing-two.tsm");
    folder.example("a.tsm");
    let mut workspace = Workspace::default();
    let before = snapshot(&workspace);
    let info = folder.open(&mut workspace);
    let info = ready(selected(&mut workspace, info)).info.unwrap();
    assert_eq!(info.missing_example.as_deref(), Some("missing-one.tsm"));
    let task = workspace
        .converters_action(ConverterAction::MissingDecision {
            context: info.context,
            download: false,
        })
        .unwrap();
    assert!(!task.download_requested);
    let info = ready(task).info.unwrap();
    assert_eq!(info.missing_example.as_deref(), Some("missing-two.tsm"));
    let task = workspace
        .converters_action(ConverterAction::MissingDecision {
            context: info.context,
            download: true,
        })
        .unwrap();
    assert!(task.download_requested);
    let reply = ready(task);
    assert!(reply.info.is_none() && reply.document.is_none());
    assert_eq!(snapshot(&workspace), before);
}

#[test]
fn accepting_a_missing_example_requests_only_the_fixed_add_on_and_opens_existing_paths() {
    let folder = Folder::new();
    folder.catalogue("missing.tsm&#13;&#10;a.tsm");
    folder.example("a.tsm");
    let mut workspace = Workspace::default();
    let info = folder.open(&mut workspace);
    let info = ready(selected(&mut workspace, info)).info.unwrap();
    let task = workspace
        .converters_action(ConverterAction::MissingDecision {
            context: info.context,
            download: true,
        })
        .unwrap();
    assert!(task.download_requested);
    let prepared = files(task);
    let document = workspace
        .finish_converter_files(&prepared, prepared.load())
        .unwrap()
        .document
        .unwrap();
    assert_eq!(document.documents.len(), 1);
    assert_eq!(document.name, "a.tsm");
}

#[test]
fn aliases_reuse_an_open_macro_scope_without_reloading_dirty_content() {
    let folder = Folder::new();
    let source = folder.example("a.tsm");
    let alias = folder.0.join("Examples/alias.tsm");
    std::fs::hard_link(&source, &alias).unwrap();
    folder.catalogue("a.tsm&#13;&#10;alias.tsm");
    let mut workspace = Workspace::default();
    workspace.open(&source).unwrap();
    let part = workspace.active_mut().sheet.document().parts()[0].id;
    workspace.active_mut().sheet.select(part, false);
    workspace.active_mut().enter_macro_scope().unwrap();
    let before = snapshot(&workspace);
    std::fs::write(&source, b"do not reload this file").unwrap();
    let info = folder.open(&mut workspace);
    let prepared = files(selected(&mut workspace, info));
    workspace
        .finish_converter_files(&prepared, prepared.load())
        .unwrap();
    assert_eq!(snapshot(&workspace), before);
}

#[test]
fn unavailable_installation_and_cancel_leave_all_documents_unchanged() {
    let folder = Folder::new();
    folder.catalogue("missing.tsm");
    let mut workspace = Workspace::default();
    let before = snapshot(&workspace);
    assert!(workspace.begin_converters(None, None).is_err());
    let info = folder.open(&mut workspace);
    let info = ready(selected(&mut workspace, info)).info.unwrap();
    let reply = ready(
        workspace
            .converters_action(ConverterAction::Cancel {
                context: info.context,
                filters: info.filters,
            })
            .unwrap(),
    );
    assert!(reply.info.is_none());
    assert_eq!(snapshot(&workspace), before);
    let info = folder.open(&mut workspace);
    assert!(info.missing_example.is_none());
}

#[test]
fn invalid_cancel_cannot_clear_the_current_missing_example_decision() {
    let folder = Folder::new();
    folder.catalogue("missing.tsm");
    let mut workspace = Workspace::default();
    let info = folder.open(&mut workspace);
    let info = ready(selected(&mut workspace, info)).info.unwrap();
    let before = serde_json::to_value(workspace.converters.reply(None).unwrap()).unwrap();
    let mut filters = info.filters;
    filters.manufacturer = "not in this catalogue".into();
    assert!(
        workspace
            .converters_action(ConverterAction::Cancel {
                context: info.context,
                filters
            })
            .is_err()
    );
    assert_eq!(
        serde_json::to_value(workspace.converters.reply(None).unwrap()).unwrap(),
        before
    );
}

#[test]
fn a_failed_or_busy_search_keeps_the_session_recoverable_without_changing_documents() {
    let folder = Folder::new();
    folder.catalogue("a.tsm");
    let mut workspace = Workspace::default();
    let info = folder.open(&mut workspace);
    let context = info.context;
    let filters = info.filters;
    let before = snapshot(&workspace);
    let task = workspace
        .converters_action(ConverterAction::Search {
            context: context.clone(),
            filters: filters.clone(),
        })
        .unwrap();
    let ConverterJob::Search(prepared) = task.job else {
        panic!("Expected search")
    };
    assert!(
        workspace
            .converters_action(ConverterAction::Cancel { context, filters })
            .is_err()
    );
    let info = workspace
        .fail_converter_search(&prepared, "worker stopped".into())
        .unwrap()
        .info
        .unwrap();
    assert_eq!(info.error.as_deref(), Some("worker stopped"));
    assert!(
        workspace
            .finish_converter_search(prepared.execute())
            .is_err()
    );
    let task = workspace
        .converters_action(ConverterAction::Search {
            context: info.context,
            filters: info.filters,
        })
        .unwrap();
    assert!(
        complete_search(&mut workspace, task)
            .info
            .unwrap()
            .error
            .is_none()
    );
    assert_eq!(snapshot(&workspace), before);
}

#[test]
fn a_new_session_rejects_an_earlier_file_completion() {
    let folder = Folder::new();
    folder.catalogue("a.tsm");
    folder.example("a.tsm");
    let mut workspace = Workspace::default();
    let info = folder.open(&mut workspace);
    let prepared = files(selected(&mut workspace, info));
    let loaded = prepared.load();
    let current = folder.open(&mut workspace);
    let before = snapshot(&workspace);
    assert!(workspace.finish_converter_files(&prepared, loaded).is_err());
    assert_eq!(snapshot(&workspace), before);
    assert_eq!(
        workspace
            .converters
            .reply(None)
            .unwrap()
            .info
            .unwrap()
            .context,
        current.context
    );
}

#[test]
fn closing_an_existing_tab_during_a_pending_load_publishes_nothing() {
    let folder = Folder::new();
    folder.catalogue("a.tsm&#13;&#10;b.tsm");
    let first = folder.example("a.tsm");
    folder.example("b.tsm");
    let mut workspace = Workspace::default();
    workspace.open(&first).unwrap();
    let info = folder.open(&mut workspace);
    let prepared = files(selected(&mut workspace, info));
    let loaded = prepared.load();
    let close = workspace.prepare_close();
    workspace.finish_close(&close, true).unwrap();
    let before = snapshot(&workspace);
    let info = workspace
        .finish_converter_files(&prepared, loaded)
        .unwrap()
        .info
        .unwrap();
    assert!(info.error.unwrap().contains("changed or closed"));
    assert_eq!(snapshot(&workspace), before);
}

#[test]
fn a_file_opened_while_the_reader_runs_is_reused_with_its_current_selection() {
    let folder = Folder::new();
    folder.catalogue("a.tsm");
    let source = folder.example("a.tsm");
    let mut workspace = Workspace::default();
    let info = folder.open(&mut workspace);
    let prepared = files(selected(&mut workspace, info));
    let loaded = prepared.load();
    let opened = workspace.open(&source).unwrap().document_id;
    workspace.active_mut().edit(Edit::SelectAll {}).unwrap();
    let before = snapshot(&workspace);
    let document = workspace
        .finish_converter_files(&prepared, loaded)
        .unwrap()
        .document
        .unwrap();
    assert_eq!(document.document_id, opened);
    assert_eq!(snapshot(&workspace), before);
}

#[test]
fn a_native_converter_circuit_keeps_its_format_and_lossless_save_metadata() {
    let folder = Folder::new();
    folder.catalogue("native.tsc");
    let original = Path::new(env!("TIARA_EXAMPLES")).join("1st Steps/RLC_1.TSC");
    let source = folder.0.join("Examples/native.tsc");
    std::fs::copy(original, &source).unwrap();
    let before = std::fs::read(&source).unwrap();
    let mut workspace = Workspace::default();
    let info = folder.open(&mut workspace);
    let prepared = files(selected(&mut workspace, info));
    let document = workspace
        .finish_converter_files(&prepared, prepared.load())
        .unwrap()
        .document
        .unwrap();
    assert_eq!(document.format, crate::Format::Tsc);
    assert!(!document.modified && !document.can_undo);
    assert!(workspace.active_mut().native_file);
    let destination = folder.0.join("Examples/roundtrip.tsc");
    workspace.active_mut().save(&destination).unwrap();
    assert_eq!(std::fs::read(&destination).unwrap(), before);
    assert_eq!(std::fs::read(&source).unwrap(), before);
}
