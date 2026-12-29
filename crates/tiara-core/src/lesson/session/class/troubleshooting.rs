use super::super::{Answer, tests::draft};
use super::*;
use crate::lesson::{Task, TaskSet};
use tiara_circuit::schematic_document::{Sheet, exam::Action as Author};
use tiara_format_csv::Csv;
use tiara_format_ports::Import;

type Checked<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn group(now: Instant) -> Checked<Class> {
    let mut sheet = Sheet::holding(draft()?);
    let version = sheet.edit_exam(0, Author::NewVersion)?;
    sheet.edit_exam(
        version,
        Author::SetFault {
            id: sheet.document().parts()[1].id.number(),
            value: "7k".into(),
        },
    )?;
    sheet.edit_exam(
        version,
        Author::SaveHint {
            index: None,
            insert: false,
            text: "Second clue".into(),
            penalty: 0,
        },
    )?;
    let problem = Task {
        name: "Find faults".into(),
        file: "divider.tsm".into(),
        prompt: "Which parts changed?".into(),
        version: 0,
        points: 10,
        advisor: true,
        kind: Kind::Troubleshooting {
            random: true,
            faults_enabled: false,
            locked: false,
            editing: true,
        },
    };
    let other = Task {
        version: 1,
        kind: Kind::Choice,
        ..problem.clone()
    };
    let set = TaskSet {
        title: "Class".into(),
        tasks: vec![problem, other],
    };
    let session = Session::new(
        set,
        vec![sheet.project_document(); 2],
        "Ada".into(),
        Mode::Exam,
    )?;
    Ok(Class::new(session, "4321".into(), now)?)
}

fn pause() -> Teacher {
    Teacher::Supervise {
        code: "4321".into(),
    }
}

fn current(class: &Class, now: Instant) -> Checked<View> {
    let Display::Student { view, .. } = class.display(now) else {
        return Err("Missing student".into());
    };
    Ok(view)
}

#[test]
fn the_assigned_version_controls_hints_grades_and_supervisor_exports() -> Checked {
    let now = Instant::now();
    let mut class = group(now)?;
    let number = class.task_version(0).ok_or("Missing fault version")?;
    let initial = current(&class, now)?;
    let encoded = serde_json::to_string(&initial)?;
    for secret in [
        "version",
        "expected",
        "Second clue",
        "Free clue",
        "7k",
        "3k",
    ] {
        assert!(!encoded.contains(secret), "{secret}");
    }
    let ids = &initial.candidates;
    let (faults, hint) = match number {
        1 => (vec![ids[0], ids[2]], "Free clue"),
        2 => (vec![ids[1]], "Second clue"),
        _ => return Err("Ineligible version".into()),
    };
    class.student(
        Action::Reveal {
            index: 0,
            confirm: false,
        },
        now,
    )?;
    assert_eq!(current(&class, now)?.hints, [hint]);
    let replacements = [ids[1], ids[0]];
    for id in replacements {
        class.student(Action::Replace { id }, now)?;
    }
    class.student(
        Action::Submit {
            answer: Answer::Troubleshooting { ids: faults },
        },
        now,
    )?;
    let view = current(&class, now)?;
    assert!(view.feedback.is_none());
    class.teacher(pause(), now)?;
    let csv = Csv.import(&class.export(Format::Csv)?)?;
    assert_eq!(&csv[1][18..], [number.to_string(), "R2, R1".into()]);
    assert!(csv[2][18].is_empty() && csv[2][19].is_empty());
    let json: serde_json::Value = serde_json::from_slice(&class.export(Format::Json)?)?;
    let grade = &json["students"][0]["report"]["tasks"][0];
    assert_eq!(grade["version"], number);
    assert_eq!(grade["replacements"], serde_json::json!(replacements));
    assert_eq!(grade["correct"], true);
    assert_eq!(grade["attempts"], 1);
    Ok(())
}

#[test]
fn fault_switch_and_replacements_follow_the_student_across_revisits() -> Checked {
    let now = Instant::now();
    let mut class = group(now)?;
    let first = class.task_version(0);
    let id = current(&class, now)?.candidates[1];
    let tools = |class: &Class| -> Checked<_> {
        Ok(current(class, now)?
            .troubleshooting
            .ok_or("Missing tools")?)
    };
    assert!(!tools(&class)?.enabled);
    assert!(class.preview_repair(&Action::Finish).is_err());
    assert!(
        class
            .preview_repair(&Action::Replace { id: u32::MAX })
            .is_err()
    );
    let preview = class.preview_repair(&Action::Replace { id })?;
    assert_eq!(preview.replacements, [id]);
    assert!(tools(&class)?.replacements.is_empty());
    class.student(Action::Replace { id }, now)?;
    assert!(class.student(Action::Replace { id }, now).is_err());
    class.student(Action::Faults { enabled: true }, now)?;
    class.student(Action::Select { index: 1 }, now)?;
    assert!(
        class
            .preview_repair(&Action::Faults { enabled: false })
            .is_err()
    );
    class.student(Action::Select { index: 0 }, now)?;
    assert_eq!(class.task_version(0), first);
    assert_eq!(tools(&class)?.replacements, [id]);
    class.teacher(pause(), now)?;
    assert!(
        class
            .preview_repair(&Action::Faults { enabled: false })
            .is_err()
    );
    class.teacher(
        Teacher::Enroll {
            student: "Grace".into(),
        },
        now,
    )?;
    class.teacher(Teacher::Resume { index: 1 }, now)?;
    assert_eq!(class.active_index(), 1);
    assert_ne!(class.task_version(0), first);
    assert!(!tools(&class)?.enabled && tools(&class)?.replacements.is_empty());
    class.teacher(pause(), now)?;
    class.teacher(Teacher::Resume { index: 0 }, now)?;
    assert_eq!(class.active_index(), 0);
    assert_eq!(class.task_version(0), first);
    assert!(tools(&class)?.enabled);
    assert_eq!(tools(&class)?.replacements, [id]);
    class.student(Action::Finish, now)?;
    assert!(
        class
            .preview_repair(&Action::Faults { enabled: false })
            .is_err()
    );
    Ok(())
}
