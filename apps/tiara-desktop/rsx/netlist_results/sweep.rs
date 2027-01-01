use super::{
    Axes, Dialog, Mode, ResultsCommand, SendResults, close_button, count, engineering, heading,
    modes, pages, range,
};
use dioxus::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};

crate::instrument_view!(TransferResults, Dialog<Sweep>, ResultsCommand, render);

const PAGE: usize = 8;

#[derive(Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Kind {
    #[serde(rename = "results")]
    Dc,
    #[serde(rename = "temperatureResults")]
    Temperature,
    #[serde(rename = "transientResults")]
    Transient,
}

#[derive(Deserialize)]
struct Sweep {
    #[serde(rename = "type")]
    kind: Kind,
    columns: Vec<String>,
    rows: Vec<Vec<f64>>,
    labels: Option<Vec<Labels>>,
    omitted: Option<Vec<f64>>,
}

#[derive(Deserialize)]
struct Labels {
    axis: String,
    short: String,
    exact: String,
}

struct Group<'a> {
    name: &'a str,
    indices: Vec<usize>,
}

impl Sweep {
    const fn title(&self) -> &'static str {
        match self.kind {
            Kind::Dc => "DC Transfer Characteristic",
            Kind::Temperature => "Temperature Analysis",
            Kind::Transient => "Transient Analysis",
        }
    }

    fn groups(&self) -> Vec<Group<'_>> {
        let mut groups = Vec::<Group<'_>>::new();
        for (index, column) in self.columns.iter().enumerate().skip(1) {
            let name = if self.kind == Kind::Transient {
                if column
                    .strip_prefix("Excitation ")
                    .unwrap_or(column)
                    .starts_with("V(")
                {
                    "Voltages"
                } else {
                    "Currents"
                }
            } else {
                column
                    .split_once(" [")
                    .map_or(column.as_str(), |(name, _)| name)
            };
            if let Some(group) = groups.iter_mut().find(|group| group.name == name) {
                group.indices.push(index);
            } else {
                groups.push(Group {
                    name,
                    indices: vec![index],
                });
            }
        }
        groups
    }

    fn axes(&self, group: &Group<'_>) -> Axes {
        self.labels.as_ref().map_or_else(
            || {
                let unit = if group.name == "Voltages" { "V" } else { "A" };
                Axes {
                    x_label: "Time [s]".to_owned(),
                    y_label: format!("{} [{unit}]", group.name),
                }
            },
            |labels| Axes {
                x_label: labels[0].axis.clone(),
                y_label: labels[group.indices[0]].axis.clone(),
            },
        )
    }

    fn headers(&self, keys: &[usize]) -> Vec<String> {
        if let Some(labels) = &self.labels {
            let first = &self.columns[0];
            let show_axis = first.starts_with(['r', 'R']) || first == "TEMP" || first.contains(' ');
            let make = |exact| {
                keys.iter()
                    .map(|&index| {
                        let item = &labels[index];
                        if index == 0 && show_axis {
                            item.axis.clone()
                        } else if exact {
                            item.exact.clone()
                        } else {
                            item.short.clone()
                        }
                    })
                    .collect::<Vec<_>>()
            };
            let short = make(false);
            if short
                .iter()
                .enumerate()
                .any(|(i, label)| short[..i].contains(label))
            {
                return make(true);
            }
            return short;
        }
        keys.iter()
            .map(|&index| {
                let name = &self.columns[index];
                name.strip_prefix("Excitation ")
                    .map_or_else(|| name.clone(), |signal| format!("{signal} · excitation"))
            })
            .collect()
    }

    fn plot(&self, group: &Group<'_>, start: usize) -> ResultsCommand {
        let keys: Vec<_> = std::iter::once(0)
            .chain(group.indices.iter().skip(start).take(PAGE).copied())
            .collect();
        let columns = self.headers(&keys);
        let rows: Vec<Vec<_>> = self
            .rows
            .iter()
            .map(|row| keys.iter().map(|&index| row[index]).collect())
            .collect();
        let domain = if self.kind == Kind::Transient {
            "time"
        } else {
            "sweep"
        };
        let mut run = json!({
            "title": self.title(), "engine": "TIARA", "domain": domain, "summary": group.name,
            "table": { "columns": columns, "rows": rows },
        });
        if let Some(omitted) = self.omitted.as_deref().filter(|values| !values.is_empty()) {
            run["plots"] = gap_plot(&columns, &rows, omitted);
        }
        ResultsCommand::PlotCommand {
            run,
            key: format!("{}:{start}", group.name),
            axes: Some(self.axes(group)),
        }
    }
}

fn output(
    groups: &[Group<'_>],
    mut selected: Signal<usize>,
    mut offset: Signal<usize>,
    model: Signal<Dialog<Sweep>>,
) -> Element {
    rsx! {
        label {
            "Output "
            select {
                onchange: move |event| {
                    let name = event.value();
                    if let Some(index) = model.peek().data.groups().iter().position(|group| group.name == name) {
                        selected.set(index);
                        offset.set(0);
                    }
                },
                for (index, group) in groups.iter().enumerate() {
                    option {
                        selected: selected() == index,
                        "{group.name}"
                    }
                }
            }
        }
    }
}

fn render(snapshot: &Dialog<Sweep>, send: SendResults) -> Element {
    let model = use_context::<Signal<Dialog<Sweep>>>();
    let data = &snapshot.data;
    let groups = data.groups();
    let selected = use_signal(|| {
        groups
            .iter()
            .position(|group| {
                ["V(out)", "V(output)", "V(vout)"]
                    .iter()
                    .any(|name| group.name.eq_ignore_ascii_case(name))
            })
            .unwrap_or_default()
    });
    let offset = use_signal(|| 0_usize);
    let mode = use_signal(|| Mode::Curves);
    use_effect(move || {
        let current = model.read();
        if let Some(group) = current.data.groups().get(selected()) {
            send.call(current.data.plot(group, offset()));
        }
    });
    let Some(group) = groups.get(selected()) else {
        return rsx! {};
    };
    let transient = data.kind == Kind::Transient;
    let close = if transient {
        "transient results"
    } else {
        "transfer results"
    };
    let axes = data.axes(group);
    let total = group.indices.len();
    let summary = if transient {
        range(&data.rows, "s")
    } else {
        format!(
            "{} · {}",
            count(data.rows.len(), "sample"),
            count(total, "curve")
        )
    };
    let note = if !transient {
        format!("{} · {}", axes.x_label, axes.y_label)
    } else if mode() == Mode::Table {
        format!("Table units · Time [s] · {}", axes.y_label)
    } else if group.name == "Voltages" {
        "Node voltages are relative to node 0.".to_owned()
    } else {
        "Positive source current enters the positive terminal.".to_owned()
    };
    rsx! {
        {heading(&snapshot.id, data.title(), close, false, send)}
        div {
            class: "transfer-controls",
            if !transient || groups.len() > 1 {
                {output(&groups, selected, offset, model)}
            } else {
                span { "{group.name}" }
            }
            span { "{summary}" }
            span { class: "toolbar-spacer" }
            {modes(mode, false, Some(send))}
        }
        if let Some(times) = data.omitted.as_deref().filter(|values| !values.is_empty()) {
            {warning(times)}
        }
        div { "data-rsx-slot": "results" }
        footer {
            span { "{note}" }
            span { class: "toolbar-spacer" }
            {pages(offset, PAGE, total, " curves")}
            {close_button(send)}
        }
    }
}

crate::instrument_view!(TransientResults, Dialog<Sweep>, ResultsCommand, render);

// A missing instant splits each curve without adding synthetic rows to the table.
fn gap_plot(columns: &[String], rows: &[Vec<f64>], omitted: &[f64]) -> Value {
    let curves: Vec<_> = columns
        .iter()
        .enumerate()
        .skip(1)
        .map(|(index, name)| {
            let mut points = Vec::with_capacity(rows.len());
            let mut times = omitted.iter().copied().peekable();
            for row in rows {
                if times.peek().is_some_and(|time| *time < row[0]) {
                    if !points.is_empty() {
                        points.push(None);
                    }
                    while times.next_if(|time| *time < row[0]).is_some() {}
                }
                points.push(Some([row[0], row[index]]));
            }
            json!({ "name": name, "points": points })
        })
        .collect();
    json!([{
        "title": "Transient Analysis",
        "transientTime": columns[0].eq_ignore_ascii_case("time"),
        "xLabel": columns[0], "yLabel": "Value", "logarithmic": false, "curves": curves,
    }])
}

fn warning(times: &[f64]) -> Element {
    let shown = times
        .iter()
        .take(3)
        .map(|&time| engineering(time, "s"))
        .collect::<Vec<_>>()
        .join(", ");
    let more = times.len().saturating_sub(3);
    rsx! {
        div {
            role: "status",
            class: "transfer-controls",
            "Line response unbounded at {shown}"
            if more > 0 { " and {more} more times" }
            ". Use a finite rise or fall time to include these samples."
        }
    }
}
