use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

use super::{Mode, Report, duration, grade_table, points};

#[derive(Deserialize)]
struct Snapshot {
    roster: Roster,
    response: Option<SupervisorResponse>,
}

#[derive(Deserialize)]
struct Roster {
    title: String,
    mode: Mode,
    students: Vec<Student>,
    active: usize,
    exported: bool,
}

#[derive(Deserialize)]
struct Student {
    status: Status,
    elapsed: u64,
    current: usize,
    visited: Vec<bool>,
    report: Report,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Status {
    Ready,
    Paused,
    Finished,
}

impl Status {
    fn badge(self) -> Element {
        let (state, label) = match self {
            Self::Ready => ("ready", "Ready"),
            Self::Paused => ("paused", "Paused"),
            Self::Finished => ("finished", "Finished"),
        };
        rsx! {
            span {
                class: "supervisor-state",
                "data-state": state,
                "{label}"
            }
        }
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Format {
    Csv,
    Json,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum Action {
    Enroll { student: String },
    Resume { index: usize },
    Finalize { index: usize },
    Export { format: Format },
    Back,
}

#[derive(Deserialize)]
struct SupervisorResponse {
    sequence: usize,
    action: Action,
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum SupervisorCommand {
    LessonCommand {
        action: Action,
    },
    ConfirmCommand {
        action: Action,
        title: &'static str,
        label: &'static str,
        message: String,
    },
}

#[derive(Default)]
struct Panel {
    selected: usize,
    name: String,
    saved: Option<Format>,
    sequence: usize,
}

impl Panel {
    fn acknowledge(&mut self, roster: &Roster, response: &SupervisorResponse) {
        self.sequence = response.sequence;
        match &response.action {
            Action::Enroll { student } => {
                if let Some(index) = roster
                    .students
                    .iter()
                    .position(|row| row.report.student == *student)
                {
                    self.selected = index;
                }
                self.name.clear();
                self.saved = None;
            }
            Action::Finalize { .. } => self.saved = None,
            Action::Export { format } => self.saved = roster.exported.then_some(*format),
            Action::Back | Action::Resume { .. } => {}
        }
    }
}

type Dispatch = Callback<SupervisorCommand>;

crate::instrument_view!(LessonSupervisor, Snapshot, SupervisorCommand, render);

fn render(snapshot: &Snapshot, send: Dispatch) -> Element {
    let roster = &snapshot.roster;
    let mut panel = use_signal(|| Panel {
        selected: roster.active,
        ..Panel::default()
    });
    let sequence = panel.peek().sequence;
    if let Some(response) = &snapshot.response
        && response.sequence != sequence
    {
        panel.write().acknowledge(roster, response);
    }
    let selected = panel.read().selected;
    let count = roster.students.len();
    let finished = roster
        .students
        .iter()
        .filter(|row| row.status == Status::Finished)
        .count();
    rsx! {
        header {
            h2 { "Class overview · {roster.title}" }
            strong { {roster.mode.label()} }
            small { "· {finished} of {count} finished" }
        }
        div {
            class: "lesson-columns supervisor",
            {sidebar(roster, panel, send)}
            if let Some(student) = roster.students.get(selected) {
                {detail(student, selected, send)}
            }
        }
        {footer(roster, finished, panel, send)}
        div { "data-rsx-slot": "confirmation" }
    }
}

fn sidebar(roster: &Roster, mut panel: Signal<Panel>, send: Dispatch) -> Element {
    let state = panel.read();
    let student = state.name.trim().to_owned();
    let folded = student.to_lowercase();
    let duplicate = roster
        .students
        .iter()
        .any(|row| row.report.student.to_lowercase() == folded);
    let disabled = student.is_empty() || duplicate;
    rsx! {
        section {
            class: "lesson-sidebar",
            aria_label: "Students",
            div {
                class: "lesson-pad",
                h3 { "Students" }
                form {
                    onsubmit: move |event| {
                        event.prevent_default();
                        if !disabled {
                            send.call(SupervisorCommand::LessonCommand {
                                action: Action::Enroll { student: student.clone() },
                            });
                        }
                    },
                    div {
                        class: "lesson-row",
                        input {
                            aria_label: "New student name",
                            placeholder: "Student name",
                            maxlength: "100",
                            value: "{state.name}",
                            oninput: move |event| { panel.write().name = event.value(); },
                        }
                        button {
                            aria_label: "Add student",
                            disabled,
                            "Add"
                        }
                    }
                    if duplicate {
                        small {
                            class: "lesson-cost",
                            role: "alert",
                            "This name is already in the class."
                        }
                    }
                }
            }
            ol {
                class: "lesson-task-list",
                for (index, row) in roster.students.iter().enumerate() {
                    {
                        let current = state.selected == index;
                        let entry = &row.report;
                        let submitted = entry.submitted();
                        let count = entry.tasks.len();
                        let score = points(entry.earned);
                        rsx! {
                            li {
                                key: "{entry.student}",
                                button {
                                    aria_current: "{current}",
                                    "data-lesson-focus": current.then_some(""),
                                    onmounted: move |event| async move {
                                        if current {
                                            let _ = event.set_focus(true).await;
                                        }
                                    },
                                    onclick: move |_| { panel.write().selected = index; },
                                    strong { "{entry.student}" }
                                    {row.status.badge()}
                                    small { "{submitted} of {count} submitted · {score} / {entry.possible} pts" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn detail(student: &Student, index: usize, send: Dispatch) -> Element {
    let report = &student.report;
    let status = student.status;
    let earned = points(report.earned);
    let visited = student.visited.iter().filter(|&&value| value).count();
    let elapsed = duration(student.elapsed);
    let submitted = report.submitted();
    let count = report.tasks.len();
    let message = format!(
        "{} has submitted {submitted} of {count} answers. The last submitted answers will be final. This attempt cannot be resumed.",
        report.student
    );
    rsx! {
        section {
            class: "lesson-pad supervisor-detail",
            aria_label: "Student progress",
            div {
                class: "lesson-row",
                h3 { "{report.student}" }
                {status.badge()}
                strong {
                    class: "lesson-score",
                    "{earned} / {report.possible} points"
                }
            }
            div {
                class: "lesson-row lesson-muted",
                if status != Status::Ready {
                    if let Some(task) = report.tasks.get(student.current) {
                        span { "Last task · {task.name}" }
                    }
                }
                span { class: "toolbar-spacer" }
                span { "{visited} visited" }
                span { "· {submitted} submitted" }
                span { "· {elapsed}" }
            }
            {grade_table(report)}
            if status != Status::Finished {
                div {
                    class: "lesson-row supervisor-controls",
                    small { "Hand over this computer after opening the student view." }
                    if status == Status::Paused {
                        button {
                            onclick: move |_| send.call(SupervisorCommand::ConfirmCommand {
                                action: Action::Finalize { index },
                                title: "Finish this attempt?",
                                label: "Finish attempt",
                                message: message.clone(),
                            }),
                            "Finish attempt"
                        }
                    }
                    button {
                        class: "primary",
                        onclick: move |_| send.call(SupervisorCommand::LessonCommand { action: Action::Resume { index } }),
                        span { "data-rsx-slot": "run" }
                        if status == Status::Ready { "Start attempt" } else { "Resume attempt" }
                    }
                }
            }
        }
    }
}

fn footer(roster: &Roster, finished: usize, mut panel: Signal<Panel>, send: Dispatch) -> Element {
    let status = match panel.read().saved {
        Some(Format::Csv) => "Class results saved as CSV.",
        Some(Format::Json) => "Class results saved as JSON.",
        None if roster.exported => "Class results saved.",
        None => "Export all student results before ending the class.",
    };
    let count = roster.students.len();
    let mut message = format!(
        "{} of {count} students have unfinished attempts. Returning to the task set clears all local attempts and results.",
        count - finished
    );
    if !roster.exported {
        message.push_str(" The current results have not been exported.");
    }
    rsx! {
        footer {
            class: "supervisor-footer",
            small {
                role: "status",
                "{status}"
            }
            for (format, label) in [(Format::Csv, "CSV"), (Format::Json, "JSON")] {
                button {
                    onclick: move |_| {
                        panel.write().saved = None;
                        send.call(SupervisorCommand::LessonCommand { action: Action::Export { format } });
                    },
                    span { "data-rsx-slot": "{label}" }
                    "Export {label}…"
                }
            }
            button {
                onclick: move |_| send.call(SupervisorCommand::ConfirmCommand {
                    action: Action::Back,
                    title: "End this class?",
                    label: "End class",
                    message: message.clone(),
                }),
                "End class"
            }
        }
    }
}
