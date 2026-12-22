use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use super::*;
use crate::global_parameters::GlobalParameterRow;
use crate::schematic_document::{Document, ParameterTextAction};
use crate::{macro_file, schematic_file};

static NEXT: AtomicU64 = AtomicU64::new(1);

struct TestFile(PathBuf);

impl TestFile {
    fn new(extension: &str) -> Self {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.temp");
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

fn native_sheet() -> Sheet {
    Sheet::holding(
        schematic_file::read(&Path::new(env!("TIARA_EXAMPLES")).join("1st Steps/RLC_1.TSC"))
            .unwrap(),
    )
}

#[test]
fn list_accept_has_atomic_undo_and_does_not_insert_text() {
    let mut sheet = Sheet::default();
    let part = sheet.place("R", Point::new(0, 0));
    sheet.select(part, false);
    sheet.mark_saved();
    let before = sheet.document().clone();
    let result = sheet
        .edit_spice_commands(&rows(" 1n 1u"), None, SpiceTextAction::Accept)
        .unwrap();
    assert!(result.changed);
    assert!(result.placed.is_none() && result.updated.is_none());
    assert_eq!(sheet.document().spice_commands(), [".TRAN  1n 1u"]);
    assert!(sheet.document().notes().is_empty());
    assert!(sheet.document().is_selected(part));
    sheet.undo();
    assert!(sheet.document().same_contents(&before));
    assert!(!sheet.is_modified());
    sheet.redo();
    assert_eq!(sheet.document().spice_commands(), [".TRAN  1n 1u"]);
    assert!(sheet.is_modified());
}

#[test]
fn placement_updates_the_list_and_adds_typed_text_in_one_undo_step() {
    let mut sheet = Sheet::default();
    sheet.mark_saved();
    let id = place(&mut sheet);
    let note = &sheet.document().notes()[0];
    assert_eq!(note.id, id);
    assert_eq!(note.at, Point::new(4, 9));
    assert_eq!(note.text, ".TRAN  1n 1u");
    assert!(note.is_spice_command_text());
    assert!(!note.is_parameter_text());
    assert_eq!(
        sheet.document().spice_commands(),
        std::slice::from_ref(&note.text)
    );
    sheet.undo();
    assert!(sheet.document().notes().is_empty());
    assert!(sheet.document().spice_commands().is_empty());
    assert!(!sheet.is_modified());
    assert!(!sheet.can_undo());
    sheet.redo();
    assert_eq!(sheet.document().last_spice_command_text(), Some(id));
}

#[test]
fn captured_last_text_is_updated_independently_of_selection() {
    let mut sheet = Sheet::default();
    let first = place(&mut sheet);
    let last = place(&mut sheet);
    sheet.select(first, false);
    assert_eq!(sheet.document().last_spice_command_text(), Some(last));
    let before = sheet.document().clone();
    let result = sheet
        .edit_spice_commands(
            &rows("2n 2u"),
            sheet.document().last_spice_command_text(),
            SpiceTextAction::Place {
                at: Point::new(90, 90),
            },
        )
        .unwrap();
    assert!(result.placed.is_none());
    assert_eq!(result.updated, Some(last));
    assert_eq!(sheet.document().notes().len(), 2);
    assert_eq!(sheet.document().notes()[0].text, ".TRAN  1n 1u");
    assert_eq!(sheet.document().notes()[1].text, ".TRAN 2n 2u");
    assert_eq!(sheet.document().notes()[1].at, Point::new(4, 9));
    assert!(sheet.document().is_selected(first));
    sheet.undo();
    assert!(sheet.document().same_contents(&before));
}

#[test]
fn accepting_an_attachment_updates_both_the_list_and_text() {
    let mut sheet = Sheet::default();
    let id = place(&mut sheet);
    let result = sheet
        .edit_spice_commands(&rows("2n 3u"), Some(id), SpiceTextAction::Accept)
        .unwrap();
    assert_eq!(result.updated, Some(id));
    assert_eq!(sheet.document().spice_commands(), [".TRAN 2n 3u"]);
    assert_eq!(sheet.document().notes()[0].text, ".TRAN 2n 3u");
}

#[test]
fn empty_commands_clear_the_list_but_keep_attached_text_for_both_actions() {
    for action in [
        SpiceTextAction::Accept,
        SpiceTextAction::Place {
            at: Point::new(0, 0),
        },
    ] {
        let mut sheet = Sheet::default();
        let id = place(&mut sheet);
        sheet.mark_saved();
        let before = sheet.document().clone();
        let result = sheet.edit_spice_commands(&[], Some(id), action).unwrap();
        assert!(result.changed);
        assert!(result.placed.is_none() && result.updated.is_none());
        assert!(sheet.document().spice_commands().is_empty());
        assert_eq!(sheet.document().notes(), before.notes());
        assert!(sheet.document().has_spice_command_data());
        sheet.undo();
        assert!(sheet.document().same_contents(&before));
        assert!(!sheet.is_modified());
    }
}

#[test]
fn unchanged_and_empty_edits_add_no_history() {
    let mut sheet = Sheet::default();
    assert!(
        !sheet
            .edit_spice_commands(
                &[],
                None,
                SpiceTextAction::Place {
                    at: Point::new(1, 2)
                }
            )
            .unwrap()
            .changed
    );
    assert!(!sheet.can_undo());
    let id = place(&mut sheet);
    sheet.mark_saved();
    let history = sheet.behind.len();
    assert!(
        !sheet
            .edit_spice_commands(&rows(" 1n 1u"), Some(id), SpiceTextAction::Accept)
            .unwrap()
            .changed
    );
    assert_eq!(sheet.behind.len(), history);
    assert!(!sheet.is_modified());
}

#[test]
fn invalid_attachments_and_identity_overflow_publish_no_partial_list_changes() {
    let mut sheet = Sheet::default();
    let plain = sheet.write(NoteKind::Text, Point::new(0, 0));
    sheet
        .edit_global_parameters(
            &[GlobalParameterRow::new("Supply", "12", true)],
            Vec::new(),
            ParameterTextAction::Place {
                at: Point::new(1, 1),
            },
            &[],
        )
        .unwrap();
    let parameter = sheet.document().notes()[1].id;
    let before = sheet.document().clone();
    let history = sheet.behind.len();
    for id in [plain, parameter, Id(u32::MAX)] {
        assert_eq!(
            sheet.edit_spice_commands(&rows("2n 3u"), Some(id), SpiceTextAction::Accept),
            Err(SpiceTextError::InvalidAttachment)
        );
    }
    assert!(sheet.document().same_contents(&before));
    assert_eq!(sheet.behind.len(), history);
    sheet.document.next_id = u32::MAX;
    assert_eq!(
        sheet.edit_spice_commands(
            &rows("2n 3u"),
            None,
            SpiceTextAction::Place {
                at: Point::new(0, 0)
            }
        ),
        Err(SpiceTextError::IdentityOverflow)
    );
    assert!(sheet.document().spice_commands().is_empty());
    assert_eq!(sheet.behind.len(), history);
    assert_eq!(sheet.document.next_id, u32::MAX);
}

#[test]
fn global_parameter_refresh_preserves_spice_text_and_spice_edits_preserve_other_notes() {
    let mut sheet = Sheet::default();
    let id = place(&mut sheet);
    sheet
        .edit_global_parameters(
            &[GlobalParameterRow::new("Supply", "12", false)],
            Vec::new(),
            ParameterTextAction::Place {
                at: Point::new(1, 1),
            },
            &[],
        )
        .unwrap();
    let plain = sheet.write(NoteKind::Text, Point::new(2, 2));
    let other = sheet.document().notes()[1..].to_vec();
    sheet
        .edit_spice_commands(&rows("2n 3u"), Some(id), SpiceTextAction::Accept)
        .unwrap();
    assert_eq!(sheet.document().notes()[1..], other);
    sheet
        .edit_global_parameters(
            &[GlobalParameterRow::new("Supply", "24", true)],
            Vec::new(),
            ParameterTextAction::Accept {
                attached: None,
                minimum_aggregate_mode: false,
            },
            &[],
        )
        .unwrap();
    assert_eq!(sheet.document().notes()[0].text, ".TRAN 2n 3u");
    assert_eq!(sheet.document().notes()[2].id, plain);
    assert_eq!(sheet.document().spice_commands(), [".TRAN 2n 3u"]);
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
fn selected_part_scope_merges_the_circuit_list_and_owned_text() {
    let mut sheet = Sheet::default();
    let part = sheet.place("R", Point::new(0, 0));
    let text = place(&mut sheet);
    sheet.select(part, false);
    sheet.select(text, true);
    assert!(sheet.enter_macro());
    assert_eq!(sheet.document().spice_commands(), [".TRAN  1n 1u"]);
    sheet
        .edit_spice_commands(&rows("2n 3u"), Some(text), SpiceTextAction::Accept)
        .unwrap();
    assert!(sheet.leave_macro());
    assert_eq!(sheet.document().spice_commands(), [".TRAN 2n 3u"]);
    assert_eq!(sheet.document().notes()[0].text, ".TRAN 2n 3u");
    sheet.undo();
    assert_eq!(sheet.document().spice_commands(), [".TRAN  1n 1u"]);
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

#[test]
fn native_command_list_preflight_refuses_metadata_it_cannot_encode() {
    let mut sheet = native_sheet();
    sheet
        .edit_spice_commands(&rows("1n 1u"), None, SpiceTextAction::Accept)
        .unwrap();
    assert!(matches!(
        schematic_file::validate_write(&sheet),
        Err(schematic_file::Error::NativeSpiceCommandsUnsupported)
    ));
}

#[test]
fn native_command_list_write_preserves_destination_and_unsaved_checkpoint() {
    let file = TestFile::new("tsc");
    std::fs::write(&file.0, b"Keep destination").unwrap();
    let mut sheet = native_sheet();
    sheet
        .edit_spice_commands(&rows("1n 1u"), None, SpiceTextAction::Accept)
        .unwrap();
    assert!(schematic_file::write(&file.0, &mut sheet).is_err());
    assert_eq!(std::fs::read(&file.0).unwrap(), b"Keep destination");
    assert!(sheet.is_modified());
}

#[test]
fn native_text_without_commands_and_unmodified_source_fast_path_are_guarded() {
    let mut sheet = native_sheet();
    place(&mut sheet);
    sheet
        .edit_spice_commands(&[], None, SpiceTextAction::Accept)
        .unwrap();
    sheet.mark_saved();
    assert!(sheet.document().spice_commands().is_empty());
    assert!(matches!(
        schematic_file::validate_write(&sheet),
        Err(schematic_file::Error::NativeSpiceCommandsUnsupported)
    ));
}

#[test]
fn last_spice_lookup_uses_type_instead_of_text_or_selection() {
    let mut sheet = Sheet::default();
    let spice = place(&mut sheet);
    let plain = sheet.write(NoteKind::Text, Point::new(1, 1));
    sheet.document.notes[1].text = ".TRAN 1n 1u".into();
    sheet
        .edit_global_parameters(
            &[GlobalParameterRow::new("Supply", "12", true)],
            Vec::new(),
            ParameterTextAction::Place {
                at: Point::new(2, 2),
            },
            &[],
        )
        .unwrap();
    sheet.select(plain, false);
    assert_eq!(sheet.document().last_spice_command_text(), Some(spice));
    assert_eq!(
        sheet.edit_spice_commands(&rows("2n 3u"), Some(plain), SpiceTextAction::Accept),
        Err(SpiceTextError::InvalidAttachment)
    );
}

#[test]
fn native_macro_body_command_metadata_is_refused_before_output() {
    let mut sheet = Sheet::holding(
        schematic_file::read(&Path::new(env!("TIARA_EXAMPLES")).join("HIERDEMO.TSC")).unwrap(),
    );
    let host = sheet
        .document()
        .parts()
        .iter()
        .find(|part| sheet.document().macro_body(part.id).is_some())
        .unwrap()
        .id;
    sheet.select(host, false);
    assert!(sheet.enter_macro());
    sheet
        .edit_spice_commands(&rows("1n 1u"), None, SpiceTextAction::Accept)
        .unwrap();
    assert!(matches!(
        schematic_file::validate_write(&sheet),
        Err(schematic_file::Error::NativeSpiceCommandsUnsupported)
    ));
}

#[test]
fn spice_command_data_is_not_silently_dropped_from_simulation_preflight() {
    let mut sheet = Sheet::default();
    sheet
        .edit_spice_commands(&rows("1n 1u"), None, SpiceTextAction::Accept)
        .unwrap();
    let netlist = crate::spice_netlist::of(sheet.document(), "Stored commands");
    assert_eq!(
        netlist.wanting,
        [crate::spice_commands::PROCESSING_UNSUPPORTED]
    );
}
