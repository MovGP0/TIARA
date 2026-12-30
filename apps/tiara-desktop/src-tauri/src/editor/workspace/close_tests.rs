use super::super::tests::TestFile;
use super::*;
use crate::Edit;
use tiara_circuit::schematic_document::Point;

fn draw(workspace: &mut Workspace, kind: &str) -> Result<(), String> {
    let x = i32::try_from(workspace.snapshot().parts.len()).map_err(|why| why.to_string())? * 12;
    workspace.active_mut().edit(Edit::Place {
        kind: kind.into(),
        at: Point::new(x, 0),
    })?;
    Ok(())
}

#[test]
fn close_cancel_and_stale_approval_keep_all_circuits() -> Result<(), String> {
    let mut workspace = Workspace::default();
    draw(&mut workspace, "R")?;
    let before = workspace.snapshot();
    let prepared = workspace.prepare_close();
    assert_eq!(prepared.saves.len(), 1);
    assert_eq!(
        workspace.finish_close(&prepared, false)?.document_id,
        before.document_id
    );
    draw(&mut workspace, "C")?;
    assert!(workspace.finish_close(&prepared, true).is_err());
    let after = workspace.snapshot();
    assert_eq!(after.documents.len(), 1);
    assert_eq!(after.parts.len(), 2);
    assert!(after.modified);
    Ok(())
}

#[test]
fn close_targets_the_captured_owner_and_keeps_another_active_tab() -> Result<(), String> {
    let mut workspace = Workspace::default();
    draw(&mut workspace, "R")?;
    let first = workspace.snapshot();
    let prepared = workspace.prepare_close();
    let second = workspace.new_document(false);
    draw(&mut workspace, "C")?;
    let after = workspace.finish_close(&prepared, true)?;
    assert_eq!(after.document_id, second.document_id);
    assert_eq!(after.parts[0].kind, "C");
    assert!(after.modified && after.can_undo);
    assert_eq!(after.documents.len(), 1);
    assert!(workspace.activate(&first.document_id).is_err());
    assert!(workspace.finish_close(&prepared, true).is_err());
    Ok(())
}

#[test]
fn close_after_save_keeps_the_file_and_resets_the_last_tab() -> Result<(), String> {
    let file = TestFile::new()?;
    let mut workspace = Workspace::default();
    draw(&mut workspace, "L")?;
    let old_id = workspace.snapshot().document_id;
    let prepared = workspace.prepare_close();
    workspace.finish_save(&prepared.saves[0], Some(&file.0))?;
    assert!(!workspace.snapshot().modified);
    let after = workspace.finish_close(&prepared, true)?;
    assert_ne!(after.document_id, old_id);
    assert_eq!(after.name, "Noname");
    assert_eq!(after.documents.len(), 1);
    assert!(after.parts.is_empty());
    assert!(!after.modified && !after.can_undo && !after.can_redo);
    assert_eq!(
        tiara_core::macro_file::read(&file.0)
            .map_err(|error| error.to_string())?
            .circuit
            .parts()[0]
            .kind,
        "L"
    );
    assert_eq!(workspace.new_document(false).name, "Noname1");
    Ok(())
}

#[test]
fn failed_or_cancelled_save_does_not_close_the_circuit() -> Result<(), String> {
    let file = TestFile::new()?;
    std::fs::write(&file.0, "Keep this file").map_err(|error| error.to_string())?;
    let mut workspace = Workspace::default();
    draw(&mut workspace, "V")?;
    let prepared = workspace.prepare_close();
    workspace.finish_save(&prepared.saves[0], None)?;
    workspace.finish_close(&prepared, false)?;
    assert!(
        workspace
            .finish_save(&prepared.saves[0], Some(&file.0.join("invalid.tsm")))
            .is_err()
    );
    let after = workspace.snapshot();
    assert!(after.modified);
    assert_eq!(after.parts[0].kind, "V");
    assert_eq!(after.documents.len(), 1);
    assert_eq!(
        std::fs::read_to_string(&file.0).map_err(|error| error.to_string())?,
        "Keep this file"
    );
    Ok(())
}

#[test]
fn clean_close_needs_no_save_and_selects_the_next_existing_circuit() -> Result<(), String> {
    let mut workspace = Workspace::default();
    let initial = workspace.snapshot();
    let next = workspace.new_document(false);
    workspace.activate(&initial.document_id)?;
    let prepared = workspace.prepare_close();
    assert!(prepared.saves.is_empty());
    assert_eq!(
        workspace.finish_close(&prepared, true)?.document_id,
        next.document_id
    );
    Ok(())
}

#[test]
fn close_all_cancel_keeps_all_tabs_after_an_earlier_save() -> Result<(), String> {
    let file = TestFile::new()?;
    let mut workspace = Workspace::default();
    draw(&mut workspace, "R")?;
    workspace.new_document(false);
    draw(&mut workspace, "C")?;
    let active = workspace.new_document(false);
    let prepared = workspace.prepare_close_all();
    assert_eq!(prepared.saves.len(), 2);
    workspace.finish_save(&prepared.saves[0], Some(&file.0))?;
    let cancelled = workspace.finish_close(&prepared, false)?;
    assert_eq!(cancelled.document_id, active.document_id);
    assert_eq!(cancelled.documents.len(), 3);
    assert!(!cancelled.documents[0].modified);
    assert!(cancelled.documents[1].modified);
    assert_eq!(
        tiara_core::macro_file::read(&file.0)
            .map_err(|error| error.to_string())?
            .circuit
            .parts()[0]
            .kind,
        "R"
    );
    Ok(())
}

#[test]
fn close_all_approval_removes_every_settled_tab_and_creates_one_fresh_sheet() -> Result<(), String>
{
    let file = TestFile::new()?;
    let mut workspace = Workspace::default();
    draw(&mut workspace, "V")?;
    workspace.new_document(false);
    draw(&mut workspace, "L")?;
    let before = workspace.snapshot();
    let prepared = workspace.prepare_close_all();
    workspace.finish_save(&prepared.saves[0], Some(&file.0))?;
    // The second document is explicitly discarded after the first is saved.
    workspace.validate_close(&prepared)?;
    let fresh = workspace.finish_close(&prepared, true)?;
    assert_eq!(fresh.documents.len(), 1);
    assert_eq!(fresh.name, "Noname");
    assert!(fresh.parts.is_empty());
    assert!(!fresh.modified && !fresh.can_undo && !fresh.can_redo);
    assert!(
        before
            .documents
            .iter()
            .all(|tab| tab.id != fresh.document_id)
    );
    assert!(workspace.active_mut().analysis_status().pages.is_empty());
    assert!(!workspace.active_mut().analysis_status().can_repeat);
    Ok(())
}

#[test]
fn close_all_refuses_changed_inactive_sources_and_new_or_removed_tabs() -> Result<(), String> {
    let mut workspace = Workspace::default();
    draw(&mut workspace, "R")?;
    let first = workspace.snapshot();
    workspace.new_document(false);
    let prepared = workspace.prepare_close_all();
    workspace.activate(&first.document_id)?;
    draw(&mut workspace, "C")?;
    assert!(workspace.finish_close(&prepared, true).is_err());
    assert_eq!(workspace.snapshot().documents.len(), 2);
    assert_eq!(workspace.snapshot().parts.len(), 2);
    let prepared = workspace.prepare_close_all();
    workspace.new_document(false);
    assert!(workspace.finish_close(&prepared, true).is_err());
    assert_eq!(workspace.snapshot().documents.len(), 3);
    let prepared = workspace.prepare_close_all();
    let single = workspace.prepare_close();
    workspace.finish_close(&single, true)?;
    assert!(workspace.finish_close(&prepared, true).is_err());
    assert_eq!(workspace.snapshot().documents.len(), 2);
    Ok(())
}
