use super::*;
use crate::editor::exam_manager::{Command as PanelCommand, Navigation};
use std::fs;

type Checked<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn source() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/training")
}

#[test]
fn delayed_repair_cannot_change_a_paused_attempt_or_the_teacher_draft() -> Checked {
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("Divider.tsm");
    let bytes = fs::read(source().join("Divider.tsm"))?;
    fs::write(&file, &bytes)?;
    let set = TaskSet::decode(&fs::read(source().join("Troubleshooting.tiara-exam"))?)?;
    let mut workspace = Workspace::default();
    let (owner, token) = open(&mut workspace)?;
    let code = String::from("teacher-code");
    let run = Run::new(
        &set,
        dir.path(),
        "Ada".into(),
        session::Mode::Training,
        code.clone(),
    )?;
    let start = workspace
        .finish_lesson_action(&owner, Some(&token), Prepared::Start(set, Box::new(run)))?
        .ok_or("no session")?;
    let repair = Command::Student(session::Action::Replace { id: 3 });
    let job = workspace.lesson_repair(&owner, Some(&start.token), repair)?;
    let pause = Prepared::Immediate(Command::Teacher(Teacher::Supervise { code }));
    let class = workspace
        .finish_lesson_action(&owner, Some(&start.token), pause)?
        .ok_or("no roster")?;
    let prepared = job.solve()?;
    assert!(
        workspace
            .finish_lesson_action(&owner, Some(&start.token), prepared)
            .is_err()
    );
    let resume = Prepared::Immediate(Command::Teacher(Teacher::Resume { index: 0 }));
    let back = workspace
        .finish_lesson_action(&owner, Some(&class.token), resume)?
        .ok_or("no attempt")?;
    let Stage::Student { view, .. } = back.stage else {
        return Err("no student".into());
    };
    assert!(
        view.troubleshooting
            .ok_or("no settings")?
            .replacements
            .is_empty()
    );
    assert_eq!(fs::read(&file)?, bytes);
    Ok(())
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
fn class_exports_require_a_current_teacher_view_and_successful_write() -> Checked {
    let dir = tempfile::tempdir()?;
    let mut workspace = Workspace::default();
    let (owner, token) = open(&mut workspace)?;
    let set = TaskSet::decode(&fs::read(source().join("Divider.tiara-exam"))?)?;
    let code = String::from("teacher-code");
    let run = Run::new(
        &set,
        &source(),
        "Ada".into(),
        session::Mode::Exam,
        code.clone(),
    )?;
    let apply = |w: &mut Workspace, t: &str, p: Prepared| -> Checked<Reply> {
        w.finish_lesson_action(&owner, Some(t), p)?
            .ok_or_else(|| "no reply".into())
    };
    let start = apply(&mut workspace, &token, Prepared::Start(set, Box::new(run)))?;
    let student = apply(
        &mut workspace,
        &start.token,
        Prepared::Immediate(Command::Student(session::Action::Select { index: 2 })),
    )?;
    let export = Command::Control(Control::Export {
        format: Format::Json,
    });
    assert!(
        workspace
            .lesson_folder(&owner, Some(&student.token), &export)
            .is_err()
    );
    let (ac, bindings) = workspace.lesson_inputs(&owner, Some(&student.token))?;
    let delayed = Prepared::interpret("Submit(5 [mA])", ac, &bindings)?;
    let class = apply(
        &mut workspace,
        &student.token,
        Prepared::Immediate(Command::Teacher(Teacher::Supervise { code })),
    )?;
    assert!(apply(&mut workspace, &student.token, delayed).is_err());
    assert!(workspace.lesson_inputs(&owner, Some(&class.token)).is_err());
    workspace.lesson_folder(&owner, Some(&class.token), &export)?;
    let path = dir.path().join("report");
    assert!(files::export(Format::Csv, &path.with_extension("tsm")).is_err());
    // The writer creates missing directories. An ordinary file blocks that.
    let blocker = dir.path().join("file");
    fs::write(&blocker, b"preserve")?;
    let bad = blocker.join("results.csv");
    assert!(
        apply(
            &mut workspace,
            &class.token,
            files::export(Format::Csv, &bad)?
        )
        .is_err()
    );
    assert_eq!(fs::read(blocker)?, b"preserve");
    let json = Prepared::prepare(export, None, Some(&path))?;
    let saved = apply(&mut workspace, &class.token, json)?;
    assert!(matches!(saved.stage,Stage::Supervisor{roster} if roster.exported));
    let snapshot: serde_json::Value =
        serde_json::from_slice(&fs::read(path.with_extension("json"))?)?;
    assert_eq!(snapshot["students"][0]["report"]["tasks"][2]["attempts"], 0);
    assert!(files::export(Format::Json, &path).is_err());
    assert!(
        apply(
            &mut workspace,
            &class.token,
            files::export(Format::Csv, &path)?
        )
        .is_err()
    );
    assert!(!path.with_extension("csv").exists());
    apply(
        &mut workspace,
        &saved.token,
        files::export(Format::Csv, &path)?,
    )?;
    assert!(fs::read_to_string(path.with_extension("csv"))?.contains("Ada"));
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
    assert_eq!(link.versions, [0, 1, 2]);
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
