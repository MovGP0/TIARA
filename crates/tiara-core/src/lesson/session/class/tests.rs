use super::super::{Answer, tests::start};
use super::*;
use tiara_format_csv::Csv;
use tiara_format_ports::Import;

type Checked = Result<(), Box<dyn std::error::Error>>;

fn pause() -> Teacher {
    Teacher::Supervise {
        code: "4321".into(),
    }
}

#[test]
fn the_teacher_can_switch_attempts_without_sharing_time_grades_or_hints() -> Checked {
    let now = Instant::now();
    let at = |s| now + Duration::from_secs(s);
    let mut group = Class::new(start(Mode::Exam)?, "4321".into(), now)?;
    assert!(group.export(Format::Json).is_err());
    assert!(group.teacher(Teacher::Roster, now).is_err());
    group.student(Action::Select { index: 2 }, at(1))?;
    for index in 0..2 {
        group.student(
            Action::Reveal {
                index,
                confirm: true,
            },
            at(2),
        )?;
    }
    group.student(
        Action::Submit {
            answer: Answer::Dc {
                value: -1.0,
                unit: "V".into(),
            },
        },
        at(3),
    )?;
    assert!(
        group
            .teacher(Teacher::Supervise { code: "bad".into() }, at(4))
            .is_err()
    );
    group.teacher(pause(), at(5))?;
    assert!(group.student(Action::Finish, at(5)).is_err());
    assert!(group.inputs().is_err());
    assert!(
        group
            .teacher(
                Teacher::Enroll {
                    student: " ADA ".into()
                },
                at(6)
            )
            .is_err()
    );
    group.teacher(
        Teacher::Enroll {
            student: "Grace".into(),
        },
        at(7),
    )?;
    let roster = group.roster();
    assert_eq!(roster.students[0].status, Status::Paused);
    assert_eq!(roster.students[1].status, Status::Ready);
    assert!(!roster.students[1].visited.contains(&true));
    assert!(
        group
            .teacher(Teacher::Finalize { index: 1 }, at(10))
            .is_err()
    );
    group.teacher(Teacher::Resume { index: 1 }, at(11))?;
    let Display::Student { view, .. } = group.display(at(12)) else {
        return Err("No student".into());
    };
    assert_eq!(view.student, "Grace");
    assert!(view.tasks.iter().all(|t| !t.submitted));
    group.student(Action::Select { index: 2 }, at(13))?;
    let Display::Student { view, .. } = group.display(at(14)) else {
        return Err("No student".into());
    };
    assert!(view.hints.is_empty() && view.answer.is_none());
    group.student(Action::Finish, at(15))?;
    assert!(!group.can_end());
    assert!(group.export(Format::Csv).is_err());
    group.teacher(
        Teacher::Review {
            code: "4321".into(),
        },
        at(16),
    )?;
    assert!(!group.can_end());
    group.teacher(Teacher::Roster, at(18))?;
    assert!(group.teacher(Teacher::Resume { index: 1 }, at(19)).is_err());
    group.teacher(Teacher::Resume { index: 0 }, at(70))?;
    let Display::Student { view, elapsed } = group.display(at(75)) else {
        return Err("No resumed attempt".into());
    };
    assert_eq!((view.current, view.penalty, elapsed), (2, 25, 10));
    assert!(view.feedback.is_none());
    group.teacher(pause(), at(76))?;
    group.teacher(Teacher::Finalize { index: 0 }, at(86))?;
    let roster = group.roster();
    assert_eq!(
        (roster.students[0].elapsed, roster.students[1].elapsed),
        (11, 4)
    );
    assert!(roster.students.iter().all(|s| s.status == Status::Finished));
    let expected = 25.0 * 0.75;
    assert!((roster.students[0].report.earned - expected).abs() < 1e-10);
    assert!(roster.students[1].report.earned.abs() < 1e-10);
    assert!(group.teacher(Teacher::Resume { index: 0 }, at(90)).is_err());
    Ok(())
}

#[test]
fn csv_and_json_include_unanswered_rows_but_no_code_or_circuit_paths() -> Checked {
    let now = Instant::now();
    let mut group = Class::new(start(Mode::Training)?, "private-code".into(), now)?;
    group.student(
        Action::Submit {
            answer: Answer::Choice { index: 1 },
        },
        now,
    )?;
    group.teacher(
        Teacher::Supervise {
            code: "private-code".into(),
        },
        now,
    )?;
    group.teacher(
        Teacher::Enroll {
            student: "=1+1, \"A\"".into(),
        },
        now,
    )?;
    let table = Csv.import(&group.export(Format::Csv)?)?;
    assert_eq!(table.len(), 1 + 2 * 4);
    assert_eq!(table[1][10], "1");
    assert!(!table[1][13].is_empty());
    assert_eq!(table[5][2], "'=1+1, \"A\"");
    assert_eq!(table[5][3], "Ready");
    assert!(table[5][13].is_empty());
    let json = String::from_utf8(group.export(Format::Json)?)?;
    assert!(!json.contains("private-code") && !json.contains("divider.tsm"));
    let data: serde_json::Value = serde_json::from_str(&json)?;
    assert_eq!(data["students"][1]["report"]["student"], "=1+1, \"A\"");
    assert_eq!(data["students"][0]["report"]["tasks"][0]["attempts"], 1);
    group.mark_exported();
    assert!(group.roster().exported);
    group.teacher(Teacher::Resume { index: 0 }, now)?;
    group.teacher(
        Teacher::Supervise {
            code: "private-code".into(),
        },
        now,
    )?;
    assert!(!group.roster().exported);
    Ok(())
}
