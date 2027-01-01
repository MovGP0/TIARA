use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Clone, Copy)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Editor {
    Answer { index: Option<usize> },
    Hint { index: Option<usize>, insert: bool },
    Fault { id: usize },
    Delete,
}
#[derive(Deserialize)]
struct Snapshot {
    editor: Editor,
    state: Exam,
    part: Option<Part>,
}
#[derive(Deserialize)]
struct Part {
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
#[derive(Deserialize)]
struct Exam {
    version: usize,
    eligible: Vec<usize>,
    answers: Vec<Answer>,
    hints: Vec<Hint>,
    faults: Vec<Fault>,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum Action {
    SaveAnswer {
        index: Option<usize>,
        text: String,
        correct: bool,
    },
    SaveHint {
        index: Option<usize>,
        insert: bool,
        text: String,
        penalty: usize,
    },
    SetFault {
        id: usize,
        value: String,
    },
    DeleteVersion,
}

#[derive(Serialize)]
struct DraftResponse {
    title: String,
    problem: String,
    action: Option<Action>,
}

#[derive(Clone)]
struct Draft {
    text: String,
    correct: bool,
    penalty: String,
}

#[derive(Clone)]
struct Context {
    editor: Editor,
    title: String,
    available: usize,
    invalid_fault: bool,
}

impl Snapshot {
    fn initial(&self) -> (Context, Draft) {
        let mut draft = Draft {
            text: String::new(),
            correct: false,
            penalty: "0".into(),
        };
        let mut available =
            100_usize.saturating_sub(self.state.hints.iter().map(|hint| hint.penalty).sum());
        let mut invalid_fault = false;
        let title = match self.editor {
            Editor::Delete => format!("Delete version {}?", self.state.version),
            Editor::Fault { id } => {
                invalid_fault = self.part.is_none() || !self.state.eligible.contains(&id);
                if let Some(fault) = self.state.faults.iter().find(|f| f.id == id) {
                    draft.text.clone_from(&fault.value);
                    "Edit fault".into()
                } else {
                    "Insert fault".into()
                }
            }
            Editor::Answer { index } => {
                if let Some(answer) = index.and_then(|i| self.state.answers.get(i)) {
                    draft.text.clone_from(&answer.text);
                    draft.correct = answer.correct;
                    "Edit answer".into()
                } else {
                    "Add answer".into()
                }
            }
            Editor::Hint { index, insert } => {
                if insert {
                    "Insert hint".into()
                } else if let Some(hint) = index.and_then(|i| self.state.hints.get(i)) {
                    draft.text.clone_from(&hint.text);
                    draft.penalty = hint.penalty.to_string();
                    available += hint.penalty;
                    "Edit hint".into()
                } else {
                    "Add hint".into()
                }
            }
        };
        (
            Context {
                editor: self.editor,
                title,
                available,
                invalid_fault,
            },
            draft,
        )
    }
}

impl Context {
    fn response(&self, draft: &Draft) -> DraftResponse {
        let text = draft.text.trim().to_owned();
        let mut problem = String::new();
        let action = match self.editor {
            Editor::Delete => Action::DeleteVersion,
            Editor::Answer { index } => Action::SaveAnswer {
                index,
                text,
                correct: draft.correct,
            },
            Editor::Fault { id } => {
                if self.invalid_fault {
                    problem = "This component cannot receive a fault.".into();
                }
                Action::SetFault { id, value: text }
            }
            Editor::Hint { index, insert } => {
                let penalty = draft.penalty.parse::<usize>().unwrap_or(usize::MAX);
                if penalty > self.available || !draft.penalty.bytes().all(|b| b.is_ascii_digit()) {
                    problem = format!(
                        "Enter a whole number from 0 to {}%. Total penalties cannot exceed 100%.",
                        self.available
                    );
                }
                Action::SaveHint {
                    index,
                    insert,
                    text,
                    penalty,
                }
            }
        };
        let valid = problem.is_empty()
            && (matches!(self.editor, Editor::Delete) || !draft.text.trim().is_empty());
        DraftResponse {
            title: self.title.clone(),
            problem,
            action: valid.then_some(action),
        }
    }
}

crate::instrument_view!(ExamEditor, Snapshot, DraftResponse, render);

fn render(snapshot: &Snapshot, send: Callback<DraftResponse>) -> Element {
    let (context, initial) = snapshot.initial();
    let previous = initial.correct;
    let available = context.available;
    let mut draft = use_signal(|| initial);
    use_effect(move || send.call(context.response(&draft.read())));
    let fields = draft.read();
    let hint = matches!(snapshot.editor, Editor::Hint { .. });
    let invalid = fields
        .penalty
        .parse::<usize>()
        .ok()
        .is_none_or(|value| value > available)
        || !fields.penalty.bytes().all(|b| b.is_ascii_digit());
    match snapshot.editor {
        Editor::Delete => {
            rsx! {p {"This removes the version’s faults, answers and hints. The original circuit stays unchanged."}}
        }
        Editor::Fault { .. } => rsx! {
            p {
                strong { {snapshot.part.as_ref().map_or("",|p|p.label.as_str())} }
                " · Original value "
                {snapshot.part.as_ref().map_or("",|p|p.value.as_str())}
            }
            label {
                class:"dialog-field",
                "Replacement value"
                input {
                    value:"{fields.text}",
                    maxlength:"256",
                    onmounted:move |event|async move {let _=event.set_focus(true).await;},
                    oninput:move |event| {draft.write().text=event.value();},
                }
            }
            small {"Enter a different numeric value. Engineering suffixes such as k and m are allowed."}
        },
        _ => rsx! {
            label {
                if hint {"Hint"} else {"Answer"}
                textarea {
                    rows:"4",
                    value:"{fields.text}",
                    onmounted:move |event|async move {let _=event.set_focus(true).await;},
                    oninput:move |event| {draft.write().text=event.value();},
                }
            }
            if hint {
                label {
                    class:"dialog-field",
                    "Penalty (%)"
                    input {
                        r#type:"number",
                        min:"0",
                        max:"{available}",
                        step:"1",
                        value:"{fields.penalty}",
                        aria_invalid:"{invalid}",
                        oninput:move |event| {draft.write().penalty=event.value();},
                    }
                }
                small {"Up to {available}% available. Enter 0 for a free hint."}
            } else {
                label {
                    class:"exam-correct",
                    input {
                        r#type:"checkbox",
                        checked:fields.correct,
                        onchange:move |event| {draft.write().correct=event.checked();},
                    }
                    "Correct answer"
                }
                if fields.correct && !previous && snapshot.state.answers.iter().any(|row|row.correct) {
                    small {"This replaces the previous correct answer."}
                }
            }
        },
    }
}
