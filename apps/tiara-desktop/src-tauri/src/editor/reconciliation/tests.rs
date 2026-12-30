use super::*;
use crate::{Edit, Editor};
use tiara_circuit::schematic_document::{Point, Sheet, block::BlockSymbol};
use tiara_circuit::symbol_library::SymbolLibrary;

type Checked = Result<(), Box<dyn std::error::Error>>;

pub fn draft(first: &str, second: &str, path: &Path) -> Checked {
    let mut sheet = Sheet::default();
    for (name, value, x) in [("Input", first, 3), ("Output", second, 45)] {
        let body = BlockSymbol::body(name, ["", "Out", "", "In"])?;
        let pins = SymbolLibrary::at(None)
            .drawing_of(&body.macro_interface().ok_or("missing interface")?.symbol())
            .ok_or("no symbol")?
            .pins;
        let mut inner = Sheet::holding(body);
        let resistor = inner.place("R", Point::new(4, 3));
        inner.set_value(resistor, value);
        sheet.place_macro(inner.project_document(), pins, Point::new(x, 0))?;
    }
    macro_file::write(
        path,
        &macro_file::Macro {
            circuit: sheet.project_document(),
            ..macro_file::Macro::default()
        },
    )?;
    Ok(())
}

fn values(editor: &Editor) -> Vec<&str> {
    let sheet = editor.sheet.document();
    sheet
        .parts()
        .iter()
        .filter_map(|part| {
            sheet
                .macro_body(part.id)?
                .parts()
                .iter()
                .find(|child| child.kind == "R")
                .map(|child| child.value.as_str())
        })
        .collect()
}

#[test]
fn stages_across_files_then_accepts_exact_reviewed_blocks_in_one_undo() -> Checked {
    let directory = tempfile::tempdir()?;
    let target = directory.path().join("current.tsm");
    let source = directory.path().join("source.tsm");
    let another = directory.path().join("another.tsm");
    draft("1k", "2k", &target)?;
    draft("3k", "4k", &source)?;
    draft("5k", "6k", &another)?;
    let mut workspace = Workspace::default();
    let before = workspace.open(&target)?;
    let original = std::fs::read(&target)?;
    let started = workspace.begin_reconciliation(&before.interactive_owner)?;
    assert_eq!(started.current.len(), 2);
    assert!(started.selected.is_empty());
    assert!(
        workspace
            .stage_reconciliation(&started.token, &[1])
            .is_err()
    );
    let first = workspace.pick_reconciliation(&started.token, Selected::read(&source)?)?;
    assert!(workspace.commit_reconciliation(&started.token).is_err());
    assert!(
        workspace
            .stage_reconciliation(&first.token, &[first.selected[0].id, u32::MAX])
            .is_err()
    );
    let staged = workspace.stage_reconciliation(&first.token, &[first.selected[0].id])?;
    assert_eq!(staged.changed, [before.parts[0].id.number()]);
    assert!(staged.selected[0].reason.is_some());
    let next = workspace.pick_reconciliation(&staged.token, Selected::read(&another)?)?;
    assert!(
        workspace
            .stage_reconciliation(&staged.token, &[first.selected[1].id])
            .is_err()
    );
    // Picking is a read of one snapshot. Neither copy nor acceptance may
    // silently substitute the contents of a newer file at the same path.
    std::fs::copy(&source, &another)?;
    let both = workspace.stage_reconciliation(&next.token, &[next.selected[1].id])?;
    assert_eq!(both.changed.len(), 2);
    assert!(!workspace.snapshot().modified);
    assert_eq!(values(workspace.active()), ["1k", "2k"]);
    workspace.discard_reconciliation(&next.token);
    workspace.active_mut().digital_repeat = Some(crate::editor::DigitalRepeat::Interactive);
    let after = workspace.commit_reconciliation(&both.token)?;
    assert!(workspace.active().digital_repeat.is_none());
    assert!(workspace.commit_reconciliation(&both.token).is_err());
    assert!(after.modified && after.can_undo);
    assert_eq!(after.document_id, before.document_id);
    assert_eq!(after.parts, before.parts);
    assert_eq!(std::fs::read(&target)?, original);
    assert_eq!(values(workspace.active()), ["3k", "6k"]);
    let editor = workspace.active_mut();
    assert!(!editor.edit(Edit::Undo {})?.modified);
    assert_eq!(values(editor), ["1k", "2k"]);
    editor.edit(Edit::Redo {})?;
    editor.save(&target)?;
    let mut fresh = Editor::default();
    fresh.open(&target)?;
    assert_eq!(values(&fresh), ["3k", "6k"]);
    Ok(())
}

#[test]
fn cancellation_replacement_tab_switch_scope_change_and_intervening_edit_are_safe() -> Checked {
    let directory = tempfile::tempdir()?;
    let source = directory.path().join("old.tsm");
    let target = directory.path().join("target.tsm");
    draft("1k", "2k", &source)?;
    draft("3k", "4k", &target)?;
    let mut workspace = Workspace::default();
    let sheet = workspace.open(&target)?;
    let owner = &sheet.interactive_owner;
    assert!(workspace.begin_reconciliation("wrong owner").is_err());
    let start = workspace.begin_reconciliation(owner)?;
    let picked = workspace.pick_reconciliation(&start.token, Selected::read(&source)?)?;
    let staged = workspace.stage_reconciliation(&picked.token, &[picked.selected[0].id])?;
    workspace.discard_reconciliation(&staged.token);
    assert!(workspace.commit_reconciliation(&staged.token).is_err());
    let replaced = workspace.begin_reconciliation(owner)?;
    let review = workspace.begin_reconciliation(owner)?;
    assert!(
        workspace
            .pick_reconciliation(&replaced.token, Selected::read(&source)?)
            .is_err()
    );
    workspace.new_document(false);
    assert!(workspace.commit_reconciliation(&review.token).is_err());
    workspace.activate(&sheet.document_id)?;
    let editor = workspace.active_mut();
    editor.edit(Edit::Select {
        id: Some(sheet.parts[0].id.number()),
    })?;
    editor.enter_macro_scope()?;
    assert!(
        workspace
            .pick_reconciliation(&review.token, Selected::read(&source)?)
            .is_err()
    );
    workspace.active_mut().leave_macro_scope()?;
    let review = workspace.begin_reconciliation(owner)?;
    let picked = workspace.pick_reconciliation(&review.token, Selected::read(&source)?)?;
    let untouched = workspace.commit_reconciliation(&picked.token)?;
    assert!(!untouched.modified && !untouched.can_undo);
    let review = workspace.begin_reconciliation(owner)?;
    let picked = workspace.pick_reconciliation(&review.token, Selected::read(&source)?)?;
    let staged = workspace.stage_reconciliation(&picked.token, &[picked.selected[1].id])?;
    workspace.active_mut().sheet.place("C", Point::new(93, 8));
    assert!(workspace.commit_reconciliation(&staged.token).is_err());
    assert_eq!(workspace.snapshot().parts.len(), 3);
    assert_eq!(values(workspace.active()), ["3k", "4k"]);
    Ok(())
}

#[test]
fn unsupported_comparisons_leave_the_working_copy_intact() -> Checked {
    let mut workspace = Workspace::default();
    let owner = workspace.active().interactive_owner();
    let review = workspace.begin_reconciliation(&owner)?;
    assert!(Selected::read(Path::new("source.tsc")).is_err_and(|e| e.contains(".tsm")));
    let directory = tempfile::tempdir()?;
    let source = directory.path().join("broken.tsm");
    std::fs::write(&source, b"not a TIARA draft")?;
    assert!(Selected::read(&source).is_err_and(|e| e.contains("broken.tsm")));
    assert!(!workspace.commit_reconciliation(&review.token)?.modified);
    assert!(
        Selected::read_with(&source, Some(SymbolLibrary::default()))
            .is_err_and(|e| e.contains(".tsc"))
    );
    Ok(())
}

#[test]
fn native_macro_reconciliation_is_reviewed_undoable_and_saved() -> Checked {
    let directory = tempfile::tempdir()?;
    let target = directory.path().join("target.tsc");
    let fixtures = Path::new(env!("TIARA_TEST_FIXTURES")).join("digital");
    std::fs::copy(fixtures.join("native-half-adder.tsc"), &target)?;
    let source = fixtures.join("native-half-adder-revised.tsc");
    let mut workspace = Workspace::default();
    let before = workspace.open(&target)?;
    let review = workspace.begin_reconciliation(&before.interactive_owner)?;
    let library = workspace.reconciliation_library(&review.token)?;
    let picked =
        workspace.pick_reconciliation(&review.token, Selected::read_with(&source, library)?)?;
    let [row] = picked.selected.as_slice() else {
        return Err("missing native block".into());
    };
    assert!(row.recommended);
    let staged = workspace.stage_reconciliation(&picked.token, &[row.id])?;
    assert_eq!(staged.changed, [review.current[0].id]);
    assert!(!workspace.snapshot().modified);
    let after = workspace.commit_reconciliation(&staged.token)?;
    assert!(after.modified && after.can_undo);
    assert_eq!(after.parts, before.parts);
    let editor = workspace.active_mut();
    assert!(!editor.edit(Edit::Undo {})?.modified);
    editor.edit(Edit::Redo {})?;
    editor.save(&target)?;
    let reopened = schematic_file::read(&target)?;
    let host = reopened
        .parts()
        .iter()
        .find(|p| p.label == "HA")
        .ok_or("host")?;
    let body = reopened.macro_body(host.id).ok_or("body")?;
    assert!(body.parts().iter().any(|p| p.label == "Sum2"));
    assert_eq!(blocks::current(&reopened)[0].modified_ms, row.modified_ms);
    Ok(())
}
