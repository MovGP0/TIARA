use super::{PAGE, Point, exact};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

crate::instrument_view!(ArchiveTable, Snapshot, ArchiveCommand, render);

#[derive(Clone, Serialize)]
enum ArchiveCommand {}

#[derive(Deserialize)]
struct Transition {
    time: f64,
    value: String,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum Data {
    Digital {
        events: Vec<Transition>,
        columns: Vec<String>,
        values: HashMap<String, Vec<String>>,
    },
    Analog {
        points: Vec<Option<Point>>,
        original: Option<Vec<Option<Point>>>,
    },
}

#[derive(Deserialize)]
struct Trace {
    name: String,
    caption: String,
    #[serde(flatten)]
    data: Data,
}

impl Trace {
    const fn count(&self) -> usize {
        match &self.data {
            Data::Digital { events, .. } => events.len(),
            Data::Analog { points, .. } => points.len(),
        }
    }

    fn columns(&self) -> &[String] {
        match &self.data {
            Data::Digital { columns, .. } if !columns.is_empty() => columns,
            _ => std::slice::from_ref(&self.caption),
        }
    }

    fn cells(&self, i: usize) -> Element {
        match &self.data {
            Data::Digital { events, values, .. } => {
                let event = &events[i];
                let cells = values.get(&event.value).into_iter().flatten();
                rsx! {
                    td { {exact(event.time)} }
                    for value in cells {
                        td { if value.is_empty() { "—" } else { "{value}" } }
                    }
                }
            }
            Data::Analog { points, original } => {
                let point = points[i];
                let x = point.or_else(|| *original.as_ref()?.get(i)?);
                rsx! {
                    td { {x.map_or_else(|| "—".into(), |p| exact(p[0]))} }
                    td { {point.map_or_else(|| "—".into(), |p| exact(p[1]))} }
                }
            }
        }
    }
}

#[derive(Deserialize)]
struct Snapshot {
    horizontal: String,
    traces: Vec<Trace>,
}

fn table(trace: &Trace, horizontal: &str, first: usize, end: usize) -> Element {
    let title = match &trace.data {
        Data::Digital { .. } => "Digital transitions",
        Data::Analog { .. } => "Archived analysis values",
    };
    rsx! {
        table {
            aria_label: title,
            caption { class: "result-print-caption", "{trace.name}" }
            thead {
                tr {
                    th { if horizontal.is_empty() { "X" } else { "{horizontal}" } }
                    for column in trace.columns() {
                        th { if column.is_empty() { "Value" } else { "{column}" } }
                    }
                }
            }
            tbody {
                for i in first..end {
                    tr {
                        key: "{i}",
                        {trace.cells(i)}
                    }
                }
            }
        }
    }
}

fn render(view: &Snapshot, _send: Callback<ArchiveCommand>) -> Element {
    let mut index = use_signal(|| 0_usize);
    let mut offset = use_signal(|| 0_usize);
    let selected = index().min(view.traces.len().saturating_sub(1));
    let trace = view.traces.get(selected);
    let count = trace.map_or(0, Trace::count);
    let first = offset().min(count.saturating_sub(1) / PAGE * PAGE);
    let end = (first + PAGE).min(count);
    rsx! {
        div {
            class: "run-results",
            if !view.traces.is_empty() {
                label {
                    "Curve "
                    select {
                        aria_label: "Curve",
                        value: "{selected}",
                        onchange: move |event| {
                            index.set(event.value().parse().unwrap_or_default());
                            offset.set(0);
                        },
                        for (i, item) in view.traces.iter().enumerate() {
                            option {
                                value: "{i}",
                                selected: selected == i,
                                "{item.name}"
                            }
                        }
                    }
                }
            }
            if let Some(data) = trace.filter(|_| count != 0) {
                {table(data, &view.horizontal, first, end)}
                div {
                    class: "table-pages",
                    button {
                        disabled: first == 0,
                        onclick: move |_| offset.set(first.saturating_sub(PAGE)),
                        "Previous"
                    }
                    span { "Rows {first + 1}–{end} of {count}" }
                    button {
                        disabled: end == count,
                        onclick: move |_| offset.set(first + PAGE),
                        "Next"
                    }
                }
            } else {
                p { "No recorded values." }
            }
        }
    }
}
