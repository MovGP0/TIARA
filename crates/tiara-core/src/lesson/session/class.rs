//! A class on one workstation. The teacher controls which attempt is active.
//! Circuit snapshots are shared, but every attempt owns its own answer order,
//! revealed hints, submissions and clock.
use super::{Action, Mode, Problem, Report, Session, Troubleshooting, View, student_name};
use crate::interpreter::Bindings;
use crate::lesson::Kind;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::{Duration, Instant};

mod export;
pub use export::Format;

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Teacher {
    Supervise { code: String },
    Review { code: String },
    Roster,
    Enroll { student: String },
    Resume { index: usize },
    Finalize { index: usize },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Student,
    Finished,
    Report,
    Supervisor,
}

#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    Ready,
    Paused,
    Finished,
}

#[derive(Serialize)]
pub struct Progress {
    pub status: Status,
    pub elapsed: u64,
    pub current: usize,
    pub visited: Vec<bool>,
    pub report: Report,
}

#[derive(Serialize)]
pub struct Roster {
    pub title: String,
    pub mode: Mode,
    pub students: Vec<Progress>,
    pub active: usize,
    pub exported: bool,
}

pub enum Display {
    Student {
        view: View,
        elapsed: u64,
    },
    Finished {
        elapsed: u64,
    },
    Report {
        report: Report,
        elapsed: u64,
        count: usize,
    },
    Supervisor(Roster),
}

struct Attempt {
    session: Session,
    elapsed: Duration,
    started: Option<Instant>,
}

impl Attempt {
    fn pause(&mut self, now: Instant) {
        if let Some(started) = self.started.take() {
            self.elapsed += now.saturating_duration_since(started);
        }
    }

    fn progress(&self) -> Progress {
        let session = &self.session;
        let visited: Vec<_> = session.problems.iter().map(|p| p.visited).collect();
        let status = if session.finished {
            Status::Finished
        } else if visited.contains(&true) {
            Status::Paused
        } else {
            Status::Ready
        };
        Progress {
            status,
            visited,
            elapsed: self.elapsed.as_secs(),
            current: session.current,
            report: session.grades(),
        }
    }
}

pub struct Class {
    students: Vec<Attempt>,
    active: usize,
    phase: Phase,
    code: String,
    exported: bool,
}

const DENIED: &str = "That action is unavailable during this exercise.";

impl Class {
    /// # Errors
    /// Requires a live attempt and a valid code for local handover.
    pub fn new(session: Session, code: String, now: Instant) -> Result<Self, String> {
        if session.finished {
            return Err("Start with an unfinished session.".into());
        }
        if !(4..=64).contains(&code.chars().count())
            || code.chars().any(|c| c.is_control() || c.is_whitespace())
        {
            return Err("Choose a supervisor code of 4 to 64 characters without spaces.".into());
        }
        let first = Attempt {
            session,
            elapsed: Duration::ZERO,
            started: Some(now),
        };
        Ok(Self {
            students: vec![first],
            active: 0,
            phase: Phase::Student,
            code,
            exported: false,
        })
    }

    #[must_use]
    pub const fn phase(&self) -> Phase {
        self.phase
    }

    #[must_use]
    pub const fn active_index(&self) -> usize {
        self.active
    }

    /// Host-only key for selecting the matching circuit and answer set.
    #[must_use]
    pub fn task_version(&self, index: usize) -> Option<u32> {
        self.students[self.active]
            .session
            .problems
            .get(index)
            .map(|p| p.task.version)
    }

    /// Validate the prospective repair before solving the changed circuit.
    /// Commit only after success, by passing the same action to `student`.
    /// # Errors
    /// Requires an active student and an authorized repair on the current task.
    pub fn preview_repair(&self, action: &Action) -> Result<Troubleshooting, String> {
        if self.phase != Phase::Student {
            return Err(DENIED.into());
        }
        let session = &self.students[self.active].session;
        session.problems[session.current].preview_repair(action)
    }

    #[must_use]
    pub fn can_end(&self) -> bool {
        self.phase == Phase::Supervisor || (self.phase == Phase::Report && self.students.len() == 1)
    }

    #[must_use]
    pub fn display(&self, now: Instant) -> Display {
        let attempt = &self.students[self.active];
        let elapsed = attempt.elapsed
            + attempt
                .started
                .map_or(Duration::ZERO, |start| now.saturating_duration_since(start));
        let elapsed = elapsed.as_secs();
        match self.phase {
            Phase::Student => Display::Student {
                view: attempt.session.view(),
                elapsed,
            },
            Phase::Finished => Display::Finished { elapsed },
            Phase::Report => Display::Report {
                report: attempt.session.grades(),
                elapsed,
                count: self.students.len(),
            },
            Phase::Supervisor => Display::Supervisor(self.roster()),
        }
    }

    fn roster(&self) -> Roster {
        Roster {
            title: self.students[0].session.title.clone(),
            mode: self.students[0].session.mode,
            students: self.students.iter().map(Attempt::progress).collect(),
            active: self.active,
            exported: self.exported,
        }
    }

    /// # Errors
    /// Only the teacher's class overview can export all attempts.
    pub fn export(&self, format: Format) -> Result<Vec<u8>, String> {
        if self.phase != Phase::Supervisor {
            return Err(DENIED.into());
        }
        self.roster().encode(format)
    }

    pub const fn mark_exported(&mut self) {
        self.exported = true;
    }

    /// # Errors
    /// Only the active student's numerical exercise can supply bindings.
    pub fn inputs(&self) -> Result<(bool, Bindings), String> {
        if self.phase != Phase::Student {
            return Err(DENIED.into());
        }
        let session = &self.students[self.active].session;
        let problem = &session.problems[session.current];
        let ac = match problem.task.kind {
            Kind::Dc { .. } => false,
            Kind::Ac { .. } => true,
            _ => return Err("Use the Interpreter on a DC or AC question.".into()),
        };
        let document = problem.document.exam_preview(problem.task.version)?;
        let mut bindings = Bindings::default();
        bindings.bind_circuit(&document);
        Ok((ac, bindings))
    }

    /// # Errors
    /// Rejects student actions outside a live attempt, and invalid answers.
    pub fn student(&mut self, action: Action, now: Instant) -> Result<(), String> {
        if self.phase != Phase::Student {
            return Err(DENIED.into());
        }
        let current = &mut self.students[self.active];
        current.session.apply(action)?;
        if current.session.finished {
            current.pause(now);
            self.phase = Phase::Finished;
        }
        Ok(())
    }

    /// # Errors
    /// Refuses unauthorized transitions, duplicate names and invalid students.
    pub fn teacher(&mut self, action: Teacher, now: Instant) -> Result<(), String> {
        match (self.phase, action) {
            (Phase::Student, Teacher::Supervise { code })
            | (Phase::Finished, Teacher::Review { code }) => {
                if code != self.code {
                    return Err("Incorrect supervisor code.".into());
                }
                self.students[self.active].pause(now);
                self.phase = if self.phase == Phase::Finished {
                    Phase::Report
                } else {
                    Phase::Supervisor
                };
            }
            (Phase::Report, Teacher::Roster) => self.phase = Phase::Supervisor,
            (Phase::Supervisor, Teacher::Enroll { student }) => {
                self.enroll(&student)?;
                self.exported = false;
            }
            (Phase::Supervisor, Teacher::Resume { index }) => {
                let attempt = self.students.get_mut(index).ok_or("Select a student.")?;
                if attempt.session.finished {
                    return Err("This attempt is already finished.".into());
                }
                attempt.session.problems[attempt.session.current].visited = true;
                attempt.started = Some(now);
                self.active = index;
                self.exported = false;
                self.phase = Phase::Student;
            }
            (Phase::Supervisor, Teacher::Finalize { index }) => {
                let attempt = self.students.get_mut(index).ok_or("Select a student.")?;
                if !attempt.session.problems.iter().any(|p| p.visited) {
                    return Err("Start the attempt before finishing it.".into());
                }
                attempt.session.apply(Action::Finish)?;
                self.exported = false;
            }
            _ => return Err(DENIED.into()),
        }
        Ok(())
    }

    fn enroll(&mut self, name: &str) -> Result<(), String> {
        let name = student_name(name)?;
        let key = name.to_lowercase();
        if self
            .students
            .iter()
            .any(|a| a.session.student.to_lowercase() == key)
        {
            return Err("Choose a distinct name for each student.".into());
        }
        let template = &self.students[0].session;
        let problems = template
            .problems
            .iter()
            .enumerate()
            .map(|(index, p)| {
                let assigned = self
                    .students
                    .iter()
                    .map(|a| a.session.problems[index].task.version);
                Problem::new(p.task.clone(), Arc::clone(&p.document), assigned)
            })
            .collect::<Result<_, _>>()?;
        let session = Session {
            student: name.to_owned(),
            problems,
            current: 0,
            finished: false,
            mode: template.mode,
            title: template.title.clone(),
        };
        self.students.push(Attempt {
            session,
            elapsed: Duration::ZERO,
            started: None,
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod troubleshooting;
