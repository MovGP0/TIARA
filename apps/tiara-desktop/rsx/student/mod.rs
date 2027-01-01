//! Task navigation, answer drafts and hint progression for a student session.
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Deserialize)]
struct Snapshot {
    view: StudentView,
    parts: Vec<Part>,
    measurements: Option<String>,
    response: Option<AnswerResponse>,
}

#[derive(Deserialize)]
struct AnswerResponse {
    sequence: usize,
    task: usize,
    answer: Option<Answer>,
}

#[derive(Deserialize)]
struct Part {
    id: usize,
    label: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct StudentView {
    student: String,
    title: String,
    mode: Mode,
    tasks: Vec<Task>,
    current: usize,
    prompt: String,
    kind: Kind,
    choices: Vec<String>,
    candidates: Vec<usize>,
    troubleshooting: Option<Troubleshooting>,
    answer: Option<Answer>,
    feedback: Option<bool>,
    hints: Vec<String>,
    next_penalty: Option<usize>,
    penalty: usize,
}

#[derive(Deserialize)]
struct Task {
    name: String,
    points: usize,
    submitted: bool,
    visited: bool,
}

#[derive(Deserialize)]
struct Troubleshooting {
    enabled: bool,
    locked: bool,
}

#[derive(Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Mode {
    Exam,
    Training,
}

#[derive(Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Choice,
    Troubleshooting,
    Dc,
    Ac,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum Answer {
    Choice {
        index: Option<usize>,
    },
    Troubleshooting {
        ids: Vec<usize>,
    },
    Dc {
        value: Option<f64>,
        unit: String,
    },
    Ac {
        value: Option<f64>,
        phase: Option<f64>,
        unit: String,
    },
}

impl Answer {
    const fn blank(kind: &Kind) -> Self {
        match kind {
            Kind::Choice => Self::Choice { index: None },
            Kind::Troubleshooting => Self::Troubleshooting { ids: Vec::new() },
            Kind::Dc => Self::Dc {
                value: None,
                unit: String::new(),
            },
            Kind::Ac => Self::Ac {
                value: None,
                unit: String::new(),
                phase: None,
            },
        }
    }

    fn complete(&self) -> bool {
        match self {
            Self::Choice { index } => index.is_some(),
            Self::Troubleshooting { ids } => !ids.is_empty(),
            Self::Dc { value, unit } => value.is_some_and(f64::is_finite) && !unit.is_empty(),
            Self::Ac { value, phase, unit } => {
                value.is_some_and(|v| v.is_finite() && v >= 0.0)
                    && phase.is_some_and(f64::is_finite)
                    && !unit.is_empty()
            }
        }
    }
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum Action {
    Select { index: usize },
    Submit { answer: Answer },
    Faults { enabled: bool },
    Reveal { index: usize, confirm: bool },
}

#[derive(Serialize)]
#[serde(tag = "type")]
#[allow(
    clippy::enum_variant_names,
    reason = "The host distinguishes commands by suffix"
)]
enum StudentCommand {
    FinishCommand,
    SuperviseCommand,
    LessonCommand { action: Action },
    ConfirmCommand { action: Action },
}

type Dispatch = Callback<StudentCommand>;

#[derive(Default)]
struct Session {
    drafts: HashMap<usize, Answer>,
    sequence: usize,
    current: usize,
    opened: usize,
    hint: usize,
}

impl Session {
    fn sync(&mut self, snapshot: &Snapshot) {
        let view = &snapshot.view;
        if self.current != view.current || self.opened != view.hints.len() {
            self.current = view.current;
            self.opened = view.hints.len();
            self.hint = self.opened.saturating_sub(1);
        }
        // Only a successful submission or interpreter reply can replace a draft.
        if let Some(response) = &snapshot.response
            && response.sequence != self.sequence
        {
            self.sequence = response.sequence;
            if let Some(answer) = &response.answer {
                self.drafts.insert(response.task, answer.clone());
            } else {
                self.drafts.remove(&response.task);
            }
        }
    }
}

crate::instrument_view!(Student, Snapshot, StudentCommand, render);

fn render(snapshot: &Snapshot, send: Dispatch) -> Element {
    let view = &snapshot.view;
    let mut session = use_signal(Session::default);
    let changed = {
        let local = session.peek();
        local.current != view.current
            || local.opened != view.hints.len()
            || snapshot
                .response
                .as_ref()
                .is_some_and(|reply| reply.sequence != local.sequence)
    };
    if changed {
        session.write().sync(snapshot);
    }
    let heading = match view.mode {
        Mode::Exam => "Examination",
        Mode::Training => "Training",
    };
    let Some(task) = view.tasks.get(view.current) else {
        return rsx! { p { role: "alert", "Task unavailable." } };
    };
    rsx! {
        header {
            h2 { "{heading} · {view.title}" }
            strong { "{view.student}" }
            span { "data-rsx-slot": "timer" }
        }
        div {
            class: "lesson-study",
            {sidebar(view, session, send)}
            {diagram(snapshot, task, send)}
            section {
                class: "lesson-pad lesson-responses",
                aria_label: "Your answer",
                h3 { "Your answer" }
                {form(snapshot, session, send)}
                if task.submitted {
                    {feedback(view, session.read().drafts.contains_key(&view.current))}
                }
                div { "data-rsx-slot": "interpreter" }
                div { "data-rsx-slot": "replacement" }
                {advisor(view, session, send)}
            }
        }
        footer {
            small { "Only your last submitted answer for each task counts." }
            span { class: "toolbar-spacer" }
            button {
                onclick: move |_| send.call(StudentCommand::SuperviseCommand),
                "Supervisor"
            }
            button {
                onclick: move |_| send.call(StudentCommand::FinishCommand),
                "Finish session"
            }
        }
    }
}

fn sidebar(view: &StudentView, session: Signal<Session>, send: Dispatch) -> Element {
    let submitted = view.tasks.iter().filter(|task| task.submitted).count();
    let count = view.tasks.len();
    let drafts = &session.read().drafts;
    rsx! {
        section {
            class: "lesson-sidebar",
            aria_label: "Tasks",
            div {
                class: "lesson-pad",
                h3 { "Tasks" }
                small { "{submitted} of {count} submitted" }
            }
            ol {
                class: "lesson-task-list",
                for (index, task) in view.tasks.iter().enumerate() {
                    {
                        let current = index == view.current;
                        rsx! {
                            li {
                                key: "{index}",
                                button {
                                    "data-lesson-focus": current.then_some(""),
                                    aria_current: "{current}",
                                    onmounted: move |event| async move {
                                        if current {
                                            let _ = event.set_focus(true).await;
                                        }
                                    },
                                    onclick: move |_| send.call(StudentCommand::LessonCommand { action: Action::Select { index } }),
                                    span { "{index + 1}" }
                                    span {
                                        "{task.name}"
                                        small {
                                            if drafts.contains_key(&index) { "Unsubmitted edit" }
                                            else if task.submitted { "Submitted" }
                                            else if task.visited { "Visited" }
                                            else { "Not started" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn diagram(snapshot: &Snapshot, task: &Task, send: Dispatch) -> Element {
    let view = &snapshot.view;
    rsx! {
        section {
            class: "lesson-diagram",
            aria_label: "Task circuit",
            div {
                class: "lesson-pad",
                div {
                    class: "lesson-row",
                    h3 { "{task.name}" }
                    span { class: "toolbar-spacer" }
                    strong { "{task.points} pts" }
                }
                p {
                    class: "lesson-pre",
                    "{view.prompt}"
                }
                if view.kind == Kind::Troubleshooting {
                    div {
                        class: "lesson-row",
                        if let Some(settings) = &view.troubleshooting {
                            label {
                                class: "lesson-check",
                                input {
                                    r#type: "checkbox",
                                    checked: settings.enabled,
                                    disabled: settings.locked,
                                    onchange: move |event| send.call(StudentCommand::LessonCommand {
                                        action: Action::Faults { enabled: event.checked() },
                                    }),
                                }
                                "Faults enabled"
                            }
                            if settings.locked { small { "Locked by teacher" } }
                        }
                        small { "The diagram shows nominal values." }
                    }
                }
            }
            div { "data-rsx-slot": "circuit" }
            if let Some(text) = snapshot.measurements.as_deref().filter(|s| !s.is_empty()) {
                pre {
                    tabindex: "0",
                    aria_label: "Measurements",
                    aria_live: "polite",
                    "{text}"
                }
            }
        }
    }
}

fn feedback(view: &StudentView, edited: bool) -> Element {
    let (class, text) = if edited {
        ("", "Submit to replace your previous answer.")
    } else if view.mode == Mode::Exam {
        ("", "Answer submitted.")
    } else {
        match view.feedback {
            Some(true) => ("lesson-correct", "Correct."),
            Some(false) => ("lesson-cost", "Incorrect. Try again."),
            None => ("lesson-cost", "Answer submitted."),
        }
    };
    rsx! {
        p {
            role: "status",
            class,
            "{text}"
        }
    }
}

fn form(snapshot: &Snapshot, mut session: Signal<Session>, send: Dispatch) -> Element {
    let view = &snapshot.view;
    let task = view.current;
    let answer = session
        .read()
        .drafts
        .get(&task)
        .or(view.answer.as_ref())
        .cloned()
        .unwrap_or_else(|| Answer::blank(&view.kind));
    let complete = answer.complete();
    let change = move |next: Answer| {
        session.write().drafts.insert(task, next);
    };
    let fields = match &answer {
        Answer::Choice { index } => choices(&view.choices, *index, change),
        Answer::Troubleshooting { ids } => components(snapshot, ids, change),
        Answer::Dc { .. } | Answer::Ac { .. } => numeric(&answer, change),
    };
    rsx! {
        form {
            key: "{task}",
            onsubmit: move |event| {
                event.prevent_default();
                if complete {
                    send.call(StudentCommand::LessonCommand { action: Action::Submit { answer: answer.clone() } });
                }
            },
            {fields}
            button {
                class: "primary",
                disabled: !complete,
                "Submit answer"
            }
        }
    }
}

fn choices(
    items: &[String],
    selected: Option<usize>,
    mut change: impl FnMut(Answer) + Copy + 'static,
) -> Element {
    rsx! {
        div {
            class: "lesson-options",
            for (index, item) in items.iter().enumerate() {
                label {
                    key: "{index}",
                    class: "lesson-check",
                    input {
                        r#type: "radio",
                        name: "choice",
                        checked: selected == Some(index),
                        onchange: move |_| change(Answer::Choice { index: Some(index) }),
                    }
                    span {
                        class: "lesson-pre",
                        "{item}"
                    }
                }
            }
        }
    }
}

fn components(
    snapshot: &Snapshot,
    ids: &[usize],
    mut change: impl FnMut(Answer) + Copy + 'static,
) -> Element {
    let labels: HashMap<_, _> = snapshot
        .parts
        .iter()
        .filter(|part| !part.label.is_empty())
        .map(|part| (part.id, &part.label))
        .collect();
    let selected = std::rc::Rc::new(ids.to_vec());
    let toggle = move |id: usize, checked: bool| {
        let mut next = (*selected).clone();
        if checked {
            next.push(id);
        } else {
            next.retain(|&item| item != id);
        }
        change(Answer::Troubleshooting { ids: next });
    };
    rsx! {
        strong { "Select all originally faulty components" }
        div {
            class: "lesson-options",
            for &id in &snapshot.view.candidates {
                label {
                    key: "{id}",
                    class: "lesson-check",
                    input {
                        r#type: "checkbox",
                        checked: ids.contains(&id),
                        onchange: {
                            let mut toggle = toggle.clone();
                            move |event: FormEvent| toggle(id, event.checked())
                        },
                    }
                    if let Some(label) = labels.get(&id) { "{label}" } else { "Part {id}" }
                }
            }
        }
    }
}

fn numeric(answer: &Answer, mut change: impl FnMut(Answer) + Copy + 'static) -> Element {
    let (value, unit, phase) = match answer {
        Answer::Dc { value, unit } => (*value, unit, None),
        Answer::Ac { value, phase, unit } => (*value, unit, Some(*phase)),
        _ => return rsx! {},
    };
    let value_text = value.map_or_else(String::new, |v| v.to_string());
    let magnitude_unit = unit.clone();
    let phase_unit = unit.clone();
    let mut update = move |value, unit, phase| {
        change(if let Some(phase) = phase {
            Answer::Ac { value, unit, phase }
        } else {
            Answer::Dc { value, unit }
        });
    };
    rsx! {
        div {
            class: "lesson-row",
            label {
                if phase.is_some() { "Peak amplitude" } else { "Value" }
                input {
                    r#type: "number",
                    step: "any",
                    min: phase.is_some().then_some("0"),
                    value: "{value_text}",
                    oninput: move |event| update(event.value().parse().ok(), magnitude_unit.clone(), phase),
                }
            }
            label {
                "Unit"
                select {
                    value: "{unit}",
                    onchange: move |event| update(value, event.value(), phase),
                    option {
                        value: "",
                        selected: unit.is_empty(),
                        "Select"
                    }
                    for item in crate::lesson::UNITS {
                        option {
                            key: "{item}",
                            value: "{item}",
                            selected: item == unit.as_str(),
                            "{item}"
                        }
                    }
                }
            }
            if let Some(angle) = phase {
                label {
                    "Phase (°)"
                    input {
                        r#type: "number",
                        step: "any",
                        value: angle.map_or_else(String::new, |v| v.to_string()),
                        oninput: move |event| update(value, phase_unit.clone(), Some(event.value().parse().ok())),
                    }
                }
            }
        }
    }
}

fn advisor(view: &StudentView, mut session: Signal<Session>, send: Dispatch) -> Element {
    let count = view.hints.len();
    if count == 0 && view.next_penalty.is_none() {
        return rsx! {};
    }
    let index = session.read().hint;
    rsx! {
        section {
            class: "lesson-advisor",
            aria_label: "Advisor",
            div {
                class: "lesson-row",
                strong { "Advisor" }
                span { class: "toolbar-spacer" }
                if view.penalty > 0 {
                    span {
                        class: "lesson-cost",
                        "{view.penalty}% penalty"
                    }
                }
            }
            if let Some(text) = view.hints.get(index) {
                p {
                    class: "lesson-pre",
                    aria_live: "polite",
                    "{text}"
                }
                div {
                    class: "lesson-row",
                    small { "Hint {index + 1} of {count} opened" }
                    span { class: "toolbar-spacer" }
                    button {
                        disabled: index == 0,
                        onclick: move |_| { session.write().hint = index.saturating_sub(1); },
                        "Previous"
                    }
                    button {
                        disabled: index + 1 >= count,
                        onclick: move |_| { session.write().hint = index + 1; },
                        "Next"
                    }
                }
            }
            if let Some(cost) = view.next_penalty {
                button {
                    onclick: move |_| {
                        let action = Action::Reveal { index: count, confirm: cost > 0 };
                        send.call(if cost > 0 {
                            StudentCommand::ConfirmCommand { action }
                        } else {
                            StudentCommand::LessonCommand { action }
                        });
                    },
                    "Open hint {count + 1} · "
                    if cost > 0 { "{cost}% penalty" } else { "Free" }
                }
            }
            div { "data-rsx-slot": "confirmation" }
        }
    }
}
