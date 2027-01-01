mod component_changes;

use component_changes::{ComponentChange, table_view};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(DesignToolDialog, Snapshot, DesignCommand, render);

#[derive(Clone, Default, Deserialize, Serialize)]
struct Input {
    name: String,
    value: String,
    min: String,
    max: String,
}

#[derive(Clone, Deserialize, Serialize)]
struct Procedure {
    title: String,
    inputs: Vec<Input>,
    code: String,
}

#[derive(Deserialize)]
struct Preview {
    changes: Vec<ComponentChange>,
    code: String,
}

#[derive(Deserialize)]
struct Snapshot {
    revision: usize,
    original: Procedure,
    procedure: Procedure,
    preview: Option<Preview>,
    applied: bool,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum DesignCommand {
    Edit { procedure: Procedure },
    Format,
}

#[derive(Clone, Copy, PartialEq)]
enum Column {
    Name,
    Value,
    Min,
    Max,
}

impl Column {
    const fn label(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Value => "value",
            Self::Min => "min",
            Self::Max => "max",
        }
    }

    const fn read(self, row: &Input) -> &str {
        match self {
            Self::Name => row.name.as_str(),
            Self::Value => row.value.as_str(),
            Self::Min => row.min.as_str(),
            Self::Max => row.max.as_str(),
        }
    }

    fn set(self, row: &mut Input, value: String) {
        match self {
            Self::Name => row.name = value,
            Self::Value => row.value = value,
            Self::Min => row.min = value,
            Self::Max => row.max = value,
        }
    }
}

enum Edit {
    Title(String),
    Code(String),
    Cell(usize, Column, String),
    Add,
    Delete(usize),
    Restore,
}

struct Draft {
    revision: usize,
    procedure: Procedure,
    focus: Option<(usize, Column)>,
}

impl Draft {
    fn new(view: &Snapshot) -> Self {
        Self {
            revision: view.revision,
            procedure: view.procedure.clone(),
            focus: (!view.procedure.inputs.is_empty()).then_some((0, Column::Value)),
        }
    }

    fn update(&mut self, edit: Edit, view: &Snapshot) {
        // Only a successful Run advances this revision. Preview and format
        // changes must leave the raw text and the active input intact.
        if self.revision != view.revision {
            self.revision = view.revision;
            self.procedure.clone_from(&view.procedure);
        }
        self.focus = None;
        let procedure = &mut self.procedure;
        match edit {
            Edit::Title(value) => procedure.title = value,
            Edit::Code(value) => procedure.code = value,
            Edit::Add => {
                self.focus = Some((procedure.inputs.len(), Column::Name));
                procedure.inputs.push(Input::default());
            }
            Edit::Delete(index) => {
                procedure.inputs.remove(index);
            }
            Edit::Restore => procedure.clone_from(&view.original),
            Edit::Cell(index, column, value) => column.set(&mut procedure.inputs[index], value),
        }
    }
}

fn focus(event: MountedEvent) {
    spawn(async move {
        let _ = event.set_focus(true).await;
    });
}

fn render(view: &Snapshot, send: Callback<DesignCommand>) -> Element {
    let source = use_context::<Signal<Snapshot>>();
    let mut expanded = use_signal(|| view.original.code.trim().is_empty());
    let mut draft = use_signal(|| Draft::new(view));
    let edit = use_callback(move |action| {
        let procedure = {
            let mut next = draft.write();
            next.update(action, &source.peek());
            next.procedure.clone()
        };
        send.call(DesignCommand::Edit { procedure });
    });
    let local = draft.read();
    let (procedure, target) = if local.revision == view.revision {
        (&local.procedure, local.focus)
    } else {
        (&view.procedure, None)
    };
    let focus_title = procedure.inputs.is_empty();
    rsx! {
        label {
            "Title"
            input {
                class: "design-title",
                value: "{procedure.title}",
                onmounted: move |event| if focus_title { focus(event); },
                oninput: move |event| edit.call(Edit::Title(event.value())),
            }
        }
        div {
            class: "design-tools",
            h3 { "Input parameters" }
            button {
                r#type: "button",
                onclick: move |_| edit.call(Edit::Add),
                "Add Row"
            }
            button {
                r#type: "button",
                title: "Restore the procedure from when this dialog opened",
                onclick: move |_| edit.call(Edit::Restore),
                "Restore"
            }
        }
        {input_table(&procedure.inputs, target, edit)}
        div {
            class: "design-tools",
            h3 { "Design procedure" }
            button {
                r#type: "button",
                onclick: move |_| send.call(DesignCommand::Format),
                "Numerical format & Precisions…"
            }
            button {
                r#type: "button",
                aria_expanded: expanded().to_string(),
                onclick: move |_| expanded.toggle(),
                if expanded() { "Less" } else { "More" }
            }
        }
        if expanded() {
            textarea {
                aria_label: "Design procedure",
                spellcheck: "false",
                rows: "5",
                value: "{procedure.code}",
                oninput: move |event| edit.call(Edit::Code(event.value())),
            }
            p {
                "For a voltage divider, add a Vout input and use "
                code { "R2:=R1*Vout/(V1-Vout)" }
                "."
            }
        }
        if let Some(preview) = &view.preview {
            {preview_panel(preview, &procedure.code)}
        }
        p {
            role: "status",
            if view.applied {
                "Applied to the schematic. Use Undo in the editor to reverse this run."
            } else {
                "Run updates the schematic immediately. Save & Close stores the procedure without running it."
            }
        }
    }
}

fn input_table(inputs: &[Input], target: Option<(usize, Column)>, edit: Callback<Edit>) -> Element {
    if inputs.is_empty() {
        return rsx! {
            p { "Add a row for each adjustable value. Min and Max can use component names." }
        };
    }
    rsx! {
        div {
            class: "design-table",
            table {
                aria_label: "Input parameters",
                thead {
                    tr {
                        th { "Name" }
                        th { "Value" }
                        th { "Min" }
                        th { "Max" }
                        th { aria_label: "Actions" }
                    }
                }
                tbody {
                    for (index, row) in inputs.iter().enumerate() {
                        tr {
                            key: "{index}",
                            for column in [Column::Name, Column::Value, Column::Min, Column::Max] {
                                td {
                                    input {
                                        spellcheck: "false",
                                        autocomplete: "off",
                                        class: "design-{column.label()}",
                                        aria_label: "{column.label()} {index + 1}",
                                        value: "{column.read(row)}",
                                        onmounted: move |event| if target == Some((index, column)) { focus(event); },
                                        oninput: move |event| edit.call(Edit::Cell(index, column, event.value())),
                                    }
                                }
                            }
                            td {
                                button {
                                    r#type: "button",
                                    aria_label: "Delete Row {index + 1}",
                                    onclick: move |_| edit.call(Edit::Delete(index)),
                                    "Delete Row"
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn preview_panel(preview: &Preview, code: &str) -> Element {
    rsx! {
        section {
            class: "design-preview",
            aria_label: "Preview",
            h3 { "Proposed changes" }
            {table_view(&preview.changes)}
            if preview.code != code {
                details {
                    summary { "Updated annotations" }
                    pre { "{preview.code}" }
                }
            }
        }
    }
}
