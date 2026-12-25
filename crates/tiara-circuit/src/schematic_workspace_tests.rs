use super::{Saved, UNNAMED, Workspace};
use crate::schematic_document::Point;
use crate::schematic_file;
use std::path::PathBuf;

fn a_path(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("tiara-workspace-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    folder.join(format!("{name}.tsc"))
}

fn copy_native_example(path: &std::path::Path) {
    let source = std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join("analog/zero.tsc");
    std::fs::copy(source, path).unwrap();
}

fn drawn_on(workspace: &mut Workspace) {
    workspace
        .active_mut()
        .sheet_mut()
        .place("R", Point::new(4, 4));
}

#[test]
fn project_save_parent_edits_remain_dirty_in_an_unchanged_macro_scope() {
    let mut workspace = Workspace::default();
    let id = workspace
        .active_mut()
        .sheet_mut()
        .place("R", Point::new(0, 0));
    workspace.active_mut().sheet_mut().select(id, false);
    workspace.active_mut().sheet_mut().enter_macro();
    assert!(workspace.active().is_modified());
}

#[test]
fn project_save_undo_after_save_is_dirty_and_redo_to_checkpoint_is_clean() {
    let folder =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.temp/project-save-tests");
    let path = folder.join(format!("{}-checkpoint.tsc", std::process::id()));
    let mut workspace = Workspace::default();
    let id = workspace
        .active_mut()
        .sheet_mut()
        .place("R", Point::new(0, 0));
    workspace.active_mut().sheet_mut().set_value(id, "1k");
    workspace.save_as(&path).unwrap();
    workspace.active_mut().sheet_mut().set_value(id, "2k");
    workspace.save().unwrap();
    workspace.active_mut().sheet_mut().undo();
    assert!(workspace.active().is_modified());
    workspace.active_mut().sheet_mut().redo();
    assert!(!workspace.active().is_modified());
    std::fs::remove_file(path).unwrap();
}

#[test]
fn project_save_empty_inner_body_does_not_make_a_project_untouched() {
    let mut workspace = Workspace::default();
    let sheet = workspace.active_mut().sheet_mut();
    let id = sheet.place("U", Point::new(0, 0));
    sheet.set_macro_body(id, crate::schematic_document::Document::default());
    sheet.select(id, false);
    sheet.enter_macro();
    assert!(!workspace.active().is_untouched());
    assert!(workspace.active().is_modified());
}

#[test]
fn the_editor_starts_with_one_unnamed_sheet() {
    let workspace = Workspace::default();
    assert_eq!(workspace.count(), 1);
    assert_eq!(workspace.active().name(), UNNAMED);
    assert_eq!(workspace.active().path(), None);
    assert!(workspace.active().is_untouched());
}

#[test]
fn a_new_circuit_is_told_apart_from_the_one_before_it() {
    let mut workspace = Workspace::default();
    workspace.start_a_new_one();

    assert_eq!(workspace.count(), 2);
    assert_eq!(workspace.active_index(), 1);
    assert_eq!(workspace.names(), [UNNAMED, "Noname1"]);
}

#[test]
fn each_circuit_has_its_own_undo() {
    let mut workspace = Workspace::default();
    drawn_on(&mut workspace);
    workspace.start_a_new_one();

    // Nothing has been done on the new sheet, so there is nothing to undo.
    assert!(!workspace.active().sheet().can_undo());

    workspace.activate(0);
    assert!(workspace.active().sheet().can_undo());
}

#[test]
fn a_place_that_is_not_there_is_ignored() {
    let mut workspace = Workspace::default();
    workspace.activate(7);
    assert_eq!(workspace.active_index(), 0);
}

#[test]
fn saving_an_unnamed_circuit_asks_for_a_name_rather_than_guessing_one() {
    let mut workspace = Workspace::default();
    drawn_on(&mut workspace);
    assert_eq!(workspace.save().unwrap(), Saved::NeedsAName);
}

#[test]
fn saving_under_a_name_writes_a_native_circuit() {
    let path = a_path("named");
    let _ = std::fs::remove_file(&path);
    let mut workspace = Workspace::default();
    drawn_on(&mut workspace);

    workspace.save_as(&path).unwrap();
    assert_eq!(workspace.active().name(), "named");
    assert_eq!(workspace.active().path(), Some(path.as_path()));
    assert!(!workspace.active().is_modified());
    assert_eq!(schematic_file::read(&path).unwrap().parts().len(), 1);

    let _ = std::fs::remove_file(path);
}

#[test]
fn a_name_without_an_extension_is_given_the_circuit_one() {
    let folder = std::env::temp_dir().join(format!("tiara-workspace-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let typed = folder.join("no-extension");
    let _ = std::fs::remove_file(typed.with_extension("tsc"));

    let mut workspace = Workspace::default();
    drawn_on(&mut workspace);
    workspace.save_as(&typed).unwrap();
    assert!(typed.with_extension("tsc").exists());
    assert_eq!(
        workspace.active().path(),
        Some(typed.with_extension("tsc").as_path())
    );
    let _ = std::fs::remove_file(typed.with_extension("tsc"));
}

#[test]
fn saving_again_keeps_the_last_native_source() {
    let path = a_path("again");
    copy_native_example(&path);
    let before = std::fs::read(&path).unwrap();
    let mut workspace = Workspace::default();
    workspace.open(&path).unwrap();

    // Nothing has changed since, so there is nothing to write.
    assert_eq!(workspace.save().unwrap(), Saved::NothingToDo);

    workspace
        .active_mut()
        .sheet_mut()
        .place("C", Point::new(8, 4));
    assert_eq!(workspace.save().unwrap(), Saved::Written);
    let after = std::fs::read(&path).unwrap();
    assert_ne!(after, before);
    assert!(!workspace.active().is_modified());
    assert_eq!(workspace.save().unwrap(), Saved::NothingToDo);
    assert_eq!(std::fs::read(&path).unwrap(), after);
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
fn opening_a_circuit_takes_the_place_of_the_blank_sheet() {
    let path = a_path("opened");
    copy_native_example(&path);

    let mut workspace = Workspace::default();
    workspace.open(&path).unwrap();

    assert_eq!(workspace.count(), 1);
    assert_eq!(workspace.active().name(), "opened");
    assert!(!workspace.active().sheet().document().parts().is_empty());
    assert!(!workspace.active().is_modified());

    let _ = std::fs::remove_file(&path);
}

#[test]
fn opening_a_circuit_beside_one_being_worked_on_keeps_both() {
    let path = a_path("beside");
    copy_native_example(&path);

    let mut workspace = Workspace::default();
    drawn_on(&mut workspace);
    workspace.open(&path).unwrap();

    assert_eq!(workspace.count(), 2);
    assert_eq!(workspace.active_index(), 1);
    assert_eq!(workspace.active().name(), "beside");

    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_circuit_already_open_is_brought_forward_rather_than_opened_twice() {
    let path = a_path("twice");
    copy_native_example(&path);
    let mut workspace = Workspace::default();
    workspace.open(&path).unwrap();
    workspace.start_a_new_one();
    assert_eq!(workspace.active_index(), 1);

    workspace.open(&path).unwrap();
    assert_eq!(workspace.count(), 2);
    assert_eq!(workspace.active_index(), 0);

    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_circuit_that_cannot_be_read_disturbs_nothing() {
    let path = a_path("unreadable");
    std::fs::write(&path, "not a circuit at all").unwrap();

    let mut workspace = Workspace::default();
    drawn_on(&mut workspace);
    assert!(workspace.open(&path).is_err());

    assert_eq!(workspace.count(), 1);
    assert_eq!(workspace.active().name(), UNNAMED);
    assert_eq!(workspace.active().sheet().document().parts().len(), 1);

    let _ = std::fs::remove_file(&path);
}

#[test]
fn save_all_writes_named_native_circuits_and_lists_unnamed_ones() {
    let first = a_path("all-first");
    copy_native_example(&first);
    let before = std::fs::read(&first).unwrap();
    let mut workspace = Workspace::default();
    workspace.open(&first).unwrap();
    workspace
        .active_mut()
        .sheet_mut()
        .place("C", Point::new(8, 4));

    workspace.start_a_new_one();
    drawn_on(&mut workspace);

    assert_eq!(workspace.save_all().unwrap(), ["Noname1"]);
    assert_ne!(std::fs::read(&first).unwrap(), before);
    assert!(!workspace.all()[0].is_modified());

    let _ = std::fs::remove_file(&first);
}

#[test]
fn closing_the_last_circuit_leaves_a_fresh_sheet() {
    let mut workspace = Workspace::default();
    drawn_on(&mut workspace);
    workspace.close();

    assert_eq!(workspace.count(), 1);
    assert_eq!(workspace.active().name(), UNNAMED);
    assert!(workspace.active().is_untouched());
}

#[test]
fn closing_one_of_several_works_on_what_is_left() {
    let mut workspace = Workspace::default();
    workspace.start_a_new_one();
    workspace.start_a_new_one();
    assert_eq!(workspace.active_index(), 2);

    workspace.close();
    assert_eq!(workspace.count(), 2);
    assert_eq!(workspace.active_index(), 1);
    assert_eq!(workspace.active().name(), "Noname1");
}

#[test]
fn closing_all_of_them_leaves_one_fresh_sheet() {
    let mut workspace = Workspace::default();
    drawn_on(&mut workspace);
    workspace.start_a_new_one();
    drawn_on(&mut workspace);

    workspace.close_all();
    assert_eq!(workspace.count(), 1);
    assert!(workspace.active().is_untouched());
}

#[test]
fn whether_anything_is_unsaved_is_asked_of_all_of_them() {
    let mut workspace = Workspace::default();
    assert!(!workspace.any_modified());

    workspace.start_a_new_one();
    workspace.activate(0);
    drawn_on(&mut workspace);

    // The one drawn on is not the one being worked on, and it still counts.
    workspace.activate(1);
    assert!(!workspace.active().is_modified());
    assert!(workspace.any_modified());
}
