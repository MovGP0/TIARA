use super::focus;
use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::{Deserialize, Serialize};
use wasm_bindgen::JsCast;

crate::instrument_view!(SpiceCommandEditor, Snapshot, EditorCommand, render);

#[derive(Clone, Default, Deserialize, Serialize)]
struct Row {
    command: String,
    value: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Annotation {
    Add,
    Update,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    temporary: bool,
    native_annotation: Option<Annotation>,
    rows: Vec<Row>,
    syntax_hints: Vec<(String, String)>,
    busy: bool,
    checked: bool,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
struct Permissions {
    accept: bool,
    place: bool,
    label: &'static str,
}

impl Snapshot {
    fn permissions(&self) -> Permissions {
        let update = self.temporary && self.native_annotation == Some(Annotation::Update);
        let accept = !self.temporary || update;
        Permissions {
            accept,
            place: accept || self.native_annotation == Some(Annotation::Add),
            label: if update {
                "Update on schematic"
            } else {
                "Add to schematic"
            },
        }
    }

    fn instructions(&self, permissions: Permissions) -> Element {
        let populated = self
            .rows
            .iter()
            .any(|row| !row.command.is_empty() || !row.value.is_empty());
        rsx! {
            p {
                if permissions.place {
                    "Execute runs these commands once without changing the schematic. "
                    if permissions.accept {
                        "Choose Update on schematic or OK to edit the existing SPICE note."
                    } else {
                        "Choose Add to schematic to attach the commands as a SPICE note."
                    }
                    " Save the TSC file to keep the note."
                } else {
                    "These commands run once. "
                    if populated { "The draft comes from the schematic’s SPICE note. " }
                    "TIARA cannot add or edit SPICE notes on this sheet."
                }
            }
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "lowercase")]
enum Run {
    Check,
    Execute,
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum EditorCommand {
    DraftEvent {
        rows: Vec<Row>,
        permissions: Permissions,
    },
    RunCommand {
        operation: Run,
    },
}

enum Edit {
    Command(usize, String),
    Value(usize, String),
    Add,
    Delete,
}

struct Draft {
    rows: Vec<Row>,
    selected: usize,
}

impl Draft {
    fn new(snapshot: &Snapshot) -> Self {
        let mut rows = snapshot.rows.clone();
        if rows.is_empty() {
            rows.push(Row::default());
        }
        Self { rows, selected: 0 }
    }

    fn edit(&mut self, change: Edit) {
        match change {
            Edit::Command(index, command) => self.rows[index].command = command,
            Edit::Value(index, value) => self.rows[index].value = value,
            Edit::Add => self.rows.push(Row::default()),
            Edit::Delete => {
                self.rows.pop();
                if self.rows.is_empty() {
                    self.rows.push(Row::default());
                }
                self.selected = self.selected.min(self.rows.len() - 1);
            }
        }
    }

    fn choices<'a>(&'a self, snapshot: &'a Snapshot) -> impl Iterator<Item = &'a str> {
        let current = &self.rows[self.selected].command;
        snapshot
            .syntax_hints
            .iter()
            .map(|(command, _)| command.as_str())
            .filter(|command| {
                !self
                    .rows
                    .iter()
                    .any(|row| row.command.eq_ignore_ascii_case(command))
            })
            .chain((!current.is_empty()).then_some(current.as_str()))
    }
}

fn grid(mut draft: Signal<Draft>, edit: Callback<Edit>, busy: bool) -> Element {
    let values = draft.read();
    rsx! {
        div {
            class: "spice-command-grid",
            table {
                thead {
                    tr {
                        th { scope: "col", "Command" }
                        th { scope: "col", "Value" }
                    }
                }
                tbody {
                    for (index, row) in values.rows.iter().enumerate() {
                        tr {
                            key: "{index}",
                            class: (index == values.selected).then_some("selected"),
                            td {
                                input {
                                    "data-spice-command": "true",
                                    aria_label: "Command {index + 1}",
                                    value: "{row.command}",
                                    spellcheck: "false",
                                    disabled: busy,
                                    onmounted: move |event| if index == 0 { focus(event); },
                                    onfocus: move |_| draft.write().selected = index,
                                    oninput: move |event| edit.call(Edit::Command(index, event.value())),
                                }
                            }
                            td {
                                input {
                                    aria_label: "Value {index + 1}",
                                    value: "{row.value}",
                                    spellcheck: "false",
                                    disabled: busy,
                                    onfocus: move |_| draft.write().selected = index,
                                    oninput: move |event| edit.call(Edit::Value(index, event.value())),
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn render(snapshot: &Snapshot, send: Callback<EditorCommand>) -> Element {
    let permissions = snapshot.permissions();
    let mut draft = use_signal(|| Draft::new(snapshot));
    let publish = move |values: &Draft| {
        send.call(EditorCommand::DraftEvent {
            rows: values.rows.clone(),
            permissions,
        });
    };
    use_effect(move || publish(&draft.peek()));
    let edit = use_callback(move |change| {
        let mut values = draft.write();
        values.edit(change);
        publish(&values);
    });
    let values = draft.read();
    let selected = values.selected;
    let current = &values.rows[selected].command;
    let hint = snapshot
        .syntax_hints
        .iter()
        .find(|(command, _)| current.eq_ignore_ascii_case(command))
        .map(|(_, hint)| hint)
        .filter(|hint| !hint.is_empty());
    rsx! {
        if snapshot.temporary { {snapshot.instructions(permissions)} }
        div {
            class: "spice-command-controls",
            label {
                class: "dialog-field",
                "Choose command"
                select {
                    value: "",
                    disabled: snapshot.busy,
                    onchange: move |event| {
                        edit.call(Edit::Command(selected, event.value()));
                        if let Some(select) = event.as_web_event().target()
                            .and_then(|target| target.dyn_into::<web_sys::HtmlSelectElement>().ok())
                        {
                            select.set_value("");
                        }
                    },
                    option {
                        value: "",
                        disabled: true,
                        selected: true,
                        "Command for row {selected + 1}"
                    }
                    for command in values.choices(snapshot) {
                        option {
                            value: command,
                            "{command}"
                        }
                    }
                }
            }
            button {
                r#type: "button",
                disabled: snapshot.busy,
                onclick: move |_| edit.call(Edit::Add),
                "Add"
            }
            button {
                r#type: "button",
                disabled: snapshot.busy,
                onclick: move |_| edit.call(Edit::Delete),
                "Delete"
            }
        }
        {grid(draft, edit, snapshot.busy)}
        if let Some(hint) = hint {
            output {
                class: "spice-command-hint",
                aria_live: "polite",
                "{hint}"
            }
        }
        div {
            class: "spice-command-controls",
            aria_label: "SPICE processing",
            button {
                r#type: "button",
                disabled: snapshot.busy,
                onclick: move |_| send.call(EditorCommand::RunCommand { operation: Run::Check }),
                "Syntax check"
            }
            button {
                r#type: "button",
                disabled: snapshot.busy,
                onclick: move |_| send.call(EditorCommand::RunCommand { operation: Run::Execute }),
                "Execute"
            }
        }
        if snapshot.checked {
            output {
                aria_live: "polite",
                "Syntax check passed."
            }
        }
    }
}
