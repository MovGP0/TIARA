use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Deserialize, Serialize)]
struct Row {
    time: String,
    level: String,
}

impl Row {
    fn initial() -> Self {
        Self {
            time: "0".into(),
            level: "low".into(),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sequence {
    rows: Vec<Row>,
    levels: Vec<(String, String)>,
    file_name: String,
    repeat: bool,
    row_text: String,
}

enum RowEvent {
    Time(usize, String),
    Level(usize, String),
    Insert(usize),
    Remove(usize),
    Add,
    RemoveLast,
    Clear,
}

#[derive(Serialize)]
enum PulseCommand {
    Change {
        rows: Vec<Row>,
        focus: Option<usize>,
    },
    Load,
    Save,
    Repeat(bool),
    RowText(String),
}

fn change(mut rows: Vec<Row>, event: RowEvent) -> PulseCommand {
    let focus = match event {
        RowEvent::Time(index, text) => {
            rows[index].time = text;
            None
        }
        RowEvent::Level(index, level) => {
            rows[index].level = level;
            None
        }
        RowEvent::Insert(index) => {
            let level = if rows[index].level == "low" {
                "high"
            } else {
                "low"
            };
            rows.insert(
                index + 1,
                Row {
                    time: String::new(),
                    level: level.into(),
                },
            );
            Some(index + 1)
        }
        RowEvent::Remove(index) => {
            rows.remove(index);
            Some(index.min(rows.len().saturating_sub(1)))
        }
        // PsgForm.AddNew appends an editable zero/low point.
        RowEvent::Add => {
            rows.push(Row::initial());
            Some(rows.len() - 1)
        }
        RowEvent::RemoveLast => {
            if rows.len() > 1 {
                rows.pop();
            }
            Some(0)
        }
        RowEvent::Clear => {
            rows = vec![Row::initial()];
            Some(0)
        }
    };
    PulseCommand::Change { rows, focus }
}

crate::instrument_view!(PulseSequence, Sequence, PulseCommand, render);

fn render(view: &Sequence, send: Callback<PulseCommand>) -> Element {
    let current = use_context::<Signal<Sequence>>();
    let edit = use_callback(move |event| {
        let rows = current.peek().rows.clone();
        send.call(change(rows, event));
    });
    rsx! {
        section { class: "pulse-sequence",
            h3 { "Pulse sequence" }
            p {
                "Row 1 sets the default level. Row 2 can start at zero. "
                if view.repeat { "Each following time must be later than the previous one." }
                else { "If several rows have the same time, the last level applies." }
                " Enter 200u for 200 µs."
            }
            {table(view, edit)}
            div { class: "pulse-actions",
                button {
                    r#type: "button",
                    onclick: move |_| edit.call(RowEvent::Add),
                    "Add New"
                }
                button {
                    r#type: "button",
                    disabled: view.rows.len() <= 1,
                    onclick: move |_| edit.call(RowEvent::RemoveLast),
                    "Remove Last"
                }
                button {
                    r#type: "button",
                    onclick: move |_| edit.call(RowEvent::Clear),
                    "Clear"
                }
                span { class: "toolbar-spacer" }
                button {
                    r#type: "button",
                    onclick: move |_| send.call(PulseCommand::Load),
                    "Load…"
                }
                button {
                    r#type: "button",
                    onclick: move |_| send.call(PulseCommand::Save),
                    "Save As…"
                }
            }
            if !view.file_name.is_empty() {
                output { class: "pulse-file", "{view.file_name}" }
            }
            div { class: "pulse-repeat",
                label {
                    input {
                        r#type: "checkbox",
                        checked: view.repeat,
                        onchange: move |event| send.call(PulseCommand::Repeat(event.checked())),
                    }
                    " Repeat"
                }
                label { "From row "
                    input {
                        "aria-label": "Repeat from row",
                        inputmode: "numeric",
                        disabled: !view.repeat,
                        value: "{view.row_text}",
                        maxlength: 10,
                        oninput: move |event| send.call(PulseCommand::RowText(event.value())),
                    }
                }
            }
            if view.repeat {
                p { "After the last row, playback loops from the selected row. The circuit stores this setting. PSG files store only the rows." }
            }
        }
    }
}

fn table(view: &Sequence, edit: Callback<RowEvent>) -> Element {
    rsx! {
        div { class: "pulse-rows",
            table { "aria-label": "Pulse sequence",
                thead {
                    tr {
                        for heading in ["Row", "Time (s)", "Level", "Actions"] {
                            th { scope: "col", "{heading}" }
                        }
                    }
                }
                tbody {
                    for (index, row) in view.rows.iter().enumerate() {
                        tr { key: "{index}",
                            th { scope: "row", "{index + 1}" }
                            td {
                                input {
                                    "aria-label": "Time for row {index + 1}",
                                    value: "{row.time}",
                                    maxlength: 256,
                                    readonly: index == 0,
                                    oninput: move |event| edit.call(RowEvent::Time(index, event.value())),
                                }
                            }
                            td {
                                select {
                                    "aria-label": "Level for row {index + 1}",
                                    value: "{row.level}",
                                    onchange: move |event| edit.call(RowEvent::Level(index, event.value())),
                                    for (level, label) in &view.levels {
                                        option {
                                            value: "{level}",
                                            selected: *level == row.level,
                                            "{label}"
                                        }
                                    }
                                }
                            }
                            td {
                                button {
                                    r#type: "button",
                                    "aria-label": "Insert after row {index + 1}",
                                    onclick: move |_| edit.call(RowEvent::Insert(index)),
                                    "Insert"
                                }
                                button {
                                    r#type: "button",
                                    "aria-label": "Remove row {index + 1}",
                                    disabled: index == 0,
                                    onclick: move |_| edit.call(RowEvent::Remove(index)),
                                    "Remove"
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
