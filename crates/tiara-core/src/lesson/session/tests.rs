use super::*;
use tiara_circuit::schematic_document::{Pin, Point, Sheet, exam::Action as Author};

pub(super) fn draft() -> Result<Document, String> {
    let mut sheet = Sheet::default();
    sheet.edit_exam(0, Author::NewVersion)?;
    for x in [0, 10, 20] {
        let pins = vec![
            Pin::new("1", Point::new(-1, 0)),
            Pin::new("2", Point::new(1, 0)),
        ];
        let id = sheet.place_pinned_with_value("R", Point::new(x, 0), pins, "1k");
        if x != 10 {
            sheet.edit_exam(
                1,
                Author::SetFault {
                    id: id.number(),
                    value: "3k".into(),
                },
            )?;
        }
    }
    for (text, correct) in [("1 V", false), ("2.5 V", true), ("5 V", false)] {
        sheet.edit_exam(
            1,
            Author::SaveAnswer {
                index: None,
                text: text.into(),
                correct,
            },
        )?;
    }
    for (text, penalty) in [("Free clue", 0), ("Check R1", 25), ("Last clue", 10)] {
        sheet.edit_exam(
            1,
            Author::SaveHint {
                index: None,
                insert: false,
                text: text.into(),
                penalty,
            },
        )?;
    }
    Ok(sheet.project_document())
}

pub(super) fn start(mode: Mode) -> Result<Session, String> {
    let task = |name: &str, points, kind| Task {
        name: name.into(),
        prompt: format!("Solve {name}"),
        file: "divider.tsm".into(),
        version: 1,
        points,
        advisor: name != "AC",
        kind,
    };
    let tasks = vec![
        task("Voltage", 10, Kind::Choice),
        task(
            "Faults",
            15,
            Kind::Troubleshooting {
                random: false,
                faults_enabled: true,
                locked: true,
                editing: false,
            },
        ),
        task(
            "DC",
            25,
            Kind::Dc {
                value: -1.0,
                unit: "V".into(),
                tolerance: 1.0,
            },
        ),
        task(
            "AC",
            50,
            Kind::Ac {
                value: 10.0,
                phase: 179.0,
                unit: "A".into(),
                tolerance: 2.0,
            },
        ),
    ];
    let circuits = vec![draft()?; tasks.len()];
    Session::new(
        TaskSet {
            title: "Circuit test".into(),
            tasks,
        },
        circuits,
        " Ada ".into(),
        mode,
    )
}

fn choice(session: &Session, text: &str) -> Result<Action, String> {
    let index = session
        .view()
        .choices
        .iter()
        .position(|a| a == text)
        .ok_or("Missing choice")?;
    Ok(Action::Submit {
        answer: Answer::Choice { index },
    })
}

fn hint(index: usize, confirm: bool) -> Action {
    Action::Reveal { index, confirm }
}

fn finished(session: &mut Session) -> Result<Report, String> {
    session.apply(Action::Finish)?;
    session.report().ok_or_else(|| "No report".into())
}

#[test]
fn hints_follow_author_order_require_consent_and_discount_only_their_task() -> Result<(), String> {
    let mut session = start(Mode::Training)?;
    let first = session.view();
    assert_eq!(first.student, "Ada");
    assert!(first.tasks[0].visited);
    assert!(!first.tasks[1].visited);
    assert_eq!(first.next_penalty, Some(0));
    assert!(session.apply(hint(1, true)).is_err());
    session.apply(hint(0, false))?;
    assert_eq!(session.view().next_penalty, Some(25));
    assert!(session.apply(hint(1, false)).is_err());
    assert_eq!(session.view().hints, ["Free clue"]);
    assert_eq!(session.view().penalty, 0);
    session.apply(hint(1, true))?;
    session.apply(choice(&session, "1 V")?)?;
    assert_eq!(session.view().feedback, Some(false));
    session.apply(Action::Select { index: 3 })?;
    assert_eq!(session.view().penalty, 0);
    assert_eq!(session.view().next_penalty, None);
    assert!(session.apply(hint(0, true)).is_err());
    assert!(session.view().tasks[0].submitted);
    session.apply(Action::Select { index: 0 })?;
    assert_eq!(first.choices, session.view().choices);
    session.apply(hint(1, true))?;
    assert_eq!(session.view().penalty, 25);
    session.apply(choice(&session, "2.5 V")?)?;
    assert_eq!(session.view().feedback, Some(true));
    session.apply(hint(2, true))?;
    assert_eq!(session.view().hints, ["Free clue", "Check R1", "Last clue"]);
    assert_eq!(session.view().next_penalty, None);
    assert!(session.apply(hint(3, true)).is_err());
    let report = finished(&mut session)?;
    assert_eq!(report.possible, 100);
    assert!((report.earned - 10.0 * (100.0 - 25.0 - 10.0) / 100.0).abs() < f64::EPSILON);
    assert_eq!(report.tasks[0].attempts, 2);
    assert_eq!(report.tasks[0].hints, 3);
    assert_eq!(report.tasks[0].penalty, 35);
    assert!(report.tasks[0].correct);
    assert!(!report.tasks[1].correct);
    assert!(report.tasks[1].answer.is_none());
    Ok(())
}

#[test]
fn exam_hides_solutions_and_last_answer_wins_even_when_incorrect() -> Result<(), String> {
    let mut exam = start(Mode::Exam)?;
    let other = start(Mode::Exam)?;
    exam.apply(choice(&exam, "2.5 V")?)?;
    assert!(exam.view().feedback.is_none());
    exam.apply(choice(&exam, "5 V")?)?;
    exam.apply(hint(0, false))?;
    exam.apply(hint(1, true))?;
    assert!(exam.report().is_none());
    assert!(other.view().answer.is_none());
    assert!(other.view().hints.is_empty());
    assert!(exam.apply(Action::Select { index: 4 }).is_err());
    assert_eq!(exam.current(), 0);
    assert!(
        exam.apply(Action::Submit {
            answer: Answer::Choice { index: 3 }
        })
        .is_err()
    );
    let json = serde_json::to_value(exam.view()).map_err(|why| why.to_string())?;
    for field in ["correct", "expected", "earned", "file", "version", "faults"] {
        assert!(json.get(field).is_none());
    }
    assert!(json["feedback"].is_null());
    assert!(json["tasks"][0]["submitted"].as_bool().is_some_and(|s| s));
    assert!(!json.to_string().contains("Last clue"));
    let report = finished(&mut exam)?;
    let result = &report.tasks[0];
    assert_eq!(result.attempts, 2);
    assert!(!result.correct);
    assert!(report.earned.abs() < f64::EPSILON);
    let Answer::Choice { index } = result.expected else {
        return Err("Not a choice".into());
    };
    assert_eq!(result.choices[index], "2.5 V");
    assert!(exam.apply(choice(&exam, "2.5 V")?).is_err());
    assert!(exam.apply(hint(2, true)).is_err());
    assert!(exam.apply(Action::Finish).is_err());
    Ok(())
}

#[test]
fn troubleshooting_requires_permission_even_for_direct_commands() -> Result<(), String> {
    let mut session = start(Mode::Training)?;
    assert!(session.view().troubleshooting.is_none());
    assert!(session.apply(Action::Faults { enabled: false }).is_err());
    assert!(session.apply(Action::Replace { id: 1 }).is_err());
    session.apply(Action::Select { index: 1 })?;
    assert!(session.apply(Action::Faults { enabled: false }).is_err());
    let id = session.view().candidates[0];
    assert!(session.apply(Action::Replace { id }).is_err());
    let tools = session.view().troubleshooting.ok_or("Missing tools")?;
    assert!(tools.locked && tools.enabled && !tools.editing && tools.replacements.is_empty());
    Ok(())
}

#[test]
fn troubleshooting_checks_the_exact_set_without_disclosing_faults() -> Result<(), String> {
    let mut session = start(Mode::Training)?;
    session.apply(Action::Select { index: 1 })?;
    let ids: Vec<_> = session
        .document()
        .parts()
        .iter()
        .map(|p| p.id.number())
        .collect();
    assert_eq!(session.view().candidates, ids);
    assert!(session.view().choices.is_empty());
    let select = |ids| Action::Submit {
        answer: Answer::Troubleshooting { ids },
    };
    assert!(session.apply(select(vec![])).is_err());
    assert!(session.apply(select(vec![ids[0], ids[0]])).is_err());
    assert!(session.apply(select(vec![u32::MAX])).is_err());
    session.apply(select(ids.clone()))?;
    assert_eq!(session.view().feedback, Some(false));
    session.apply(select(vec![ids[2], ids[0]]))?;
    assert_eq!(session.view().feedback, Some(true));
    let report = finished(&mut session)?;
    assert_eq!(report.tasks[1].labels[&ids[0]], "R1");
    assert_eq!(report.tasks[1].attempts, 2);
    assert!((report.earned - 15.0).abs() < f64::EPSILON);
    Ok(())
}

#[test]
fn measurements_check_units_signed_limits_and_phase_across_wraparound() -> Result<(), String> {
    let dc = |value, unit: &str| Action::Submit {
        answer: Answer::Dc {
            value,
            unit: unit.into(),
        },
    };
    let ac = |value, phase| Action::Submit {
        answer: Answer::Ac {
            value,
            unit: "A".into(),
            phase,
        },
    };
    for mode in [Mode::Exam, Mode::Training] {
        let mut session = start(mode)?;
        session.apply(Action::Select { index: 2 })?;
        let feedback = |correct| (mode == Mode::Training).then_some(correct);
        session.apply(dc(-1.0, "A"))?;
        assert_eq!(session.view().feedback, feedback(false));
        session.apply(dc(-1.02, "V"))?;
        assert_eq!(session.view().feedback, feedback(false));
        session.apply(dc(-1.01, "V"))?;
        assert!(session.apply(dc(-1.0, "")).is_err());
        assert!(session.apply(dc(-1.0, "v")).is_err());
        assert!(session.apply(dc(f64::NAN, "V")).is_err());
        assert!(session.apply(ac(10.0, 179.0)).is_err());
        assert_eq!(session.view().feedback, feedback(true));
        session.apply(Action::Select { index: 3 })?;
        assert!(session.apply(ac(-10.0, 179.0)).is_err());
        assert!(session.apply(ac(10.0, f64::INFINITY)).is_err());
        session.apply(ac(10.0, -178.0))?;
        assert_eq!(session.view().feedback, feedback(false));
        session.apply(ac(10.3, 179.0))?;
        assert_eq!(session.view().feedback, feedback(false));
        session.apply(ac(10.2, -179.0))?;
        assert_eq!(session.view().feedback, feedback(true));
        let report = finished(&mut session)?;
        assert_eq!(report.tasks[2].attempts, 3);
        assert_eq!(report.tasks[3].attempts, 3);
        assert!((report.earned - (25.0 + 50.0)).abs() < f64::EPSILON);
    }
    Ok(())
}
