use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate as macro_file;
use tiara_circuit::global_parameters::{
    GlobalParameterRow, GlobalParameters, RuntimeParameterObject,
};
use tiara_circuit::schematic_document::{ParameterTextAction, Point, Sheet};

static NEXT: AtomicU64 = AtomicU64::new(1);

struct TestFile(PathBuf);

impl TestFile {
    fn new(extension: &str) -> Self {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../.temp");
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
