use super::{PAGE, precision};
use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::{Deserialize, Serialize};

crate::instrument_view!(AnalysisTable, Snapshot, TableCommand, render);

#[derive(Deserialize)]
struct Snapshot {
    columns: Vec<String>,
    rows: Vec<Vec<String>>,
    hint: String,
}

#[derive(Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum TableCommand {
    Focus,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
struct Position {
    row: usize,
    column: usize,
}

impl Position {
    fn clamp(self, last: Self) -> Self {
        Self {
            row: self.row.min(last.row),
            column: self.column.min(last.column),
        }
    }

    fn navigate(mut self, event: &KeyboardEvent, last: Self) -> Option<Self> {
        let native = event.as_web_event();
        let control = native.ctrl_key() || native.meta_key();
        if native.alt_key() || native.shift_key() {
            return None;
        }
        let key = event.key();
        if control && !matches!(key, Key::Home | Key::End) {
            if matches!(key, Key::Character(ref c) if c.eq_ignore_ascii_case("c")) {
                // Leave the browser copy event intact and suppress the diagram shortcut.
                native.stop_propagation();
                event.stop_propagation();
            }
            return None;
        }
        match key {
            Key::ArrowUp => self.row = self.row.saturating_sub(1),
            Key::ArrowDown => self.row += 1,
            Key::ArrowLeft => self.column = self.column.saturating_sub(1),
            Key::ArrowRight => self.column += 1,
            Key::PageUp => self.row = self.row.saturating_sub(PAGE),
            Key::PageDown => self.row += PAGE,
            Key::Home => {
                self.column = 0;
                if control {
                    self.row = 0;
                }
            }
            Key::End => {
                self.column = last.column;
                if control {
                    self.row = last.row;
                }
            }
            _ => return None,
        }
        native.stop_propagation();
        event.prevent_default();
        event.stop_propagation();
        Some(self.clamp(last))
    }
}

#[derive(Clone, Copy, Default)]
struct Selection {
    position: Position,
    moving: bool,
}

impl Selection {
    const fn moved(row: usize, column: usize) -> Self {
        Self {
            position: Position { row, column },
            moving: true,
        }
    }
}

fn cell(
    raw: &str,
    full: bool,
    position: Position,
    active: Position,
    mut selection: Signal<Selection>,
) -> Element {
    let selected = active == position;
    let text = if full {
        raw.into()
    } else {
        raw.parse::<f64>()
            .map_or_else(|_| raw.into(), |v| precision(v, 7))
    };
    rsx! {
        td {
            title: raw,
            tabindex: if selected { "0" } else { "-1" },
            aria_label: raw,
            onfocus: move |_| {
                if !selected {
                    selection.set(Selection { position, moving: false });
                }
            },
            "{text}"
        }
    }
}

fn render(view: &Snapshot, send: Callback<TableCommand>) -> Element {
    let mut full = use_signal(|| false);
    let mut selection = use_signal(Selection::default);
    use_effect(move || {
        if selection.read().moving {
            send.call(TableCommand::Focus);
        }
    });
    let count = view.rows.len();
    if count == 0 || view.columns.is_empty() {
        return rsx! { p { class: "result-no-data", "No recorded values." } };
    }
    let last = Position {
        row: count - 1,
        column: view.columns.len() - 1,
    };
    let active = selection().position.clamp(last);
    let first = active.row / PAGE * PAGE;
    let end = (first + PAGE).min(count);
    let show_full = full();
    rsx! {
        div {
            class: "run-results analysis-table",
            div { "data-rsx-slot": "children" }
            div {
                class: "analysis-table-scroll",
                table {
                    aria_label: "Analysis values",
                    aria_describedby: "{view.hint}",
                    aria_rowcount: "{count + 1}",
                    onkeydown: move |event| {
                        if let Some(position) = active.navigate(&event, last) {
                            selection.set(Selection { position, moving: true });
                        }
                    },
                    thead {
                        tr {
                            aria_rowindex: "1",
                            for name in &view.columns {
                                th { scope: "col", "{name}" }
                            }
                        }
                    }
                    tbody {
                        for row in first..end {
                            tr {
                                key: "{row}",
                                aria_rowindex: "{row + 2}",
                                for (column, value) in view.rows[row].iter().enumerate() {
                                    {cell(value, show_full, Position { row, column }, active, selection)}
                                }
                            }
                        }
                    }
                }
            }
            div {
                class: "table-pages",
                label {
                    input {
                        r#type: "checkbox",
                        checked: show_full,
                        onchange: move |event| full.set(event.checked()),
                    }
                    "Full precision"
                }
                button {
                    disabled: first == 0,
                    aria_label: "Previous analysis rows",
                    onclick: move |_| selection.set(Selection::moved(first.saturating_sub(PAGE), active.column)),
                    "Previous"
                }
                span { aria_live: "polite", "Rows {first + 1}–{end} of {count}" }
                button {
                    disabled: end == count,
                    aria_label: "Next analysis rows",
                    onclick: move |_| selection.set(Selection::moved(end, active.column)),
                    "Next"
                }
            }
            span {
                id: "{view.hint}",
                hidden: true,
                "Use arrow keys to move between cells, Page Up and Page Down to move by 100 rows, and Copy for the exact value."
            }
        }
    }
}
