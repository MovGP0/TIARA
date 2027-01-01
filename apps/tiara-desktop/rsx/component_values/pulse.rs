use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Deserialize, Serialize, PartialEq, Eq)]
pub(super) struct Row {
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

#[derive(Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(super) struct Pulse {
    pub rows: Vec<Row>,
    pub repeat_from: usize,
}

pub(super) struct Sequence {
    pub rows: Vec<Row>,
    pub file_name: String,
    repeat: bool,
    row_text: String,
}

impl Sequence {
    pub fn new(source: &Pulse) -> Self {
        Self {
            rows: source.rows.clone(),
            file_name: String::new(),
            repeat: source.repeat_from != 0,
            row_text: source.repeat_from.max(1).to_string(),
        }
    }

    pub fn changes(&self, source: &Pulse) -> Result<Option<Pulse>, &'static str> {
        let repeat_from = if self.repeat {
            self.row_text
                .parse::<usize>()
                .ok()
                .filter(|&n| {
                    self.row_text.bytes().all(|c| c.is_ascii_digit())
                        && n > 0
                        && n < self.rows.len()
                })
                .ok_or("Repeat from row must be a whole row number before the last row.")?
        } else {
            0
        };
        Ok(
            (repeat_from != source.repeat_from || self.rows != source.rows).then(|| Pulse {
                rows: self.rows.clone(),
                repeat_from,
            }),
        )
    }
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

fn change(rows: &mut Vec<Row>, event: RowEvent) -> Option<usize> {
    match event {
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
            rows.clear();
            rows.push(Row::initial());
            Some(0)
        }
    }
}

use super::{Editor, PropertyCommand};

pub(super) fn render(view: &Sequence, levels: &[(String, String)], editor: Editor) -> Element {
    let edit = move |event| {
        let mut draft = editor.draft;
        let focus = draft
            .write()
            .pulse
            .as_mut()
            .and_then(|pulse| change(&mut pulse.rows, event));
        editor.send.call(PropertyCommand::Changed { focus });
    };
    let send = editor.send;
    rsx! {
        section { class: "pulse-sequence",
            h3 { "Pulse sequence" }
            p {
                "Row 1 sets the default level. Row 2 can start at zero. "
                if view.repeat { "Each following time must be later than the previous one." }
                else { "If several rows have the same time, the last level applies." }
                " Enter 200u for 200 µs."
            }
            {table(view, levels, edit)}
            div { class: "pulse-actions",
                button {
                    r#type: "button",
                    onclick: move |_| edit(RowEvent::Add),
                    "Add New"
                }
                button {
                    r#type: "button",
                    disabled: view.rows.len() <= 1,
                    onclick: move |_| edit(RowEvent::RemoveLast),
                    "Remove Last"
                }
                button {
                    r#type: "button",
                    onclick: move |_| edit(RowEvent::Clear),
                    "Clear"
                }
                span { class: "toolbar-spacer" }
                button {
                    r#type: "button",
                    onclick: move |_| send.call(PropertyCommand::Load),
                    "Load…"
                }
                button {
                    r#type: "button",
                    onclick: move |_| send.call(PropertyCommand::Save(editor.draft.peek().pulse.as_ref().map_or_else(Vec::new,|pulse|pulse.rows.clone()))),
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
                        onchange: move |event| editor.edit(|draft| { if let Some(pulse)=&mut draft.pulse {pulse.repeat=event.checked();} }),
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
                        oninput: move |event| editor.edit(|draft| { if let Some(pulse)=&mut draft.pulse {pulse.row_text=event.value();} }),
                    }
                }
            }
            if view.repeat {
                p { "After the last row, playback loops from the selected row. The circuit stores this setting. PSG files store only the rows." }
            }
        }
    }
}

fn table(
    view: &Sequence,
    levels: &[(String, String)],
    edit: impl Fn(RowEvent) + Copy + 'static,
) -> Element {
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
                                    oninput: move |event| edit(RowEvent::Time(index, event.value())),
                                }
                            }
                            td {
                                select {
                                    "aria-label": "Level for row {index + 1}",
                                    value: "{row.level}",
                                    onchange: move |event| edit(RowEvent::Level(index, event.value())),
                                    for (level, label) in levels {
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
                                    onclick: move |_| edit(RowEvent::Insert(index)),
                                    "Insert"
                                }
                                button {
                                    r#type: "button",
                                    "aria-label": "Remove row {index + 1}",
                                    disabled: index == 0,
                                    onclick: move |_| edit(RowEvent::Remove(index)),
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
