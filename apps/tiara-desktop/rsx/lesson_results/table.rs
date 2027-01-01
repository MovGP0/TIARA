use std::collections::HashMap;

use dioxus::prelude::*;
use serde::Deserialize;

use super::{Report, points};

#[derive(Deserialize)]
pub(super) struct Grade {
    pub(super) name: String,
    points: f64,
    earned: f64,
    penalty: usize,
    hints: usize,
    attempts: usize,
    correct: bool,
    pub(super) answer: Option<Answer>,
    expected: Answer,
    choices: Vec<String>,
    labels: HashMap<usize, String>,
    version: Option<usize>,
    replacements: Option<Vec<usize>>,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub(super) enum Answer {
    Choice {
        index: usize,
    },
    Troubleshooting {
        ids: Vec<usize>,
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

impl Grade {
    fn parts(&self, ids: &[usize]) -> String {
        ids.iter()
            .map(|id| {
                self.labels
                    .get(id)
                    .filter(|label| !label.is_empty())
                    .cloned()
                    .unwrap_or_else(|| format!("Part {id}"))
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn describe(&self, answer: &Answer) -> String {
        match answer {
            Answer::Choice { index } => self.choices.get(*index).cloned().unwrap_or_default(),
            Answer::Troubleshooting { ids } => self.parts(ids),
            Answer::Dc { value, unit } => format!("{value} {unit}"),
            Answer::Ac { value, unit, phase } => format!("{value} {unit} ∠ {phase}°"),
        }
    }
}

crate::instrument_view!(LessonGradeTable, Report, (), standalone);

fn standalone(report: &Report, _: Callback<()>) -> Element {
    grade_table(report)
}

pub(super) fn grade_table(report: &Report) -> Element {
    rsx! {
        div {
            class: "lesson-table",
            tabindex: "0",
            table {
                aria_label: "Task results",
                thead {
                    tr {
                        for heading in ["Task", "Last answer", "Expected", "Attempts", "Hints", "Penalty", "Score"] {
                            th { "{heading}" }
                        }
                    }
                }
                tbody {
                    for (index, task) in report.tasks.iter().enumerate() {
                        tr {
                            key: "{index}",
                            th {
                                scope: "row",
                                "{index + 1}. {task.name}"
                                if let Some(version) = task.version {
                                    small { "Fault version {version}" }
                                }
                            }
                            td {
                                if let Some(answer) = &task.answer {
                                    {task.describe(answer)}
                                    small {
                                        class: if task.correct { "lesson-correct" } else { "lesson-cost" },
                                        if task.correct { "Correct" } else { "Incorrect" }
                                    }
                                } else {
                                    "No submission"
                                }
                                if let Some(ids) = task.replacements.as_deref().filter(|ids| !ids.is_empty()) {
                                    small {
                                        "Replaced "
                                        {task.parts(ids)}
                                    }
                                }
                            }
                            td { {task.describe(&task.expected)} }
                            td { "{task.attempts}" }
                            td { "{task.hints}" }
                            td { "{task.penalty}%" }
                            td {
                                strong {
                                    {points(task.earned)}
                                    " / {task.points}"
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
