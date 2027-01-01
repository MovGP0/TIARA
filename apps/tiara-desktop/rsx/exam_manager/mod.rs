//! Exam controls. The host owns the sheet tool and native dialog requests.
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    state: Exam,
    parts: Vec<Part>,
    busy: bool,
    reading: bool,
    has_owner: bool,
    tool: Option<Tool>,
    error: String,
    response: Option<ActionResponse>,
}

#[derive(Deserialize)]
struct Exam {
    version: usize,
    versions: Vec<usize>,
    eligible: Vec<usize>,
    faults: Vec<Fault>,
    answers: Vec<Answer>,
    hints: Vec<Hint>,
}

#[derive(Deserialize)]
struct Part {
    id: usize,
    label: String,
    value: String,
}

#[derive(Deserialize)]
struct Fault {
    id: usize,
    value: String,
}

#[derive(Deserialize)]
struct Answer {
    text: String,
    correct: bool,
}

#[derive(Deserialize)]
struct Hint {
    text: String,
    penalty: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Tool {
    Insert,
    Revert,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Editor {
    Answer { index: Option<usize> },
    Hint { index: Option<usize>, insert: bool },
    Fault { id: usize },
    Delete,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum Action {
    Toggle,
    SelectVersion { version: usize },
    NewVersion,
    RevertAll,
    TestVersion,
    DeleteAnswer { index: usize },
    DeleteHint { index: usize },
}

#[derive(Serialize)]
#[serde(tag = "type")]
#[allow(
    clippy::enum_variant_names,
    reason = "The bridge identifies commands by their suffix"
)]
enum Command {
    RunCommand { action: Action },
    ArmCommand { tool: Option<Tool> },
    EditCommand { editor: Editor },
    FocusCommand { id: String },
    MappingCommand,
    LessonsCommand,
}

#[derive(Deserialize)]
struct ActionResponse {
    sequence: usize,
    action: Completed,
    answers: usize,
    hints: usize,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum Completed {
    SaveAnswer {
        index: Option<usize>,
    },
    SaveHint {
        index: Option<usize>,
    },
    NewVersion,
    SelectVersion,
    DeleteVersion,
    #[serde(other)]
    Other,
}

#[derive(Default, Clone, Copy)]
struct Selection {
    sequence: usize,
    answer: usize,
    hint: usize,
}

impl Selection {
    fn acknowledge(&mut self, response: &ActionResponse) {
        self.sequence = response.sequence;
        match response.action {
            Completed::SaveAnswer { index } => self.answer = index.unwrap_or(response.answers),
            Completed::SaveHint { index } => self.hint = index.unwrap_or(response.hints),
            Completed::NewVersion | Completed::SelectVersion | Completed::DeleteVersion => {
                self.answer = 0;
                self.hint = 0;
            }
            Completed::Other => {}
        }
    }
}

crate::instrument_view!(ExamManager, Snapshot, Command, render);

fn render(snapshot: &Snapshot, send: Callback<Command>) -> Element {
    let disabled = snapshot.busy || snapshot.reading;
    let advisor = use_signal(|| false);
    let mut selection = use_signal(Selection::default);
    let acknowledged = selection.peek().sequence;
    if let Some(response) = &snapshot.response
        && response.sequence != acknowledged
    {
        selection.write().acknowledge(response);
    }
    let tab = usize::from(advisor());
    let error = &snapshot.error;
    rsx! {
        div {
            class: "exam-manager",
            header {
                class: "panel-heading",
                strong { "Exam Manager" }
                button {
                    class: "lesson-open",
                    disabled,
                    onclick: move |_| send.call(Command::LessonsCommand),
                    "Task sets"
                }
                button {
                    disabled,
                    aria_label: "Close Exam Manager",
                    onclick: move |_| send.call(Command::RunCommand { action: Action::Toggle }),
                    span { "data-rsx-slot": "close" }
                }
            }
            fieldset {
                class: "exam-controls",
                disabled,
                {fault_controls(snapshot, send)}
                {tabs(advisor, send)}
                section {
                    role: "tabpanel",
                    id: "exam-content",
                    aria_labelledby: "exam-tab-{tab}",
                    if advisor() {
                        {hints(&snapshot.state.hints, selection, send)}
                    } else {
                        {answers(&snapshot.state.answers, selection, send)}
                    }
                }
                if !error.is_empty() {
                    p { role: "alert", "{error}" }
                }
            }
            div { "data-rsx-slot": "mapping" }
            div { "data-rsx-slot": "editor" }
        }
    }
}

const fn instructions(snapshot: &Snapshot) -> &'static str {
    if snapshot.state.version == 0 {
        return "Create a version to insert faults. The original stays unchanged.";
    }
    match snapshot.tool {
        Some(Tool::Insert) => "Click a component on the sheet to change its value. Esc cancels.",
        Some(Tool::Revert) => "Click a highlighted component to restore it. Esc cancels.",
        None if snapshot.state.eligible.is_empty() => {
            "Add an editable R, L, C, V or I component to insert faults."
        }
        None if snapshot.state.faults.is_empty() => {
            "Choose Insert fault, then click a component on the sheet."
        }
        None => {
            "Analysis here uses the original values. Test this version in a new tab to apply the faults."
        }
    }
}

fn fault_controls(snapshot: &Snapshot, send: Callback<Command>) -> Element {
    let state = &snapshot.state;
    let original = state.version == 0;
    let insert = snapshot.tool == Some(Tool::Insert);
    let revert = snapshot.tool == Some(Tool::Revert);
    let empty = state.faults.is_empty();
    rsx! {
        section {
            aria_label: "Fault insertion",
            h3 { "Current circuit" }
            div {
                class: "exam-actions",
                select {
                    aria_label: "Current circuit",
                    value: "{state.version}",
                    onchange: move |event| {
                        if let Ok(version) = event.value().parse() {
                            send.call(Command::RunCommand { action: Action::SelectVersion { version } });
                        }
                    },
                    option {
                        value: "0",
                        selected: original,
                        "Original"
                    }
                    for id in &state.versions {
                        option {
                            key: "{id}",
                            value: "{id}",
                            selected: *id == state.version,
                            "Version {id}"
                        }
                    }
                }
                button {
                    aria_label: "New version",
                    onclick: move |_| send.call(Command::RunCommand { action: Action::NewVersion }),
                    "New"
                }
                button {
                    aria_label: "Delete version",
                    disabled: original,
                    onclick: move |_| send.call(Command::EditCommand { editor: Editor::Delete }),
                    "Delete"
                }
            }
            div {
                class: "exam-actions",
                button {
                    disabled: original || state.eligible.is_empty(),
                    aria_pressed: "{insert}",
                    onclick: move |_| send.call(Command::ArmCommand { tool: (!insert).then_some(Tool::Insert) }),
                    "Insert fault"
                }
                button {
                    disabled: empty,
                    aria_pressed: "{revert}",
                    onclick: move |_| send.call(Command::ArmCommand { tool: (!revert).then_some(Tool::Revert) }),
                    "Revert"
                }
                button {
                    disabled: empty,
                    onclick: move |_| send.call(Command::RunCommand { action: Action::RevertAll }),
                    "Revert all"
                }
            }
            p {
                class: if snapshot.tool.is_some() { "exam-guidance" } else { "" },
                role: "status",
                {instructions(snapshot)}
            }
            if !empty {
                {fault_list(snapshot, send)}
            }
            div {
                class: "exam-actions",
                button {
                    disabled: !snapshot.has_owner,
                    onclick: move |_| send.call(Command::MappingCommand),
                    if snapshot.reading { "Loading mapping…" } else { "Map to hardware…" }
                }
            }
            button {
                class: "exam-test",
                onclick: move |_| send.call(Command::RunCommand { action: Action::TestVersion }),
                title: "Open a separate copy for analysis",
                span { "data-rsx-slot": "run" }
                "Test version in new tab"
            }
        }
    }
}

fn fault_list(snapshot: &Snapshot, send: Callback<Command>) -> Element {
    let parts: HashMap<_, _> = snapshot.parts.iter().map(|part| (part.id, part)).collect();
    rsx! {
        ul {
            aria_label: "Component faults",
            class: "exam-list exam-faults",
            for fault in &snapshot.state.faults {
                {
                    let id = fault.id;
                    let part = parts.get(&id);
                    rsx! {
                        li {
                            key: "{id}",
                            button {
                                title: "Edit fault",
                                onclick: move |_| send.call(Command::EditCommand { editor: Editor::Fault { id } }),
                                strong { {part.map_or("", |item| item.label.as_str())} }
                                span { {part.map_or("", |item| item.value.as_str())} }
                                span { "→" }
                                b { "{fault.value}" }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn tabs(mut advisor: Signal<bool>, send: Callback<Command>) -> Element {
    let selected = usize::from(advisor());
    rsx! {
        div {
            role: "tablist",
            aria_label: "Exam content",
            for (index, name) in ["Selection", "Advisor"].into_iter().enumerate() {
                button {
                    key: "{name}",
                    role: "tab",
                    id: "exam-tab-{index}",
                    aria_controls: "exam-content",
                    aria_selected: "{selected == index}",
                    tabindex: if selected == index { "0" } else { "-1" },
                    onclick: move |_| {
                        send.call(Command::ArmCommand { tool: None });
                        advisor.set(index == 1);
                    },
                    onkeydown: move |event| {
                        if matches!(event.key(), Key::ArrowRight | Key::ArrowLeft) {
                            event.prevent_default();
                            send.call(Command::FocusCommand { id: format!("exam-tab-{}", 1 - index) });
                            send.call(Command::ArmCommand { tool: None });
                            advisor.set(index == 0);
                        }
                    },
                    "{name}"
                }
            }
        }
    }
}

fn answers(items: &[Answer], mut selection: Signal<Selection>, send: Callback<Command>) -> Element {
    let index = items
        .len()
        .checked_sub(1)
        .map(|last| selection().answer.min(last));
    rsx! {
        h3 { "Answer choices" }
        if items.is_empty() {
            p { "Add possible answers and mark the correct one." }
        } else {
            ol {
                class: "exam-list",
                aria_label: "Answer choices",
                for (i, item) in items.iter().enumerate() {
                    li {
                        key: "{i}",
                        button {
                            aria_pressed: "{index == Some(i)}",
                            onclick: move |_| { selection.write().answer = i; },
                            ondoubleclick: move |_| send.call(Command::EditCommand { editor: Editor::Answer { index: Some(i) } }),
                            span { "{i + 1}" }
                            span { "{item.text}" }
                            if item.correct { b { "Correct" } }
                        }
                    }
                }
            }
        }
        div {
            class: "exam-actions",
            button {
                onclick: move |_| send.call(Command::EditCommand { editor: Editor::Answer { index: None } }),
                "Add answer"
            }
            button {
                disabled: index.is_none(),
                onclick: move |_| send.call(Command::EditCommand { editor: Editor::Answer { index } }),
                "Edit"
            }
            button {
                disabled: index.is_none(),
                onclick: move |_| {
                    if let Some(index) = index {
                        send.call(Command::RunCommand { action: Action::DeleteAnswer { index } });
                    }
                },
                "Delete"
            }
        }
    }
}

fn hints(items: &[Hint], mut selection: Signal<Selection>, send: Callback<Command>) -> Element {
    let count = items.len();
    let index = selection().hint.min(count.saturating_sub(1));
    let position = (index + 1).min(count);
    let total: usize = items.iter().map(|item| item.penalty).sum();
    let edit = move |index, insert| {
        send.call(Command::EditCommand {
            editor: Editor::Hint { index, insert },
        });
    };
    rsx! {
        div {
            class: "exam-position",
            h3 { "Hint {position} of {count}" }
            if let Some(item) = items.get(index) {
                strong { "{item.penalty}% penalty" }
            }
        }
        if let Some(item) = items.get(index) {
            div {
                class: "exam-hint",
                tabindex: "0",
                "{item.text}"
            }
        } else {
            p { "Add hints in the order students should see them." }
        }
        div {
            class: "exam-actions",
            button {
                disabled: index == 0,
                onclick: move |_| { selection.write().hint = index.saturating_sub(1); },
                "Previous"
            }
            button {
                disabled: position >= count,
                onclick: move |_| { selection.write().hint = index + 1; },
                "Next"
            }
        }
        div {
            class: "exam-actions",
            button {
                onclick: move |_| edit(None, false),
                "Add hint"
            }
            button {
                disabled: items.is_empty(),
                title: "Insert before this hint",
                onclick: move |_| edit(Some(index), true),
                "Insert"
            }
            button {
                disabled: items.is_empty(),
                onclick: move |_| edit(Some(index), false),
                "Edit"
            }
            button {
                disabled: items.is_empty(),
                onclick: move |_| send.call(Command::RunCommand { action: Action::DeleteHint { index } }),
                "Delete"
            }
        }
        p { "Using all hints costs {total}%." }
    }
}
