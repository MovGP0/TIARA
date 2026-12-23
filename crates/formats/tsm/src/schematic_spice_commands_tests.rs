use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate as macro_file;
use tiara_circuit::{
    schematic_document::{Document, Id, Point, Sheet, SpiceTextAction},
    spice_commands::CommandRow,
};

static NEXT: AtomicU64 = AtomicU64::new(1);

struct TestFile(PathBuf);

impl TestFile {
    fn new(extension: &str) -> Self {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../.temp");
        std::fs::create_dir_all(&folder).unwrap();
        Self(folder.join(format!(
            "spice-command-document-{}-{}.{extension}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        )))
    }
}

impl Drop for TestFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn rows(value: &str) -> Vec<CommandRow> {
    vec![
        CommandRow {
            command: ".TRAN".into(),
            value: value.into(),
        },
        CommandRow {
            command: ".TEMP".into(),
            value: String::new(),
        },
    ]
}

fn place(sheet: &mut Sheet) -> Id {
    sheet
        .edit_spice_commands(
            &rows(" 1n 1u"),
            None,
            SpiceTextAction::Place {
                at: Point::new(4, 9),
            },
        )
        .unwrap()
        .placed
        .unwrap()
}

fn save(sheet: &Sheet, file: &TestFile) -> serde_json::Value {
    macro_file::write(
        &file.0,
        &macro_file::Macro {
            circuit: sheet.project_document(),
            ..macro_file::Macro::default()
        },
    )
    .unwrap();
    serde_json::from_slice(&std::fs::read(&file.0).unwrap()).unwrap()
}

#[test]
fn old_and_empty_documents_keep_their_serialized_shape_and_version() {
    let old = r#"{"parts":[],"wires":[],"shapes":[],"notes":[],"next_id":0}"#;
    let document: Document = serde_json::from_str(old).unwrap();
    assert!(document.spice_commands().is_empty());
    assert_eq!(
        serde_json::to_value(&document).unwrap(),
        serde_json::from_str::<serde_json::Value>(old).unwrap()
    );
    let file = TestFile::new("tsm");
    assert_eq!(save(&Sheet::holding(document), &file)["version"], 1);
}

#[test]
fn command_lists_and_text_save_as_version_seven_and_reload_exactly() {
    for text in [false, true] {
        let file = TestFile::new("tsm");
        let mut sheet = Sheet::default();
        if text {
            place(&mut sheet);
        } else {
            sheet
                .edit_spice_commands(&rows(" 1n 1u"), None, SpiceTextAction::Accept)
                .unwrap();
        }
        let stored = save(&sheet, &file);
        assert_eq!(stored["version"], 7);
        assert_eq!(stored["circuit"]["spice_commands"][0], ".TRAN  1n 1u");
        assert!(
            macro_file::read(&file.0)
                .unwrap()
                .circuit
                .same_contents(sheet.document())
        );
        sheet
            .edit_spice_commands(&[], None, SpiceTextAction::Accept)
            .unwrap();
        assert_eq!(save(&sheet, &file)["version"], if text { 7 } else { 1 });
        assert!(
            macro_file::read(&file.0)
                .unwrap()
                .circuit
                .same_contents(sheet.document())
        );
    }
}

#[test]
fn copied_macro_bodies_own_independent_lists_and_raise_the_parent_file_version() {
    let file = TestFile::new("tsm");
    let mut outer = Sheet::default();
    let host = outer.place("U", Point::new(0, 0));
    let mut body = Sheet::default();
    place(&mut body);
    outer.set_macro_body(host, body.project_document());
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
    let attached = outer.document().last_spice_command_text();
    outer
        .edit_spice_commands(&rows("2n 3u"), attached, SpiceTextAction::Accept)
        .unwrap();
    assert!(outer.leave_macro());
    assert!(outer.document().spice_commands().is_empty());
    assert_eq!(
        outer.document().macro_body(host).unwrap().spice_commands(),
        [".TRAN  1n 1u"]
    );
    assert_eq!(
        outer.document().macro_body(copy).unwrap().spice_commands(),
        [".TRAN 2n 3u"]
    );
    assert_eq!(save(&outer, &file)["version"], 7);
    assert!(
        macro_file::read(&file.0)
            .unwrap()
            .circuit
            .same_contents(outer.document())
    );
}
