use super::*;
use crate::{Edit, Editor};
use tiara_circuit::schematic_document::Point;
use tiara_core::macro_file;

type Checked<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn request(workspace: &mut Workspace, command: Command) -> Checked<Snapshot> {
    let before = workspace.snapshot();
    let token = before.exam_manager.as_ref().map(|view| view.token.as_str());
    Ok(workspace.exam_manager(&before.interactive_owner, token, command)?)
}

fn panel(snapshot: &Snapshot) -> Checked<&View> {
    Ok(snapshot.exam_manager.as_ref().ok_or("missing exam panel")?)
}

fn toggle(workspace: &mut Workspace) -> Checked<Snapshot> {
    request(workspace, Command::Panel(Navigation::Toggle))
}

#[test]
fn drafts_persist_all_versions_but_panel_and_selection_are_tab_local() -> Checked {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("exercise.tsm");
    let mut workspace = Workspace::default();
    let original = workspace.new_document(true);
    workspace.active_mut().save(&path)?;
    let opened = toggle(&mut workspace)?;
    assert!(!opened.modified);
    assert_eq!(opened.can_undo, original.can_undo);
    let version = request(&mut workspace, Command::Edit(Action::NewVersion))?;
    assert_eq!(panel(&version)?.version, 1);
    request(
        &mut workspace,
        Command::Edit(Action::SaveHint {
            index: None,
            insert: false,
            text: "Trace R1.".into(),
            penalty: 20,
        }),
    )?;
    let source = workspace.snapshot();
    let [capture] = workspace
        .autosave_schematics()
        .try_into()
        .map_err(|_: Vec<_>| "expected one autosave")?;
    let (from, bytes) = capture?;
    let recovered = workspace.recover_schematic(&from, &bytes)?;
    assert!(recovered.exam_manager.is_none());
    let restored = toggle(&mut workspace)?;
    assert_eq!(panel(&restored)?.version, 0);
    assert!(panel(&restored)?.content.hints.is_empty());
    let variant = request(
        &mut workspace,
        Command::Panel(Navigation::SelectVersion { version: 1 }),
    )?;
    assert_eq!(panel(&variant)?.content.hints[0].penalty, 20);
    assert!(
        workspace
            .exam_manager(
                &source.interactive_owner,
                Some(&panel(&source)?.token),
                Command::Edit(Action::DeleteVersion)
            )
            .is_err()
    );
    let back = workspace.activate(&source.document_id)?;
    assert_eq!(panel(&back)?.version, 1);
    assert!(toggle(&mut workspace)?.exam_manager.is_none());
    workspace.save_existing()?;
    assert!(!toggle(&mut workspace)?.modified);
    let mut editor = Editor::default();
    let reopened = editor.open(&path)?;
    assert!(!reopened.modified && reopened.exam_manager.is_none());
    let document = macro_file::read(&path)?.circuit;
    assert_eq!(
        document.exam().version(1).ok_or("no saved version")?.hints[0].text,
        "Trace R1."
    );
    assert!(workspace.active_mut().open(&path)?.exam_manager.is_none());
    Ok(())
}

#[test]
fn undo_and_component_edits_invalidate_old_rows_and_undoing_creation_falls_back_to_original()
-> Checked {
    let mut workspace = Workspace::default();
    let snapshot = workspace.new_document(true);
    let owner = &snapshot.interactive_owner;
    toggle(&mut workspace)?;
    let initial = request(&mut workspace, Command::Edit(Action::NewVersion))?;
    let selected = panel(&initial)?;
    let id = *selected.eligible.first().ok_or("no components")?;
    let changed = request(
        &mut workspace,
        Command::Edit(Action::SetFault {
            id,
            value: "12".into(),
        }),
    )?;
    let editor = workspace.active_mut();
    let undone = editor.edit(Edit::Undo {})?;
    assert_eq!(panel(&undone)?.version, 1);
    assert!(panel(&undone)?.content.faults.is_empty());
    assert!(
        workspace
            .exam_manager(
                owner,
                Some(&panel(&changed)?.token),
                Command::Edit(Action::RevertAll)
            )
            .is_err()
    );
    let undone = workspace.active_mut().edit(Edit::Undo {})?;
    assert_eq!(panel(&undone)?.version, 0);
    assert!(panel(&undone)?.versions.is_empty());
    let redone = workspace.active_mut().edit(Edit::Redo {})?;
    assert_eq!(panel(&redone)?.versions, [1]);
    workspace.active_mut().edit(Edit::Place {
        kind: "R".into(),
        at: Point::new(67, 3),
    })?;
    assert!(
        workspace
            .exam_manager(
                owner,
                Some(&panel(&redone)?.token),
                Command::Edit(Action::DeleteVersion)
            )
            .is_err()
    );
    Ok(())
}

#[test]
fn unsupported_sheets_and_stale_dialogs_cannot_modify_a_problem() -> Checked {
    let mut workspace = Workspace::default();
    workspace.new_document(true);
    let first = toggle(&mut workspace)?;
    let old_token = &panel(&first)?.token;
    let owner = &first.interactive_owner;
    let inside = workspace.active_mut().enter_macro_scope()?;
    assert!(inside.exam_manager.is_none());
    assert!(
        workspace
            .exam_manager(
                &inside.interactive_owner,
                None,
                Command::Panel(Navigation::Toggle)
            )
            .is_err_and(|why| why.contains("main sheet"))
    );
    workspace.active_mut().leave_macro_scope()?;
    toggle(&mut workspace)?;
    let fresh = toggle(&mut workspace)?;
    assert_ne!(*old_token, panel(&fresh)?.token);
    assert!(
        workspace
            .exam_manager(owner, Some(old_token), Command::Edit(Action::NewVersion))
            .is_err()
    );
    let unsupported = workspace
        .open(&std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join("analog/divider.tsc"))?;
    assert!(unsupported.exam_manager.is_none());
    assert!(
        workspace
            .exam_manager(
                &unsupported.interactive_owner,
                None,
                Command::Panel(Navigation::Toggle)
            )
            .is_err_and(|why| why.contains(".tsm"))
    );
    assert!(!workspace.snapshot().modified);
    Ok(())
}
