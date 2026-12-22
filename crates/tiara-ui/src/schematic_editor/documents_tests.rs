use super::{Answer, dialog_answer, examples_folder};
use crate::schematic_editor::{Message, SchematicEditor};
use rfd::MessageDialogResult;
use std::path::{Path, PathBuf};
use tiara_core::schematic_document::Point;
use tiara_core::schematic_file;
use tiara_core::schematic_workspace::UNNAMED as UNNAMED_DOCUMENT;

fn a_path(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("tiara-editor-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    folder.join(format!("{name}.tsc"))
}

#[test]
fn dialog_results_map_to_document_answers() {
    assert_eq!(dialog_answer(&MessageDialogResult::Yes), Answer::Save);
    assert_eq!(dialog_answer(&MessageDialogResult::No), Answer::Discard);
    assert_eq!(dialog_answer(&MessageDialogResult::Cancel), Answer::Cancel);
}

/// An editor with one part on its sheet, which makes it modified.
fn drawn_on() -> SchematicEditor {
    let mut editor = SchematicEditor::default();
    editor.sheet_mut().place("R", Point::new(4, 4));
    editor
}

/// An editor with a native example open under the requested test name.
fn opened_at(path: &Path) -> SchematicEditor {
    let source = Path::new(env!("TIARA_EXAMPLES")).join("4011 Oscillator.TSC");
    std::fs::copy(source, path).unwrap();
    let mut editor = SchematicEditor::default();
    editor.open_from(Some(path));
    assert_eq!(editor.said(), None);
    editor
}

#[test]
fn a_new_circuit_opens_beside_the_one_being_worked_on() {
    let mut editor = drawn_on();
    editor.update(Message::MenuCommand("mnNew"));

    assert_eq!(editor.workspace.count(), 2);
    assert!(editor.sheet().document().is_empty());
    assert_eq!(editor.document_name(), "Noname1");

    // The first is still there, with what was drawn on it.
    editor.update(Message::SelectDocument(0));
    assert_eq!(editor.sheet().document().parts().len(), 1);
    assert_eq!(editor.document_name(), UNNAMED_DOCUMENT);
}

#[test]
fn the_title_follows_the_circuit_being_worked_on() {
    let path = a_path("titled");
    let _ = std::fs::remove_file(&path);
    let mut editor = opened_at(&path);

    assert_eq!(editor.window_title(), "titled - Schematic Editor");
    assert!(editor.state().has_file);

    editor.update(Message::MenuCommand("mnNew"));
    assert_eq!(editor.window_title(), "Noname1 - Schematic Editor");
    assert!(!editor.state().has_file);

    let _ = std::fs::remove_file(&path);
}

#[test]
fn opening_a_native_circuit_brings_it_into_the_editor() {
    let path = a_path("round-trip");
    let _ = std::fs::remove_file(&path);
    let source = Path::new(env!("TIARA_EXAMPLES")).join("4011 Oscillator.TSC");
    std::fs::copy(source, &path).unwrap();

    let mut editor = SchematicEditor::default();
    editor.open_from(Some(&path));

    assert!(!editor.sheet().document().parts().is_empty());
    assert_eq!(editor.document_name(), "round-trip");
    assert!(!editor.state().is_modified);
    assert_eq!(editor.said(), None);

    let _ = std::fs::remove_file(&path);
}

#[test]
fn compressed_and_uncompressed_examples_reach_the_editor() {
    let examples = Path::new(env!("TIARA_EXAMPLES")).to_path_buf();
    for relative in ["4011 Oscillator.TSC", "ACPOWER.TSC"] {
        let path = examples.join(relative);
        let mut editor = SchematicEditor::default();
        editor.open_from(Some(&path));

        assert_eq!(editor.said(), None, "{} did not open", path.display());
        assert!(
            !editor.sheet().document().parts().is_empty(),
            "{} produced no parts",
            path.display()
        );
        assert!(
            !editor.state().is_modified,
            "{} was marked as edited",
            path.display()
        );
    }
}

#[test]
fn a_cancelled_dialog_changes_nothing() {
    let mut editor = drawn_on();
    editor.open_from(None);
    assert!(!editor.save_to(None));

    assert_eq!(editor.workspace.count(), 1);
    assert_eq!(editor.sheet().document().parts().len(), 1);
    assert!(editor.state().is_modified);
    assert_eq!(editor.said(), None);
}

#[test]
fn a_circuit_that_cannot_be_read_is_said_so_in_the_status_bar() {
    let path = a_path("unreadable");
    std::fs::write(&path, "bytes from somewhere else").unwrap();

    let mut editor = drawn_on();
    editor.open_from(Some(&path));

    let trouble = editor.said().expect("it should say what went wrong");
    assert!(trouble.contains("unreadable"));
    assert_eq!(editor.workspace.count(), 1);
    assert_eq!(editor.sheet().document().parts().len(), 1);

    // Reading one that works clears it again.
    let good = a_path("readable");
    let _ = std::fs::remove_file(&good);
    let source = Path::new(env!("TIARA_EXAMPLES")).join("4011 Oscillator.TSC");
    std::fs::copy(source, &good).unwrap();
    editor.open_from(Some(&good));
    assert_eq!(editor.said(), None);

    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(&good);
}

#[test]
fn saving_again_updates_the_native_source() {
    let path = a_path("again");
    let _ = std::fs::remove_file(&path);
    let mut editor = opened_at(&path);
    let before = std::fs::read(&path).unwrap();
    assert!(!editor.state().is_modified);

    editor.sheet_mut().place("C", Point::new(8, 4));
    editor.update(Message::MenuCommand("Save"));

    assert!(!editor.state().is_modified);
    assert_eq!(editor.said(), None);
    assert_ne!(std::fs::read(&path).unwrap(), before);
    assert!(
        schematic_file::read(&path)
            .unwrap()
            .parts()
            .iter()
            .any(|part| part.kind == "C" && part.at == Point::new(8, 4))
    );

    let _ = std::fs::remove_file(&path);
}

#[test]
fn closing_a_circuit_that_has_nothing_to_save_asks_nothing() {
    let path = a_path("closing");
    let _ = std::fs::remove_file(&path);
    let mut editor = opened_at(&path);
    editor.update(Message::MenuCommand("mnNew"));
    assert_eq!(editor.workspace.count(), 2);

    // Nothing has been drawn on the new one, so there is nothing to ask
    // about and no dialog is raised.
    editor.update(Message::MenuCommand("mnClose"));
    assert_eq!(editor.workspace.count(), 1);
    assert_eq!(editor.document_name(), "closing");

    let _ = std::fs::remove_file(&path);
}

#[test]
fn cancelling_the_question_about_unsaved_work_closes_nothing() {
    let mut editor = drawn_on();
    editor.update(Message::MenuCommand("mnNew"));
    editor.close_answering(Answer::Cancel);

    assert_eq!(editor.workspace.count(), 2);
}

#[test]
fn throwing_away_unsaved_work_closes_it() {
    let mut editor = drawn_on();
    editor.update(Message::MenuCommand("mnNew"));
    editor.close_answering(Answer::Discard);

    assert_eq!(editor.workspace.count(), 1);
    assert_eq!(editor.sheet().document().parts().len(), 1);
}

#[test]
fn closing_the_last_circuit_leaves_a_fresh_sheet() {
    let mut editor = SchematicEditor::default();
    editor.update(Message::MenuCommand("mnClose"));

    assert_eq!(editor.workspace.count(), 1);
    assert!(editor.sheet().document().is_empty());
    assert_eq!(editor.document_name(), UNNAMED_DOCUMENT);
}

#[test]
fn closing_everything_leaves_a_fresh_sheet() {
    let path = a_path("close-all");
    let _ = std::fs::remove_file(&path);
    let mut editor = opened_at(&path);
    editor.update(Message::MenuCommand("mnNew"));

    editor.update(Message::MenuCommand("mnCloseAll"));
    assert_eq!(editor.workspace.count(), 1);
    assert_eq!(editor.document_name(), UNNAMED_DOCUMENT);

    let _ = std::fs::remove_file(&path);
}

#[test]
fn save_all_updates_a_native_source() {
    let first = a_path("all-first");
    let _ = std::fs::remove_file(&first);
    let mut editor = opened_at(&first);
    let before = std::fs::read(&first).unwrap();

    editor.sheet_mut().place("L", Point::new(12, 4));
    editor.update(Message::MenuCommand("mnSaveAll"));

    assert_eq!(editor.workspace.active_index(), 0);
    assert!(!editor.workspace.any_modified());
    assert_eq!(editor.said(), None);
    assert_ne!(std::fs::read(&first).unwrap(), before);
    assert!(
        schematic_file::read(&first)
            .unwrap()
            .parts()
            .iter()
            .any(|part| part.kind == "L" && part.at == Point::new(12, 4))
    );

    let _ = std::fs::remove_file(&first);
}

#[test]
fn leaving_is_settled_by_the_editor_and_done_by_the_shell() {
    let mut editor = SchematicEditor::default();
    assert!(!editor.is_closing());

    // Nothing has been drawn, so there is nothing to ask about.
    editor.update(Message::MenuCommand("mnExit"));
    assert!(editor.is_closing());
}

#[test]
fn the_examples_folder_is_only_offered_where_there_is_one() {
    // The test runner shares one environment, so this reads whatever is
    // set rather than setting it: either it names a folder that is there,
    // or there is nothing to offer and the picker starts where it likes.
    if let Some(folder) = examples_folder() {
        assert!(folder.is_dir());
    }
}

#[test]
fn a_circuit_from_somewhere_else_opens_beside_what_is_already_open() {
    let mut editor = drawn_on();
    let mut brought = tiara_core::schematic_document::Sheet::default();
    brought.place("R", Point::new(4, 4));
    brought.place("C", Point::new(8, 4));

    editor.open_imported(brought.document().clone());

    assert_eq!(editor.workspace.count(), 2);
    assert_eq!(editor.sheet().document().parts().len(), 2);
    // The one that was being worked on is untouched.
    editor.update(Message::SelectDocument(0));
    assert_eq!(editor.sheet().document().parts().len(), 1);
}

#[test]
fn a_macro_is_written_out_with_the_circuit_inside_it() {
    let folder = std::env::temp_dir().join(format!("tiara-macro-out-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let path = folder.join("divider.tsm");

    let mut editor = drawn_on();
    editor.sheet_mut().select_all();
    editor.update(Message::MenuCommand("mnOpenMacro"));
    assert!(editor.sheet().inside_macro(), "it should be inside a macro");

    assert!(editor.export_macro_to(Some(&path)));

    let read_back = tiara_core::macro_file::read(&path).unwrap();
    assert_eq!(read_back.circuit.parts().len(), 1);
    assert_eq!(read_back.name, editor.document_name());

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn project_save_keeps_outer_content_while_macro_export_stays_scoped() {
    let folder =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.temp/project-save-host");
    let project = folder.join(format!("{}-project.tsc", std::process::id()));
    let exported = folder.join(format!("{}-body.tsm", std::process::id()));
    let mut editor = SchematicEditor::default();
    let resistor = editor.sheet_mut().place("R", Point::new(0, 0));
    editor.sheet_mut().place("C", Point::new(10, 10));
    editor.sheet_mut().select(resistor, false);
    editor.update(Message::MenuCommand("mnOpenMacro"));
    assert!(
        editor.state().is_modified,
        "unsaved parent content must enable Save and close prompts"
    );
    editor.sheet_mut().set_value(resistor, "3k");
    assert!(editor.save_to(Some(&project)));
    assert!(!editor.state().is_modified);
    assert_eq!(
        tiara_core::schematic_file::read(&project)
            .unwrap()
            .parts()
            .len(),
        2
    );
    assert!(editor.export_macro_to(Some(&exported)));
    assert_eq!(
        tiara_core::macro_file::read(&exported)
            .unwrap()
            .circuit
            .parts()
            .len(),
        1
    );
    assert!(!editor.state().is_modified);
    assert!(editor.sheet().inside_macro());
    editor.update(Message::MenuCommand("mnCloseMacro"));
    assert!(!editor.state().is_modified);
    editor.update(Message::MenuCommand("mnUndo"));
    assert!(editor.state().is_modified);
    editor.update(Message::MenuCommand("mnRedo"));
    assert!(!editor.state().is_modified);
    std::fs::remove_file(project).unwrap();
    std::fs::remove_file(exported).unwrap();
    let _ = std::fs::remove_dir(folder);
}

#[test]
fn a_cancelled_export_writes_nothing() {
    let mut editor = drawn_on();
    assert!(!editor.export_macro_to(None));
    assert_eq!(editor.said(), None);
}

#[test]
fn a_macro_written_where_it_cannot_go_says_so() {
    let mut editor = drawn_on();
    // A name no filesystem will take.
    let refused = editor.export_macro_to(Some(std::path::Path::new("")));
    assert!(!refused);
    assert!(editor.said().is_some());
}

#[test]
fn a_board_that_renamed_a_part_renames_it_here() {
    let folder = std::env::temp_dir().join(format!("tiara-ban-in-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("divider.ban");
    std::fs::write(
        &path,
        "[Circuit]
Name=Divider
[Components]
R1=
[R1]
Reference=R7
",
    )
    .unwrap();

    let mut editor = drawn_on();
    assert_eq!(editor.sheet().document().parts()[0].label, "R1");

    editor.back_annotate_from(Some(&path));
    assert_eq!(editor.sheet().document().parts()[0].label, "R7");
    assert!(
        editor
            .said()
            .is_some_and(|said| said.starts_with("1 renamed"))
    );

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn what_the_sheet_cannot_hold_yet_is_counted_rather_than_dropped() {
    let folder = std::env::temp_dir().join(format!("tiara-ban-wait-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("divider.ban");
    std::fs::write(
        &path,
        "[Circuit]
Name=Divider
[Components]
R1=
Q9=
         [R1]
Package=R0805
[Q9]
Reference=Q1
",
    )
    .unwrap();

    let mut editor = drawn_on();
    editor.back_annotate_from(Some(&path));

    let said = editor.said().expect("it should say what came of it");
    assert!(said.starts_with("0 renamed"), "{said}");
    assert!(said.contains("1 not on this sheet"), "{said}");
    assert!(said.contains("cannot hold yet"), "{said}");

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_file_that_is_not_a_back_annotation_says_so_and_changes_nothing() {
    let folder = std::env::temp_dir().join(format!("tiara-ban-bad-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("other.ban");
    std::fs::write(&path, "something else entirely").unwrap();

    let mut editor = drawn_on();
    editor.back_annotate_from(Some(&path));

    assert_eq!(editor.sheet().document().parts()[0].label, "R1");
    assert!(editor.said().is_some());

    // And a cancelled dialog says nothing at all.
    let mut cancelled = drawn_on();
    cancelled.back_annotate_from(None);
    assert_eq!(cancelled.said(), None);

    let _ = std::fs::remove_dir_all(&folder);
}
