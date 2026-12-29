use super::*;
use crate::editor::exam_manager::{Command as PanelCommand, Navigation};
use std::fs;

type Checked<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn source() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/training")
}

fn open(workspace: &mut Workspace) -> Checked<(String, String)> {
    let owner = workspace.new_document(true).interactive_owner;
    let action = Command::Control(Control::Open);
    assert!(workspace.lesson_folder(&owner, None, &action).is_err());
    workspace.exam_manager(&owner, None, PanelCommand::Panel(Navigation::Toggle))?;
    workspace.lesson_folder(&owner, None, &action)?;
    let author = workspace
        .finish_lesson_action(&owner, None, Prepared::Immediate(action))?
        .ok_or("no author")?;
    Ok((owner, author.token))
}

#[test]
fn a_delayed_file_picker_cannot_attach_to_a_different_tab_or_overwrite_a_reset() -> Checked {
    let mut workspace = Workspace::default();
    let (owner, token) = open(&mut workspace)?;
    let id = workspace.snapshot().document_id;
    let path = source().join("Divider.tiara-exam");
    let prepared = files::load(&path)?;
    workspace.new_document(false);
    assert!(
        workspace
            .finish_lesson_action(&owner, Some(&token), prepared)
            .is_err()
    );
    workspace.activate(&id)?;
    let stale = files::load(&path)?;
    workspace.finish_lesson_action(
        &owner,
        Some(&token),
        Prepared::Immediate(Command::Control(Control::Reset)),
    )?;
    assert!(
        workspace
            .finish_lesson_action(&owner, Some(&token), stale)
            .is_err()
    );
    assert!(
        workspace
            .active()
            .lesson
            .as_ref()
            .is_some_and(|room| room.folder.is_none())
    );
    Ok(())
}

#[test]
fn saving_to_a_parent_rebases_links_and_invalid_writes_are_atomic() -> Checked {
    let directory = tempfile::tempdir()?;
    let folder = directory.path().join("circuits");
    fs::create_dir(&folder)?;
    let circuit = folder.join("Divider.tsm");
    fs::copy(source().join("Divider.tsm"), &circuit)?;
    let mut workspace = Workspace::default();
    let (owner, token) = open(&mut workspace)?;
    let picked = workspace
        .finish_lesson_action(&owner, Some(&token), files::pick(None, &circuit)?)?
        .ok_or("no reply")?;
    let Stage::Author {
        picked: Some(link), ..
    } = picked.stage
    else {
        return Err("no link".into());
    };
    assert_eq!(link.versions, [0, 1]);
    assert_eq!(link.file, "Divider.tsm");
    let set = TaskSet::decode(&fs::read(source().join("Divider.tiara-exam"))?)?;
    let path = directory.path().join("set.tiara-exam");
    let prepared = files::save(set.clone(), &folder, &path)?;
    assert!(!path.exists());
    let saved = workspace
        .finish_lesson_action(&owner, Some(&picked.token), prepared)?
        .ok_or("no reply")?;
    let bytes = fs::read(&path)?;
    let decoded = TaskSet::decode(&bytes)?;
    assert!(
        decoded
            .tasks
            .iter()
            .all(|task| task.file == "circuits/Divider.tsm")
    );
    assert_eq!(decoded.load(directory.path())?.len(), set.tasks.len());
    let mut invalid = set.clone();
    invalid.tasks[0].version = 777;
    assert!(files::save(invalid, &folder, &path).is_err());
    assert!(files::save(set.clone(), &folder, &circuit).is_err());
    assert!(files::save(set.clone(), &folder, &path.with_extension("")).is_err());
    assert!(files::pick(Some(&folder), &source().join("Divider.tsm")).is_err());
    let stale = files::save(set, &folder, &path)?;
    assert!(
        workspace
            .finish_lesson_action(&owner, Some(&picked.token), stale)
            .is_err()
    );
    assert_eq!(fs::read(&path)?, bytes);
    workspace.finish_lesson_action(
        &owner,
        Some(&saved.token),
        Prepared::Immediate(Command::Control(Control::Close)),
    )?;
    assert!(workspace.active().lesson.is_none());
    Ok(())
}
