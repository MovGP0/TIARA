use super::{
    Dialog, Mode, PAGE, ResultsCommand, SendResults, engineering, heading, modes, number, pages,
    precision, quantity,
};
use dioxus::prelude::*;
use serde::Deserialize;
use serde_json::json;

crate::instrument_view!(PeriodicAnalysis, Dialog<Periodic>, ResultsCommand, render);

#[derive(Deserialize)]
struct Periodic {
    kind: Kind,
    title: String,
    busy: bool,
    changed: bool,
    error: String,
    result: Option<Trace>,
}

#[derive(Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Kind {
    FourierSeries,
    FourierSpectrum,
    SteadyState,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Trace {
    columns: Vec<String>,
    rows: Vec<Vec<Option<f64>>>,
    start: f64,
    stop: f64,
    thd_percent: Option<f64>,
}

impl Trace {
    fn labels(&self, kind: Kind) -> Vec<String> {
        self.columns
            .iter()
            .enumerate()
            .map(|(index, name)| {
                if kind != Kind::SteadyState {
                    name.clone()
                } else if index == 0 {
                    "Time [s]".to_owned()
                } else if name
                    .strip_prefix("Excitation ")
                    .unwrap_or(name)
                    .starts_with("V(")
                {
                    format!("{name} [V]")
                } else {
                    format!("{name} [A]")
                }
            })
            .collect()
    }

    fn plot(&self, data: &Periodic, column: usize) -> ResultsCommand {
        let labels = self.labels(data.kind);
        let x = &labels[0];
        let signal = &labels[column];
        let steady = data.kind == Kind::SteadyState;
        let points: Vec<_> = self
            .rows
            .iter()
            .map(|row| Some([row[0]?, row[column]?]))
            .collect();
        ResultsCommand::PlotCommand {
            key: column.to_string(),
            axes: None,
            run: json!({
                "title": data.title, "engine": "TIARA", "domain": if steady { "time" } else { "frequency" },
                "summary": signal, "table": { "columns": [x, signal], "rows": [] },
                "plots": [{ "title": signal, "xLabel": x, "yLabel": signal, "logarithmic": false,
                    "frequencyTicks": !steady, "curves": [{ "name": signal, "points": points }] }],
            }),
        }
    }

    fn table(&self, labels: &[String], series: bool, offset: usize) -> Element {
        rsx! {
            div {
                class: "run-results",
                key: "{offset}",
                table {
                    aria_label: "Analysis values",
                    thead {
                        tr {
                            if series { th { "Harmonic" } }
                            for name in labels { th { "{name}" } }
                        }
                    }
                    tbody {
                        for (index, row) in self.rows.iter().enumerate().skip(offset).take(PAGE) {
                            tr {
                                if series { td { "{index}" } }
                                for value in row {
                                    if let Some(n) = value {
                                        td {
                                            title: number(*n),
                                            {number(precision(*n, 8))}
                                        }
                                    } else {
                                        td { "Undefined" }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn PeriodicResults(send: SendResults) -> Element {
    let model = use_context::<Signal<Dialog<Periodic>>>();
    let state = model.read();
    let data = &state.data;
    let Some(trace) = &data.result else {
        return rsx! {};
    };
    let series = data.kind == Kind::FourierSeries;
    let total = trace.rows.len();
    let column = use_signal(|| 1_usize);
    let offset = use_signal(|| 0_usize);
    let mode = use_signal(|| {
        if series || total < 2 {
            Mode::Table
        } else {
            Mode::Curves
        }
    });
    use_effect(move || {
        let current = model.read();
        if mode() == Mode::Curves
            && let Some(result) = &current.data.result
        {
            send.call(result.plot(&current.data, column()));
        }
    });
    let labels = trace.labels(data.kind);
    let prefix = if data.kind == Kind::SteadyState {
        "Converged"
    } else {
        "Window"
    };
    let start = engineering(trace.start, "s");
    let stop = engineering(trace.stop, "s");
    let distortion = trace.thd_percent.map_or_else(
        || "Undefined".to_owned(),
        |n| format!("{}%", number(precision(n, 6))),
    );
    rsx! {
        div {
            class: "transfer-controls",
            span { "{prefix} · {start} – {stop}" }
            if series { span { "THD · {distortion}" } }
            span { class: "toolbar-spacer" }
            if mode() == Mode::Curves {
                {quantity(&labels, column)}
            }
            {modes(mode, total < 2, None)}
        }
        if mode() == Mode::Table {
            {trace.table(&labels, series, offset())}
            if total > PAGE {
                div {
                    class: "transfer-controls",
                    {pages(offset, PAGE, total, "")}
                }
            }
        } else if trace.rows.iter().all(|row| row[column()].is_none()) {
            p {
                class: "run-results",
                "No defined values for this quantity."
            }
        } else {
            div { "data-rsx-slot": "results" }
        }
    }
}

fn render(snapshot: &Dialog<Periodic>, send: SendResults) -> Element {
    let data = &snapshot.data;
    let busy = data.busy;
    rsx! {
        {heading(&snapshot.id, &data.title, &data.title, busy, send)}
        form {
            onsubmit: move |event| {
                event.prevent_default();
                if !busy {
                    send.call(ResultsCommand::PeriodicCommand);
                }
            },
            fieldset {
                disabled: busy,
                div { "data-rsx-slot": "controls" }
            }
            if !data.changed && !busy && data.result.is_some() {
                PeriodicResults { send }
            }
            footer {
                if !data.error.is_empty() {
                    span {
                        role: "alert",
                        "{data.error}"
                    }
                } else {
                    span {
                        if data.changed { "Settings changed. Run again to update the result." }
                    }
                }
                span { class: "toolbar-spacer" }
                button {
                    r#type: "submit",
                    class: "primary",
                    disabled: busy,
                    if busy { "Running…" } else { "Run" }
                }
                button {
                    r#type: "button",
                    disabled: busy,
                    onclick: move |_| send.call(ResultsCommand::CloseCommand),
                    "Close"
                }
            }
        }
    }
}
