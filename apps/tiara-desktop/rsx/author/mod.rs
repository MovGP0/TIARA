use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Deserialize, Serialize)]
struct TaskSet {
    title: String,
    tasks: Vec<Task>,
}

// Empty numeric inputs round-trip as null until the author supplies a value.
#[derive(Clone, Deserialize, Serialize)]
struct Task {
    name: String,
    prompt: String,
    file: String,
    version: Option<f64>,
    points: Option<f64>,
    advisor: bool,
    kind: Kind,
}

#[derive(Clone, Deserialize, Serialize)]
struct Measurement {
    value: Option<f64>,
    unit: String,
    tolerance: Option<f64>,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Faults {
    #[serde(skip_serializing_if = "Option::is_none")]
    random: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[serde(rename = "faultsEnabled")]
    enabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    locked: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    editing: Option<bool>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum Kind {
    Choice,
    Dc(Measurement),
    Ac {
        #[serde(flatten)]
        measurement: Measurement,
        phase: Option<f64>,
    },
    Troubleshooting(Faults),
}

const KINDS: [(&str, &str); 4] = [
    ("choice", "Multiple choice"),
    ("dc", "DC"),
    ("ac", "AC"),
    ("troubleshooting", "Troubleshooting"),
];

impl Kind {
    const fn description(&self) -> (&'static str, &'static str) {
        match self {
            Self::Choice => KINDS[0],
            Self::Dc(_) => KINDS[1],
            Self::Ac { .. } => KINDS[2],
            Self::Troubleshooting(_) => KINDS[3],
        }
    }

    const fn measurement(&self) -> Option<&Measurement> {
        match self {
            Self::Dc(answer)
            | Self::Ac {
                measurement: answer,
                ..
            } => Some(answer),
            _ => None,
        }
    }

    fn switch(&mut self, next: &str) {
        let measurement = || {
            self.measurement().cloned().unwrap_or_else(|| Measurement {
                value: None,
                unit: "V".into(),
                tolerance: Some(1.0),
            })
        };
        *self = match next {
            "dc" => Self::Dc(measurement()),
            "ac" => Self::Ac {
                measurement: measurement(),
                phase: Some(0.0),
            },
            "troubleshooting" => Self::Troubleshooting(Faults::default()),
            _ => Self::Choice,
        };
    }

    const fn random(&self) -> bool {
        matches!(
            self,
            Self::Troubleshooting(Faults {
                random: Some(true),
                ..
            })
        )
    }
}

impl Task {
    fn incomplete(&self) -> Option<&'static str> {
        if self.name.trim().is_empty() || self.prompt.trim().is_empty() {
            return Some("Enter a name and a question.");
        }
        if self.file.is_empty() {
            return Some("Choose a saved circuit.");
        }
        if !self
            .version
            .is_some_and(|version| version.fract() == 0.0 && version >= 0.0)
            || (self.version == Some(0.0)
                && matches!(self.kind, Kind::Troubleshooting(_))
                && !self.kind.random())
        {
            return Some("Choose a valid circuit version.");
        }
        if !self
            .points
            .is_some_and(|points| points.fract() == 0.0 && (1.0..=1000.0).contains(&points))
        {
            return Some("Assign 1 to 1000 points.");
        }
        if let Some(answer) = self.kind.measurement() {
            if answer.value.is_none()
                || matches!(self.kind, Kind::Ac { phase: None, .. })
                || (matches!(self.kind, Kind::Ac { .. })
                    && answer.value.is_some_and(|value| value < 0.0))
            {
                return Some("Enter the expected answer.");
            }
            if !answer
                .tolerance
                .is_some_and(|value| (0.0..=100.0).contains(&value))
            {
                return Some("Enter a tolerance from 0 to 100%.");
            }
        }
        None
    }
}

#[derive(Clone, Deserialize)]
struct Picked {
    file: String,
    versions: Vec<u32>,
}

#[derive(Deserialize)]
struct Snapshot {
    token: String,
    folder: Option<String>,
    picked: Option<Picked>,
    draft: TaskSet,
    dirty: bool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "lowercase")]
enum AuthorCommand {
    Close,
    Load,
    Reset,
    Browse,
    Start,
    Save(TaskSet),
    Change(TaskSet),
}

crate::instrument_view!(LessonAuthor, Snapshot, AuthorCommand, render);

#[derive(Clone, Copy)]
struct Editor {
    draft: Signal<TaskSet>,
    selected: Signal<usize>,
    send: Callback<AuthorCommand>,
}

impl Editor {
    fn change(mut self, edit: impl FnOnce(&mut TaskSet)) {
        let mut set = self.draft.write();
        edit(&mut set);
        self.send.call(AuthorCommand::Change(set.clone()));
    }

    fn update(self, edit: impl FnOnce(&mut Task)) {
        let index = *self.selected.peek();
        self.change(|set| {
            if let Some(task) = set.tasks.get_mut(index) {
                edit(task);
            }
        });
    }

    fn measure(self, edit: impl FnOnce(&mut Measurement)) {
        self.update(|task| {
            if let Kind::Dc(answer)
            | Kind::Ac {
                measurement: answer,
                ..
            } = &mut task.kind
            {
                edit(answer);
            }
        });
    }

    fn add(mut self) {
        let selected = *self.selected.peek();
        self.change(|set| {
            let index = set.tasks.len();
            let previous = set.tasks.get(selected);
            set.tasks.push(Task {
                name: format!("Task {}", index + 1),
                file: previous.map_or_else(String::new, |task| task.file.clone()),
                version: previous.and_then(|task| task.version).or(Some(0.0)),
                points: Some(10.0),
                advisor: true,
                prompt: String::new(),
                kind: Kind::Choice,
            });
            self.selected.set(index);
        });
    }

    fn reorder(mut self, to: usize) {
        let from = *self.selected.peek();
        self.change(|set| set.tasks.swap(from, to));
        self.selected.set(to);
    }

    fn remove(mut self) {
        let index = *self.selected.peek();
        self.change(|set| {
            set.tasks.remove(index);
            self.selected
                .set(index.min(set.tasks.len().saturating_sub(1)));
        });
    }
}

type Versions = BTreeMap<String, Vec<u32>>;

fn use_editor(snapshot: &Snapshot, send: Callback<AuthorCommand>) -> (Editor, Signal<Versions>) {
    let mut draft = use_signal(|| snapshot.draft.clone());
    let selected = use_signal(|| 0);
    let mut known = use_signal(Versions::new);
    let editor = Editor {
        draft,
        selected,
        send,
    };
    // Parent edits echo the current token. Only a native reply can replace the
    // local draft, and picking a circuit patches just the selected task.
    let mut picked = snapshot.picked.clone();
    let mut saved = (!snapshot.dirty && picked.is_none()).then(|| snapshot.draft.clone());
    use_effect(use_reactive((&snapshot.token,), move |_| {
        if let Some(Picked { file, versions }) = picked.take() {
            editor.update(|task| {
                if !versions
                    .iter()
                    .any(|&value| Some(f64::from(value)) == task.version)
                {
                    task.version = Some(0.0);
                }
                task.file.clone_from(&file);
            });
            known.write().insert(file, versions);
        } else if let Some(set) = saved.take() {
            draft.set(set);
        }
    }));
    (editor, known)
}

fn render(snapshot: &Snapshot, send: Callback<AuthorCommand>) -> Element {
    let (editor, known) = use_editor(snapshot, send);
    let Editor {
        draft, selected, ..
    } = editor;
    let set = draft.read();
    let invalid = set
        .tasks
        .iter()
        .enumerate()
        .find_map(|(index, task)| task.incomplete().map(|message| (index + 1, message)));
    let disabled = set.title.trim().is_empty() || set.tasks.is_empty() || invalid.is_some();
    let total: f64 = set.tasks.iter().filter_map(|task| task.points).sum();
    let current = *selected.read();
    rsx! {
        header {
            h2 {
                "Task sets"
                if snapshot.dirty { small { " · Unsaved changes" } }
            }
            button {
                onclick: move |_| send.call(AuthorCommand::Reset),
                "New"
            }
            button {
                onclick: move |_| send.call(AuthorCommand::Load),
                span { "data-rsx-slot": "open" }
                "Open…"
            }
            button {
                disabled,
                onclick: move |_| send.call(AuthorCommand::Save(draft.peek().clone())),
                span { "data-rsx-slot": "save" }
                "Save as…"
            }
            button {
                "aria-label": "Close task sets",
                onclick: move |_| send.call(AuthorCommand::Close),
                "×"
            }
        }
        div {
            class: "lesson-columns",
            {sidebar(&set, current, editor)}
            if let Some(task) = set.tasks.get(current) {
                {task_editor(task, current, set.tasks.len(), known.read().get(&task.file).map(Vec::as_slice), snapshot, editor)}
            } else {
                div {
                    class: "lesson-pad lesson-empty",
                    span { "data-rsx-slot": "library" }
                    h3 { "Create a task set" }
                    p { "Enter a title and add a task. Link each question to a saved TIARA circuit and choose a version from Exam Manager." }
                    p {
                        class: "lesson-muted",
                        "To use an existing set, open a .tiara-exam file."
                    }
                }
            }
        }
        footer {
            strong { "{total} points" }
            if let Some((number, message)) = invalid { small { "Task {number} · {message}" } }
            span { class: "toolbar-spacer" }
            button {
                class: "primary",
                disabled,
                onclick: move |_| send.call(AuthorCommand::Start),
                span { "data-rsx-slot": "run" }
                "Start session…"
            }
        }
    }
}

fn sidebar(set: &TaskSet, current: usize, editor: Editor) -> Element {
    let count = set.tasks.len();
    let mut selected = editor.selected;
    rsx! {
        section {
            class: "lesson-sidebar",
            "aria-label": "Task order",
            div {
                class: "lesson-pad",
                label {
                    "Set title"
                    input {
                        "data-lesson-focus": "",
                        value: "{set.title}",
                        onmounted: move |event| async move { let _ = event.set_focus(true).await; },
                        oninput: move |event| editor.change(|draft| draft.title = event.value())
                    }
                }
                div {
                    class: "lesson-row",
                    h3 { "Tasks" }
                    span { class: "toolbar-spacer" }
                    small { "{count} / 15" }
                }
            }
            ol {
                class: "lesson-task-list",
                for (index, item) in set.tasks.iter().enumerate() {
                    li {
                        key: "{index}",
                        button {
                            "aria-current": current == index,
                            onclick: move |_| selected.set(index),
                            span { "{index + 1}" }
                            span {
                                if item.name.is_empty() { "Untitled" } else { "{item.name}" }
                                small { "{item.kind.description().1} · {item.points.unwrap_or_default()} pts" }
                            }
                        }
                    }
                }
            }
            div {
                class: "lesson-pad",
                button {
                    disabled: count >= 15,
                    onclick: move |_| editor.add(),
                    "Add task"
                }
                if count > 0 {
                    div {
                        class: "lesson-row",
                        button {
                            disabled: current == 0,
                            onclick: move |_| editor.reorder(current - 1),
                            "Move up"
                        }
                        button {
                            disabled: current + 1 == count,
                            onclick: move |_| editor.reorder(current + 1),
                            "Move down"
                        }
                    }
                }
            }
        }
    }
}

fn numeric(text: &str) -> Option<f64> {
    text.parse::<f64>().ok().filter(|value| value.is_finite())
}

fn display(value: Option<f64>) -> String {
    value.map_or_else(String::new, |number| number.to_string())
}

fn task_editor(
    task: &Task,
    current: usize,
    count: usize,
    versions: Option<&[u32]>,
    snapshot: &Snapshot,
    editor: Editor,
) -> Element {
    let (kind, _) = task.kind.description();
    rsx! {
        section {
            class: "lesson-pad",
            "aria-label": "Task editor",
            div {
                class: "lesson-row",
                h3 { "Task {current + 1} of {count}" }
                span { class: "toolbar-spacer" }
                button {
                    onclick: move |_| editor.remove(),
                    "Remove task"
                }
            }
            div {
                class: "lesson-row",
                label {
                    "Task name"
                    input {
                        value: "{task.name}",
                        maxlength: "30",
                        oninput: move |event| editor.update(|item| item.name = event.value())
                    }
                }
                label {
                    "Type"
                    select {
                        value: kind,
                        onchange: move |event| editor.update(|item| item.kind.switch(&event.value())),
                        for (id, title) in KINDS {
                            option {
                                value: id,
                                selected: kind == id,
                                "{title}"
                            }
                        }
                    }
                }
                label {
                    "Points"
                    input {
                        r#type: "number",
                        min: "1",
                        max: "1000",
                        value: display(task.points),
                        oninput: move |event| editor.update(|item| item.points = numeric(&event.value()))
                    }
                }
            }
            label {
                "Question"
                textarea {
                    rows: "3",
                    value: "{task.prompt}",
                    oninput: move |event| editor.update(|item| item.prompt = event.value())
                }
            }
            {source(task, versions, snapshot.folder.as_deref(), editor)}
            {match &task.kind {
                Kind::Choice => rsx! { small { "Select a version with at least two answers and one correct choice in Exam Manager." } },
                Kind::Troubleshooting(options) => faults(options, editor),
                Kind::Dc(answer) => measurement(answer, None, editor),
                Kind::Ac { measurement: answer, phase } => measurement(answer, Some(&display(*phase)), editor),
            }}
            label {
                class: "lesson-check",
                input {
                    r#type: "checkbox",
                    checked: task.advisor,
                    onchange: move |event| editor.update(|item| item.advisor = event.checked())
                }
                "Allow Advisor hints from this version"
            }
        }
    }
}

fn source(task: &Task, versions: Option<&[u32]>, folder: Option<&str>, editor: Editor) -> Element {
    rsx! {
        div {
            class: "lesson-row lesson-source",
            div {
                class: "lesson-file",
                label {
                    r#for: "lesson-file",
                    "Circuit"
                }
                div {
                    class: "lesson-row",
                    input {
                        id: "lesson-file",
                        value: "{task.file}",
                        placeholder: "Choose a saved .tsm",
                        readonly: true
                    }
                    button {
                        onclick: move |_| editor.send.call(AuthorCommand::Browse),
                        "Browse…"
                    }
                }
            }
            if task.kind.random() {
                label {
                    "Version"
                    select {
                        disabled: true,
                        value: "random",
                        option {
                            value: "random",
                            "Random"
                        }
                    }
                }
            } else if let Some(choices) = versions {
                label {
                    "Version"
                    select {
                        value: display(task.version),
                        onchange: move |event| editor.update(|item| item.version = numeric(&event.value())),
                        for &version in choices {
                            option {
                                value: "{version}",
                                selected: Some(f64::from(version)) == task.version,
                                if version == 0 { "Original" } else { "Version {version}" }
                            }
                        }
                    }
                }
            } else {
                label {
                    "Version (0 for original)"
                    input {
                        r#type: "number",
                        min: "0",
                        disabled: task.file.is_empty(),
                        value: display(task.version),
                        oninput: move |event| editor.update(|item| item.version = numeric(&event.value()))
                    }
                }
            }
        }
        small {
            if let Some(name) = folder.filter(|name| !name.is_empty()) {
                "Circuit folder · {name}"
            } else {
                "The first saved circuit sets the folder for links in this task set."
            }
        }
    }
}

fn measurement(answer: &Measurement, phase: Option<&str>, editor: Editor) -> Element {
    rsx! {
        div {
            class: "lesson-row",
            label {
                if phase.is_some() { "Peak amplitude" } else { "Expected value" }
                input {
                    r#type: "number",
                    step: "any",
                    min: phase.is_some().then_some("0"),
                    value: display(answer.value),
                    oninput: move |event| editor.measure(|item| item.value = numeric(&event.value()))
                }
            }
            label {
                "Unit"
                select {
                    value: "{answer.unit}",
                    onchange: move |event| editor.measure(|item| item.unit = event.value()),
                    for unit in crate::lesson::UNITS {
                        option {
                            value: unit,
                            selected: unit == answer.unit,
                            "{unit}"
                        }
                    }
                }
            }
            if let Some(value) = phase {
                label {
                    "Phase (°)"
                    input {
                        r#type: "number",
                        step: "any",
                        value: "{value}",
                        oninput: move |event| editor.update(|item| {
                            if let Kind::Ac { phase, .. } = &mut item.kind {
                                *phase = numeric(&event.value());
                            }
                        })
                    }
                }
            }
            label {
                "Tolerance (%)"
                input {
                    r#type: "number",
                    min: "0",
                    max: "100",
                    step: "any",
                    value: display(answer.tolerance),
                    oninput: move |event| editor.measure(|item| item.tolerance = numeric(&event.value()))
                }
            }
        }
        if phase.is_some() { small { "The tolerance also sets the allowed phase error in degrees." } }
    }
}

#[derive(Clone, Copy)]
enum FaultSetting {
    Random,
    Enabled,
    Locked,
    Editing,
}

fn fault_check(
    setting: FaultSetting,
    checked: bool,
    label: &'static str,
    editor: Editor,
) -> Element {
    rsx! {
        label {
            class: "lesson-check",
            input {
                r#type: "checkbox",
                checked,
                onchange: move |event| editor.update(|task| {
                    let Kind::Troubleshooting(options) = &mut task.kind else { return; };
                    let next = Some(event.checked());
                    match setting {
                        FaultSetting::Random => {
                            options.random = next;
                            if !task.version.is_some_and(|v| v.fract() == 0.0 && v > 0.0) {
                                task.version = Some(0.0);
                            }
                        }
                        FaultSetting::Enabled => options.enabled = next,
                        FaultSetting::Locked => options.locked = next,
                        FaultSetting::Editing => options.editing = next,
                    }
                })
            }
            "{label}"
        }
    }
}

fn faults(options: &Faults, editor: Editor) -> Element {
    let random = options.random.unwrap_or_default();
    rsx! {
        fieldset {
            class: "lesson-fault-settings",
            legend { "Troubleshooting" }
            {fault_check(FaultSetting::Random, random, "Random fault version per attempt", editor)}
            small {
                if random {
                    "Each student keeps the same fault version when returning to this task."
                } else {
                    "Choose a numbered version with faults in Exam Manager."
                }
            }
            div {
                class: "lesson-row",
                {fault_check(FaultSetting::Enabled, options.enabled.unwrap_or(true), "Enable faults at start", editor)}
                {fault_check(FaultSetting::Locked, options.locked.unwrap_or(true), "Lock fault switch", editor)}
            }
            {fault_check(FaultSetting::Editing, options.editing.unwrap_or_default(), "Allow meters, wires and component replacement", editor)}
        }
    }
}
