//! One student's attempt. The student projection never serializes a solution,
//! an unrevealed hint or the teacher's circuit metadata.

use std::collections::BTreeMap;
use std::hash::{BuildHasher, RandomState};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tiara_circuit::schematic_document::{
    Document,
    exam::{self, Hint},
};

use super::{Kind, Task, TaskSet, is_valid_unit};

pub mod class;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    Training,
    Exam,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Action {
    Select { index: usize },
    Reveal { index: usize, confirm: bool },
    Submit { answer: Answer },
    Faults { enabled: bool },
    Replace { id: u32 },
    Finish,
}

/// A student's switch position, tool permissions and work so far.
/// The selected version and true faulty components stay with the supervisor.
#[derive(Debug, Clone, Serialize)]
pub struct Troubleshooting {
    pub enabled: bool,
    pub locked: bool,
    pub editing: bool,
    pub replacements: Vec<u32>,
}

/// Indices refer to the displayed order. AC uses peak magnitude and degrees.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Answer {
    Choice {
        index: usize,
    },
    Troubleshooting {
        ids: Vec<u32>,
    },
    Dc {
        value: f64,
        unit: String,
    },
    Ac {
        value: f64,
        unit: String,
        phase: f64,
    },
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub title: String,
    pub student: String,
    pub mode: Mode,
    pub current: usize,
    pub tasks: Vec<Progress>,
    pub prompt: String,
    pub kind: String,
    pub choices: Vec<String>,
    pub candidates: Vec<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub troubleshooting: Option<Troubleshooting>,
    pub answer: Option<Answer>,
    pub feedback: Option<bool>,
    pub hints: Vec<String>,
    pub next_penalty: Option<u8>,
    pub penalty: u8,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub name: String,
    pub points: u32,
    pub visited: bool,
    pub submitted: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub title: String,
    pub student: String,
    pub mode: Mode,
    pub earned: f64,
    pub possible: u32,
    pub tasks: Vec<Grade>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Grade {
    pub name: String,
    pub points: u32,
    pub earned: f64,
    pub penalty: u8,
    pub hints: usize,
    pub attempts: u32,
    pub correct: bool,
    pub answer: Option<Answer>,
    pub expected: Answer,
    pub choices: Vec<String>,
    pub labels: BTreeMap<u32, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<u32>,
    pub replacements: Vec<u32>,
}

#[derive(Debug)]
pub struct Session {
    title: String,
    student: String,
    mode: Mode,
    current: usize,
    problems: Vec<Problem>,
    finished: bool,
}

#[derive(Debug)]
struct Problem {
    task: Task,
    document: Arc<Document>,
    choices: Vec<String>,
    labels: BTreeMap<u32, String>,
    troubleshooting: Option<Troubleshooting>,
    expected: Answer,
    hints: Vec<Hint>,
    visited: bool,
    revealed: usize,
    penalty: u8,
    attempts: u32,
    submission: Option<(Answer, bool)>,
}

impl Session {
    /// Load and validate all tasks before exposing any of them to the student.
    /// # Errors
    /// Requires a student name and one valid original circuit per task.
    pub fn new(
        set: TaskSet,
        documents: Vec<Document>,
        student: String,
        mode: Mode,
    ) -> Result<Self, String> {
        let name = student_name(&student)?;
        set.validate(&documents)?;
        let mut problems = set
            .tasks
            .into_iter()
            .zip(documents)
            .map(|(task, document)| Problem::new(task, Arc::new(document), std::iter::empty()))
            .collect::<Result<Vec<_>, _>>()?;
        problems
            .first_mut()
            .ok_or("Choose at least one task.")?
            .visited = true;
        Ok(Self {
            title: set.title,
            student: if name.len() == student.len() {
                student
            } else {
                name.into()
            },
            mode,
            current: 0,
            problems,
            finished: false,
        })
    }

    #[must_use]
    pub const fn current(&self) -> usize {
        self.current
    }

    /// The original circuit for the host to render or solve. This document
    /// includes teacher metadata and must never be serialized to a student.
    #[must_use]
    pub fn document(&self) -> &Document {
        &self.problems[self.current].document
    }

    /// # Errors
    /// Rejects invalid submissions, skips, unconfirmed penalties and changes
    /// after finishing. An error leaves the previous attempt intact.
    pub fn apply(&mut self, action: Action) -> Result<(), String> {
        if self.finished {
            return Err("This session has finished.".into());
        }
        match action {
            Action::Select { index } => {
                self.problems
                    .get_mut(index)
                    .ok_or("Choose an existing task.")?
                    .visited = true;
                self.current = index;
            }
            Action::Reveal { index, confirm } => {
                self.problems[self.current].reveal(index, confirm)?;
            }
            Action::Faults { .. } | Action::Replace { .. } => {
                let problem = &mut self.problems[self.current];
                problem.troubleshooting = Some(problem.preview_repair(&action)?);
            }
            Action::Submit { answer } => {
                let problem = &mut self.problems[self.current];
                let correct = problem.check(&answer)?;
                problem.attempts = problem
                    .attempts
                    .checked_add(1)
                    .ok_or("Too many submissions.")?;
                problem.submission = Some((answer, correct));
            }
            Action::Finish => self.finished = true,
        }
        Ok(())
    }

    #[must_use]
    pub fn view(&self) -> View {
        let problem = &self.problems[self.current];
        let kind = match problem.task.kind {
            Kind::Choice => "choice",
            Kind::Troubleshooting { .. } => "troubleshooting",
            Kind::Dc { .. } => "dc",
            Kind::Ac { .. } => "ac",
        };
        View {
            title: self.title.clone(),
            student: self.student.clone(),
            mode: self.mode,
            current: self.current,
            tasks: self
                .problems
                .iter()
                .map(|p| Progress {
                    name: p.task.name.clone(),
                    points: p.task.points,
                    visited: p.visited,
                    submitted: p.submission.is_some(),
                })
                .collect(),
            prompt: problem.task.prompt.clone(),
            kind: kind.into(),
            choices: problem.choices.clone(),
            candidates: problem.labels.keys().copied().collect(),
            troubleshooting: problem.troubleshooting.clone(),
            answer: problem.answer(),
            feedback: match self.mode {
                Mode::Training => problem.submission.as_ref().map(|(_, correct)| *correct),
                Mode::Exam => None,
            },
            hints: problem.hints[..problem.revealed]
                .iter()
                .map(|hint| hint.text.clone())
                .collect(),
            next_penalty: problem.hints.get(problem.revealed).map(|hint| hint.penalty),
            penalty: problem.penalty,
        }
    }

    /// Only for the supervisor once the student has handed in the task set.
    #[must_use]
    pub fn report(&self) -> Option<Report> {
        if !self.finished {
            return None;
        }
        Some(self.grades())
    }

    fn grades(&self) -> Report {
        let tasks: Vec<_> = self.problems.iter().map(Problem::grade).collect();
        Report {
            title: self.title.clone(),
            student: self.student.clone(),
            mode: self.mode,
            possible: tasks.iter().map(|g| g.points).sum(),
            earned: tasks.iter().map(|g| g.earned).sum(),
            tasks,
        }
    }
}

fn student_name(student: &str) -> Result<&str, String> {
    let name = student.trim();
    if name.is_empty() || name.chars().count() > 100 || name.chars().any(char::is_control) {
        return Err("Enter a student name of 1 to 100 characters.".into());
    }
    Ok(name)
}

impl Problem {
    fn new(
        mut task: Task,
        document: Arc<Document>,
        assigned: impl Iterator<Item = u32>,
    ) -> Result<Self, String> {
        if matches!(task.kind, Kind::Troubleshooting { random: true, .. }) {
            // Draw without replacement within a class until each version has
            // been used. Keep the chosen version on this attempt's task copy.
            let mut counts = BTreeMap::<u32, usize>::new();
            for number in assigned {
                *counts.entry(number).or_default() += 1;
            }
            let order = RandomState::new();
            task.version = task
                .eligible_versions(&document)?
                .into_iter()
                .min_by_key(|number| {
                    (
                        counts.get(number).copied().unwrap_or_default(),
                        order.hash_one(number),
                    )
                })
                .ok_or("Missing fault version.")?;
        }
        let version = document
            .exam()
            .version(task.version)
            .ok_or("Missing task circuit version.")?;
        let mut choices = Vec::new();
        let mut labels = BTreeMap::new();
        let mut troubleshooting = None;
        let expected = match &task.kind {
            Kind::Choice => {
                // A fresh keyed ordering per student and task, stable through revisits.
                let order = RandomState::new();
                let mut answers: Vec<_> = version.answers.iter().collect();
                answers.sort_by_cached_key(|a| order.hash_one(&a.text));
                let index = answers
                    .iter()
                    .position(|a| a.correct)
                    .ok_or("Missing correct choice.")?;
                choices = answers.into_iter().map(|a| a.text.clone()).collect();
                Answer::Choice { index }
            }
            Kind::Troubleshooting {
                faults_enabled,
                locked,
                editing,
                ..
            } => {
                troubleshooting = Some(Troubleshooting {
                    enabled: *faults_enabled,
                    locked: *locked,
                    editing: *editing,
                    replacements: Vec::new(),
                });
                labels = document
                    .parts()
                    .iter()
                    .filter(|part| exam::eligible(part))
                    .map(|part| (part.id.number(), part.label.clone()))
                    .collect();
                let mut ids: Vec<_> = version.faults.iter().map(|f| f.id).collect();
                ids.sort_unstable();
                Answer::Troubleshooting { ids }
            }
            Kind::Dc { value, unit, .. } => Answer::Dc {
                value: *value,
                unit: unit.clone(),
            },
            Kind::Ac {
                value, unit, phase, ..
            } => Answer::Ac {
                value: *value,
                unit: unit.clone(),
                phase: *phase,
            },
        };
        let hints = if task.advisor {
            version.hints.clone()
        } else {
            Vec::new()
        };
        Ok(Self {
            task,
            document,
            choices,
            labels,
            troubleshooting,
            expected,
            hints,
            visited: false,
            revealed: 0,
            penalty: 0,
            attempts: 0,
            submission: None,
        })
    }

    fn preview_repair(&self, action: &Action) -> Result<Troubleshooting, String> {
        let mut tools = self
            .troubleshooting
            .clone()
            .ok_or("Select a troubleshooting task.")?;
        match *action {
            Action::Faults { enabled } => {
                if tools.locked {
                    return Err("The teacher has locked the fault switch.".into());
                }
                tools.enabled = enabled;
            }
            Action::Replace { id } => {
                if !tools.editing {
                    return Err("The teacher has disabled circuit editing.".into());
                }
                if !self.labels.contains_key(&id) || tools.replacements.contains(&id) {
                    return Err("Choose a component that has not already been replaced.".into());
                }
                // Allow replacing healthy parts too. Only the readings should
                // indicate whether replacing a component restored operation.
                tools.replacements.push(id);
            }
            _ => return Err("Choose a troubleshooting tool.".into()),
        }
        Ok(tools)
    }

    fn reveal(&mut self, index: usize, confirm: bool) -> Result<(), String> {
        if index < self.revealed {
            return Ok(());
        }
        if index != self.revealed {
            return Err("Reveal hints in order.".into());
        }
        let hint = self
            .hints
            .get(index)
            .ok_or("No more hints are available.")?;
        if hint.penalty > 0 && !confirm {
            return Err(format!(
                "Confirm the {}% penalty to reveal this hint.",
                hint.penalty
            ));
        }
        self.penalty += hint.penalty;
        self.revealed += 1;
        Ok(())
    }

    fn check(&self, answer: &Answer) -> Result<bool, String> {
        match (answer, &self.expected) {
            (Answer::Choice { index }, Answer::Choice { index: key }) => {
                if *index >= self.choices.len() {
                    return Err("Select one of the listed answers.".into());
                }
                Ok(index == key)
            }
            (Answer::Troubleshooting { ids }, Answer::Troubleshooting { ids: key }) => {
                if ids.is_empty() || ids.iter().any(|id| !self.labels.contains_key(id)) {
                    return Err("Choose faulty components from this circuit.".into());
                }
                let mut selected = ids.clone();
                selected.sort_unstable();
                if selected.windows(2).any(|pair| pair[0] == pair[1]) {
                    return Err("Select each component only once.".into());
                }
                Ok(selected == *key)
            }
            (Answer::Dc { .. } | Answer::Ac { .. }, _) => self.check_measurement(answer),
            _ => Err("Supply the answer type required by this task.".into()),
        }
    }

    fn check_measurement(&self, answer: &Answer) -> Result<bool, String> {
        let (actual, dimension, expected, unit, tolerance, valid_phase) =
            match (answer, &self.task.kind) {
                (
                    Answer::Dc { value, unit },
                    Kind::Dc {
                        value: key,
                        unit: expected,
                        tolerance,
                    },
                ) => (*value, unit, *key, expected, *tolerance, true),
                (
                    Answer::Ac { value, unit, phase },
                    Kind::Ac {
                        value: key,
                        unit: expected,
                        phase: angle,
                        tolerance,
                    },
                ) => {
                    if !phase.is_finite() || *value < 0.0 {
                        return Err(
                            "Enter a nonnegative peak amplitude and a finite phase in degrees."
                                .into(),
                        );
                    }
                    let difference = (phase.rem_euclid(360.0) - angle.rem_euclid(360.0)).abs();
                    (
                        *value,
                        unit,
                        *key,
                        expected,
                        *tolerance,
                        difference.min(360.0 - difference) <= *tolerance,
                    )
                }
                _ => return Err("Supply the answer type required by this task.".into()),
            };
        if !actual.is_finite() || !is_valid_unit(dimension) {
            return Err("Enter a finite measurement and a supported unit.".into());
        }
        let limit = expected.abs() * (tolerance / 100.0);
        Ok(valid_phase
            && dimension == unit
            && ((expected - limit)..=(expected + limit)).contains(&actual))
    }

    fn answer(&self) -> Option<Answer> {
        self.submission.as_ref().map(|(answer, _)| answer.clone())
    }

    fn grade(&self) -> Grade {
        let correct = self
            .submission
            .as_ref()
            .is_some_and(|(_, correct)| *correct);
        let earned = if correct {
            f64::from(self.task.points) * f64::from(100 - self.penalty) / 100.0
        } else {
            0.0
        };
        Grade {
            name: self.task.name.clone(),
            points: self.task.points,
            earned,
            penalty: self.penalty,
            hints: self.revealed,
            attempts: self.attempts,
            correct,
            answer: self.answer(),
            expected: self.expected.clone(),
            choices: self.choices.clone(),
            labels: self.labels.clone(),
            version: self.troubleshooting.as_ref().map(|_| self.task.version),
            replacements: self
                .troubleshooting
                .as_ref()
                .map_or_else(Vec::new, |t| t.replacements.clone()),
        }
    }
}

#[cfg(test)]
mod tests;
