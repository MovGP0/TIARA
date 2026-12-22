use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::global_parameters::{GlobalParameterRow, GlobalParameters, RuntimeParameterObject};
use crate::schematic_document::{Document, ParameterTextAction, Point, Sheet};
use crate::{macro_file, schematic_file};

static NEXT: AtomicU64 = AtomicU64::new(1);

struct TestFile(PathBuf);

impl TestFile {
    fn new(extension: &str) -> Self {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.temp");
        std::fs::create_dir_all(&folder).unwrap();
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        Self(folder.join(format!(
            "global-parameter-document-{}-{number}.{extension}",
            std::process::id()
        )))
    }
}

impl Drop for TestFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn definitions(value: &str) -> GlobalParameters {
    GlobalParameters {
        rows: vec![
            GlobalParameterRow::new("Supply", value, true),
            GlobalParameterRow::new("Bias", "Supply/2", false),
        ],
        objects: vec![RuntimeParameterObject {
            name: "Bias".into(),
            factor: 3,
        }],
    }
}

fn native_sheet() -> Sheet {
    let path = Path::new(env!("TIARA_EXAMPLES")).join("1st Steps/RLC_1.TSC");
    Sheet::holding(schematic_file::read(&path).unwrap())
}

#[test]
fn nested_parameter_text_raises_version_above_root_definitions_and_reloads() {
    let file = TestFile::new("tsm");
    let mut outer = Sheet::default();
    let host = outer.place("U", Point::new(0, 0));
    outer.set_global_parameters(definitions("10"));
    let mut body = Sheet::default();
    body.edit_global_parameters(
        &definitions("3").rows,
        Vec::new(),
        ParameterTextAction::Place {
            at: Point::new(2, 3),
        },
        &[],
    )
    .unwrap();
    outer.set_macro_body(host, body.project_document());
    macro_file::write(
        &file.0,
        &macro_file::Macro {
            circuit: outer.project_document(),
            ..macro_file::Macro::default()
        },
    )
    .unwrap();
    let saved: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&file.0).unwrap()).unwrap();
    assert_eq!(saved["version"], 6);
    let restored = macro_file::read(&file.0).unwrap();
    assert!(restored.circuit.same_contents(&outer.project_document()));
    outer.select(host, false);
    outer.copy_selection();
    outer.paste(Point::new(10, 0));
    let copy = outer
        .document()
        .parts()
        .iter()
        .find(|part| part.id != host)
        .unwrap()
        .id;
    outer.select(copy, false);
    assert!(outer.enter_macro());
    outer
        .edit_global_parameters(
            &definitions("7").rows,
            Vec::new(),
            ParameterTextAction::Accept {
                attached: None,
                minimum_aggregate_mode: false,
            },
            &[],
        )
        .unwrap();
    assert!(outer.leave_macro());
    assert!(
        outer.document().macro_body(host).unwrap().notes()[0]
            .text
            .contains("Supply=3")
    );
    assert!(
        outer.document().macro_body(copy).unwrap().notes()[0]
            .text
            .contains("Supply=7")
    );
}

#[test]
fn native_parameter_text_without_definitions_refuses_preflight_and_preserves_destination() {
    let file = TestFile::new("tsc");
    std::fs::write(&file.0, b"Keep destination").unwrap();
    let mut sheet = native_sheet();
    sheet
        .edit_global_parameters(
            &definitions("3").rows,
            Vec::new(),
            ParameterTextAction::Place {
                at: Point::new(2, 3),
            },
            &[],
        )
        .unwrap();
    sheet.set_global_parameters(GlobalParameters::default());
    assert!(matches!(
        schematic_file::validate_write(&sheet),
        Err(schematic_file::Error::NativeGlobalParametersUnsupported)
    ));
    assert!(matches!(
        schematic_file::write(&file.0, &mut sheet),
        Err(schematic_file::Error::NativeGlobalParametersUnsupported)
    ));
    assert_eq!(std::fs::read(&file.0).unwrap(), b"Keep destination");
    assert!(sheet.is_modified());
}

#[test]
fn empty_and_older_documents_keep_their_original_serialized_shape() {
    let old = r#"{"parts":[],"wires":[],"shapes":[],"notes":[],"next_id":0}"#;
    let document: Document = serde_json::from_str(old).unwrap();
    assert!(document.global_parameters().is_empty());
    assert_eq!(
        serde_json::to_value(document).unwrap(),
        serde_json::from_str::<serde_json::Value>(old).unwrap()
    );
}

#[test]
fn parameter_changes_are_one_undo_step_and_take_part_in_dirty_checks() {
    let mut sheet = Sheet::default();
    let id = sheet.place("R", Point::new(3, 4));
    sheet.mark_saved();
    let before = sheet.document().clone();
    let parameters = definitions("12");
    assert!(sheet.set_global_parameters(parameters.clone()));
    assert!(sheet.is_modified());
    assert_eq!(sheet.document().global_parameters(), &parameters);
    assert_eq!(sheet.document().is_selected(id), before.is_selected(id));
    assert_eq!(sheet.document().parts()[0].id, id);
    assert!(!sheet.set_global_parameters(parameters));
    sheet.undo();
    assert!(!sheet.is_modified());
    assert!(sheet.document().same_contents(&before));
    sheet.redo();
    assert_eq!(sheet.document().global_parameters().rows[0].value, "12");
    assert!(sheet.is_modified());
    sheet.mark_saved();
    sheet.undo();
    assert!(sheet.is_modified());
}

#[test]
fn definitions_and_runtime_objects_save_as_version_five_and_reload_with_flags() {
    let file = TestFile::new("tsm");
    let mut sheet = Sheet::default();
    let parameters = definitions("10");
    sheet.set_global_parameters(parameters.clone());
    macro_file::write(
        &file.0,
        &macro_file::Macro {
            circuit: sheet.project_document(),
            ..macro_file::Macro::default()
        },
    )
    .unwrap();
    let saved: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&file.0).unwrap()).unwrap();
    assert_eq!(saved["version"], 5);
    let reopened = macro_file::read(&file.0).unwrap();
    assert_eq!(reopened.circuit.global_parameters(), &parameters);
    assert!(reopened.circuit.global_parameters().rows[0].is_visible());
    assert!(!reopened.circuit.global_parameters().rows[1].is_visible());
}

#[test]
fn a_selected_part_scope_shares_the_parent_circuit_definitions() {
    let mut sheet = Sheet::default();
    let selected = sheet.place("R", Point::new(0, 0));
    sheet.place("C", Point::new(8, 0));
    sheet.set_global_parameters(definitions("10"));
    sheet.select(selected, false);
    assert!(sheet.enter_macro());
    assert_eq!(sheet.document().global_parameters(), &definitions("10"));
    sheet.set_global_parameters(definitions("24"));
    assert_eq!(
        sheet.project_document().global_parameters(),
        &definitions("24")
    );
    assert!(sheet.leave_macro());
    assert_eq!(sheet.document().global_parameters(), &definitions("24"));
    assert_eq!(sheet.document().parts().len(), 2);
}

#[test]
fn macro_body_definitions_are_independent_and_raise_the_project_file_version() {
    let file = TestFile::new("tsm");
    let mut outer = Sheet::default();
    let host = outer.place("U", Point::new(0, 0));
    outer.set_global_parameters(definitions("10"));
    let mut body = Sheet::default();
    body.place("R", Point::new(0, 0));
    body.set_global_parameters(definitions("5"));
    assert!(outer.set_macro_body(host, body.project_document()));
    outer.select(host, false);
    assert!(outer.enter_macro());
    assert_eq!(outer.document().global_parameters(), &definitions("5"));
    outer.set_global_parameters(definitions("3"));
    assert!(outer.leave_macro());
    assert_eq!(outer.document().global_parameters(), &definitions("10"));
    let project = outer.project_document();
    assert_eq!(
        project.macro_body(host).unwrap().global_parameters(),
        &definitions("3")
    );
    macro_file::write(
        &file.0,
        &macro_file::Macro {
            circuit: project,
            ..macro_file::Macro::default()
        },
    )
    .unwrap();
    let reopened = macro_file::read(&file.0).unwrap();
    assert_eq!(
        reopened
            .circuit
            .macro_body(host)
            .unwrap()
            .global_parameters(),
        &definitions("3")
    );
    let mut no_root_parameters = outer.clone();
    no_root_parameters.set_global_parameters(GlobalParameters::default());
    macro_file::write(
        &file.0,
        &macro_file::Macro {
            circuit: no_root_parameters.project_document(),
            ..macro_file::Macro::default()
        },
    )
    .unwrap();
    let saved: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&file.0).unwrap()).unwrap();
    assert_eq!(saved["version"], 5);
}

#[test]
fn runtime_object_only_definitions_are_still_persistent_content() {
    let mut sheet = Sheet::default();
    let objects = GlobalParameters {
        objects: vec![RuntimeParameterObject {
            name: "Sweep".into(),
            factor: 7,
        }],
        ..GlobalParameters::default()
    };
    assert!(!objects.is_empty());
    sheet.set_global_parameters(objects.clone());
    let before = sheet.document().clone();
    assert!(!before.same_contents(&Document::default()));
    let text = serde_json::to_string(&before).unwrap();
    let restored: Document = serde_json::from_str(&text).unwrap();
    assert_eq!(restored.global_parameters(), &objects);
}

#[test]
fn native_preflight_cannot_silently_discard_global_parameter_definitions() {
    let mut sheet = native_sheet();
    sheet.set_global_parameters(definitions("10"));
    assert!(matches!(
        schematic_file::validate_write(&sheet),
        Err(schematic_file::Error::NativeGlobalParametersUnsupported)
    ));
    assert!(sheet.is_modified());
}

#[test]
fn native_write_refuses_before_truncating_a_destination_or_marking_the_sheet_saved() {
    let file = TestFile::new("tsc");
    std::fs::write(&file.0, b"keep existing output").unwrap();
    let mut sheet = native_sheet();
    sheet.set_global_parameters(definitions("10"));
    assert!(matches!(
        schematic_file::write(&file.0, &mut sheet),
        Err(schematic_file::Error::NativeGlobalParametersUnsupported)
    ));
    assert_eq!(std::fs::read(&file.0).unwrap(), b"keep existing output");
    assert!(sheet.is_modified());
}

#[test]
fn a_native_macro_body_cannot_lose_parameter_metadata_through_the_outer_encoder() {
    let path = Path::new(env!("TIARA_EXAMPLES")).join("HIERDEMO.TSC");
    let mut sheet = Sheet::holding(schematic_file::read(&path).unwrap());
    let host = sheet
        .document()
        .parts()
        .iter()
        .find(|part| sheet.document().macro_body(part.id).is_some())
        .unwrap()
        .id;
    sheet.select(host, false);
    assert!(sheet.enter_macro());
    sheet.set_global_parameters(definitions("10"));
    assert!(matches!(
        schematic_file::validate_write(&sheet),
        Err(schematic_file::Error::NativeGlobalParametersUnsupported)
    ));
}

#[test]
fn copied_macro_instances_keep_independent_parameter_definitions() {
    let mut sheet = Sheet::default();
    let host = sheet.place("U", Point::new(0, 0));
    sheet.set_global_parameters(definitions("24"));
    let mut body = Sheet::default();
    body.set_global_parameters(definitions("5"));
    sheet.set_macro_body(host, body.project_document());
    sheet.select(host, false);
    sheet.copy_selection();
    sheet.paste(Point::new(10, 0));
    let copy = sheet
        .document()
        .parts()
        .iter()
        .find(|part| part.id != host)
        .unwrap()
        .id;
    sheet.select(copy, false);
    assert!(sheet.enter_macro());
    sheet.set_global_parameters(definitions("3"));
    assert!(sheet.leave_macro());
    assert_eq!(sheet.document().global_parameters(), &definitions("24"));
    assert_eq!(
        sheet
            .document()
            .macro_body(host)
            .unwrap()
            .global_parameters(),
        &definitions("5")
    );
    assert_eq!(
        sheet
            .document()
            .macro_body(copy)
            .unwrap()
            .global_parameters(),
        &definitions("3")
    );
}

#[test]
fn clearing_all_parameter_metadata_restores_the_original_owned_format_version() {
    let file = TestFile::new("tsm");
    let mut sheet = Sheet::default();
    sheet.set_global_parameters(definitions("10"));
    sheet.mark_saved();
    assert!(sheet.set_global_parameters(GlobalParameters::default()));
    assert!(sheet.is_modified());
    macro_file::write(
        &file.0,
        &macro_file::Macro {
            circuit: sheet.project_document(),
            ..macro_file::Macro::default()
        },
    )
    .unwrap();
    let saved: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&file.0).unwrap()).unwrap();
    assert_eq!(saved["version"], 1);
    assert!(saved["circuit"].get("global_parameters").is_none());
}
