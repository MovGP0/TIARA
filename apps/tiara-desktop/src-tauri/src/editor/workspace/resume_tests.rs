use super::super::Workspace;
use super::SavedWorkspace;
use crate::{EditorPreferences, SchematicEditorOptions};

fn resume(prefs: &mut EditorPreferences, enabled: Option<bool>) -> Result<(), String> {
    prefs.set_schematic_options(SchematicEditorOptions {
        resume_workspace: enabled,
        ..prefs.schematic_options()
    })
}

#[test]
fn resume_workspace_keeps_saved_circuits_and_active_owner_across_unnamed_tabs() -> Result<(), String>
{
    let dir = tempfile::tempdir().map_err(|why| why.to_string())?;
    let settings = dir.path().join("settings.json");
    let draft = dir.path().join("Réseau.tsm");
    let native = dir.path().join("divider.tsc");
    let mut prefs = EditorPreferences::read(&settings);
    let mut ws = Workspace::default();
    ws.new_document(true);
    let data = ws.finish_save(&ws.prepare_save(), Some(&draft))?;
    ws.new_document(false);
    ws.new_native_document(None)?;
    ws.finish_save(&ws.prepare_save(), Some(&native))?;
    ws.activate(&data.document_id)?;
    prefs.remember_workspace(&ws)?;
    assert!(!settings.exists());
    resume(&mut prefs, Some(true))?;
    prefs.remember_workspace(&ws)?;
    resume(&mut prefs, None)?;
    let mut prefs = EditorPreferences::read(&settings);
    let mut next = Workspace::default();
    prefs.restore_workspace(&mut next);
    let snapshot = next.initial_snapshot();
    assert_eq!(snapshot.documents.len(), 2);
    assert_eq!(snapshot.name, "Réseau.tsm");
    assert_eq!(snapshot.documents[1].name, "divider.tsc");
    assert_eq!(snapshot.parts.len(), data.parts.len());
    assert!(snapshot.documents.iter().all(|tab| !tab.modified));
    let native_id = &snapshot.documents[1].id;
    next.activate(native_id)?;
    prefs.remember_workspace(&next)?;
    let mut latest = Workspace::default();
    EditorPreferences::read(&settings).restore_workspace(&mut latest);
    assert_eq!(latest.initial_snapshot().name, "divider.tsc");
    resume(&mut prefs, Some(false))?;
    let mut fresh = Workspace::default();
    let mut prefs = EditorPreferences::read(&settings);
    prefs.restore_workspace(&mut fresh);
    assert_eq!(fresh.initial_snapshot().name, "Noname");
    resume(&mut prefs, Some(true))?;
    prefs.restore_workspace(&mut fresh);
    assert!(fresh.saved_circuits().is_none());
    Ok(())
}

#[test]
fn resume_workspace_skips_missing_and_invalid_files_without_shifting_the_active_tab()
-> Result<(), String> {
    let dir = tempfile::tempdir().map_err(|why| why.to_string())?;
    let good = dir.path().join("first.tsm");
    let second = dir.path().join("second.tsm");
    let bad = dir.path().join("broken.tsm");
    let missing = dir.path().join("gone.tsc");
    std::fs::write(&bad, b"not a circuit").map_err(|why| why.to_string())?;
    let mut ws = Workspace::default();
    ws.active_mut().save(&good)?;
    ws.active_mut().save(&second)?;
    let saved = SavedWorkspace {
        files: vec![missing.clone(), good.clone(), bad.clone(), second, good],
        active: Some(3),
    };
    let mut next = Workspace::default();
    next.restore_circuits(&saved);
    let view = next.initial_snapshot();
    assert_eq!(view.documents.len(), 2);
    assert_eq!(view.name, "second.tsm");
    let notice = view.notices.join(" ");
    assert!(notice.contains("gone.tsc") && notice.contains("broken.tsm"));
    assert!(
        !next
            .initial_snapshot()
            .notices
            .join(" ")
            .contains("gone.tsc")
    );
    let mut fallback = Workspace::default();
    fallback.restore_circuits(&SavedWorkspace {
        active: Some(0),
        ..saved
    });
    assert_eq!(fallback.snapshot().name, "first.tsm");
    let mut empty = Workspace::default();
    empty.restore_circuits(&SavedWorkspace {
        active: Some(1),
        files: vec![bad, missing],
    });
    assert_eq!(empty.snapshot().name, "Noname");
    Ok(())
}

#[test]
fn resume_workspace_uses_the_last_saved_bytes_and_forgets_closed_tabs() -> Result<(), String> {
    let dir = tempfile::tempdir().map_err(|why| why.to_string())?;
    let settings = dir.path().join("settings.json");
    let file = dir.path().join("saved.tsm");
    let mut prefs = EditorPreferences::read(&settings);
    resume(&mut prefs, Some(true))?;
    let mut ws = Workspace::default();
    ws.active_mut().save(&file)?;
    ws.active_mut().edit(crate::Edit::Place {
        kind: "R".into(),
        at: tiara_circuit::schematic_document::Point::new(1, 1),
    })?;
    assert!(ws.snapshot().modified);
    prefs.remember_workspace(&ws)?;
    let mut next = Workspace::default();
    prefs.restore_workspace(&mut next);
    assert!(next.snapshot().parts.is_empty());
    assert_eq!(next.snapshot().name, "saved.tsm");
    next.finish_close(&next.prepare_close_all(), true)?;
    prefs.remember_workspace(&next)?;
    let mut fresh = Workspace::default();
    EditorPreferences::read(&settings).restore_workspace(&mut fresh);
    assert!(fresh.saved_circuits().is_none());
    Ok(())
}
