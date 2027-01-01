use super::focus;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Deserialize, Serialize)]
struct Row {
    id: String,
    name: String,
    value: String,
    visible: bool,
}

#[derive(Deserialize)]
struct Reading {
    name: String,
    value: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    rows: Vec<Row>,
    locked_names: Vec<String>,
    can_apply: bool,
    can_place: Option<bool>,
    attached: Option<usize>,
    results: Option<Vec<Reading>>,
}

impl Snapshot {
    const fn visibility(&self) -> bool {
        if self.attached.is_some() {
            self.can_apply
        } else if let Some(place) = self.can_place {
            place
        } else {
            self.can_apply
        }
    }
}

#[derive(Serialize)]
struct RowsEvent {
    rows: Vec<Row>,
}

crate::instrument_view!(GlobalParametersDialog, Snapshot, RowsEvent, render);

struct Grid {
    rows: Vec<Row>,
    selected: usize,
    next: u32,
    focus_id: String,
}

impl Grid {
    fn insert(&mut self) {
        self.selected = (self.selected + 1).min(self.rows.len());
        let id = format!("new-{}", self.next);
        self.next += 1;
        self.rows.insert(
            self.selected,
            Row {
                id,
                name: String::new(),
                value: String::new(),
                visible: true,
            },
        );
        self.focus_id.clone_from(&self.rows[self.selected].id);
    }

    fn remove(&mut self) {
        if self.rows.len() > 1 {
            self.rows.remove(self.selected);
            self.next += 1;
            self.selected = self.selected.min(self.rows.len() - 1);
            self.focus_id.clone_from(&self.rows[self.selected].id);
        }
    }
}

#[derive(Clone, Copy)]
struct Table {
    grid: Signal<Grid>,
    send: Callback<RowsEvent>,
}

impl Table {
    fn update(mut self, apply: impl FnOnce(&mut Grid)) {
        apply(&mut self.grid.write());
        self.send.call(RowsEvent {
            rows: self.grid.read().rows.clone(),
        });
    }

    fn select(mut self, index: usize) {
        self.grid.write().selected = index;
    }
}

fn item(view: &Snapshot, table: Table, index: usize, row: &Row) -> Element {
    let grid = table.grid.read();
    let selected = grid.selected == index;
    let locked = view
        .locked_names
        .iter()
        .any(|name| name.eq_ignore_ascii_case(&row.name));
    let number = index + 1;
    let focus_value = grid.focus_id == row.id;
    let generation = if focus_value { grid.next } else { 0 };
    rsx! {
        tr {
            key:"{row.id}-{generation}",
            class:if selected {"selected"}else{""},
            td {
                button {
                    r#type:"button",
                    aria_label:"Select parameter row {number}",
                    aria_pressed:"{selected}",
                    onclick:move |_|table.select(index),
                    "{number}"
                }
            }
            td {
                input {
                    aria_label:"Parameter name {number}",
                    disabled:locked,
                    title:locked.then_some("This name belongs to a runtime parameter object"),
                    value:"{row.name}",
                    onfocus:move |_|table.select(index),
                    oninput:move |event|table.update(|grid|grid.rows[index].name=event.value()),
                }
            }
            td {
                input {
                    "data-parameter-value":"true",
                    aria_label:"Parameter value {number}",
                    value:"{row.value}",
                    onmounted:move |event|if focus_value {focus(event);},
                    onfocus:move |_|table.select(index),
                    oninput:move |event|table.update(|grid|grid.rows[index].value=event.value()),
                }
            }
            td {
                input {
                    r#type:"checkbox",
                    aria_label:"Show parameter {number}",
                    disabled:!view.visibility(),
                    checked:row.visible,
                    onchange:move |event|table.update(|grid|grid.rows[index].visible=event.checked()),
                }
            }
        }
    }
}

fn render(view: &Snapshot, send: Callback<RowsEvent>) -> Element {
    let table = Table {
        grid: use_signal(|| Grid {
            rows: view.rows.clone(),
            selected: 0,
            next: 1,
            focus_id: view
                .rows
                .first()
                .map_or_else(String::new, |row| row.id.clone()),
        }),
        send,
    };
    let grid = table.grid.read();
    rsx! {
        if view.visibility() {
            p {
                class:"dialog-hint",
                if view.attached.is_some() {
                    "Names and values apply to the circuit. Visibility changes only this annotation."
                } else {
                    "Choose the rows to show when you add a new annotation. Double-click an existing annotation to change its visible rows."
                }
            }
        }
        div {
            class:"parameter-grid-scroll",
            table {
                class:"parameter-grid",
                thead {
                    tr {
                        for heading in ["Row","Name","Value","Visible"] {
                            th {
                                scope:"col",
                                "{heading}"
                            }
                        }
                    }
                }
                tbody {
                    for (index,row) in grid.rows.iter().enumerate() {
                        {item(view,table,index,row)}
                    }
                }
            }
        }
        div {
            class:"parameter-row-actions",
            button {
                r#type:"button",
                onclick:move |_|table.update(Grid::insert),
                "Add"
            }
            button {
                r#type:"button",
                disabled:grid.rows.len()<=1,
                onclick:move |_|table.update(Grid::remove),
                "Delete"
            }
        }
        if let Some(results)=&view.results {
            output {
                class:"parameter-results",
                aria_live:"polite",
                "Syntax check passed."
                for result in results {
                    span {"{result.name} = {result.value}"}
                }
            }
        }
        if !view.can_apply {
            p {
                class:"dialog-hint",
                "This circuit’s native parameter definitions are unavailable for editing. Syntax check uses temporary rows."
            }
        }
        p {
            class:"dialog-hint",
            "Syntax check uses this global parameter set. Circuit symbol contexts and the runtime parameter object editor are not available yet."
        }
    }
}
