use super::{
    Dialog, Mode, PAGE, ResultsCommand, SendResults, close_button, count, engineering, heading,
    modes, pages, quantity,
};
use dioxus::prelude::*;
use serde::Deserialize;
use serde_json::json;

crate::instrument_view!(NoiseResults, Dialog<Noise>, ResultsCommand, render);

const TITLE: &str = "Noise Analysis";

#[derive(Deserialize)]
struct Noise {
    probe: String,
    source: String,
    columns: Vec<String>,
    rows: Vec<Vec<Option<f64>>>,
}

impl Noise {
    fn plot(&self, column: usize) -> ResultsCommand {
        let label = &self.columns[column];
        let title = label
            .rsplit_once(" [")
            .map_or(label.as_str(), |(name, _)| name);
        let x = &self.columns[0];
        let name = if column == 2 {
            &self.source
        } else {
            &self.probe
        };
        let points: Vec<_> = self
            .rows
            .iter()
            .map(|row| Some([row[0]?, row[column]?]))
            .collect();
        ResultsCommand::PlotCommand {
            axes: None,
            key: column.to_string(),
            run: json!({
                "title": TITLE, "engine": "TIARA", "domain": "frequency", "summary": self.probe,
                "table": { "columns": [x, label], "rows": [] },
                "plots": [{ "title": title, "xLabel": x, "yLabel": label,
                    "logarithmic": true, "frequencyTicks": true, "curves": [{ "name": name, "points": points }] }],
            }),
        }
    }

    fn table(&self, column: usize, offset: usize) -> Element {
        let x = &self.columns[0];
        let label = &self.columns[column];
        let unit = label
            .rsplit_once('[')
            .and_then(|(_, tail)| tail.strip_suffix(']'))
            .unwrap_or_default();
        rsx! {
            div {
                key: "{offset}",
                class: "run-results",
                table {
                    thead {
                        tr {
                            th { "{x}" }
                            th { "{label}" }
                        }
                    }
                    tbody {
                        for row in self.rows.iter().skip(offset).take(PAGE) {
                            tr {
                                td { {engineering(row[0].unwrap_or_default(), "Hz")} }
                                td {
                                    if let Some(value) = row[column] {
                                        {engineering(value, unit)}
                                    } else {
                                        "Undefined"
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

fn render(snapshot: &Dialog<Noise>, send: SendResults) -> Element {
    let model = use_context::<Signal<Dialog<Noise>>>();
    let data = &snapshot.data;
    let total = data.rows.len();
    let column = use_signal(|| 1_usize);
    let offset = use_signal(|| 0_usize);
    let mode = use_signal(|| {
        if total == 1 {
            Mode::Table
        } else {
            Mode::Curves
        }
    });
    use_effect(move || {
        if mode() == Mode::Curves {
            send.call(model.read().data.plot(column()));
        }
    });
    let missing = data.rows.iter().any(|row| row[2].is_none());
    let samples = count(total, "sample");
    rsx! {
        {heading(&snapshot.id, TITLE, "noise results", false, send)}
        div {
            class: "transfer-controls",
            {quantity(&data.columns, column)}
            span { "{data.source} → {data.probe} · {samples}" }
            span { class: "toolbar-spacer" }
            {modes(mode, total == 1, None)}
        }
        if mode() == Mode::Table {
            {data.table(column(), offset())}
        } else if column() == 2 && data.rows.iter().all(|row| row[2].is_none()) {
            p {
                class: "run-results",
                "No input-referred spectrum at zero gain."
            }
        } else {
            div { "data-rsx-slot": "results" }
        }
        footer {
            span {
                if missing { "Input noise is undefined at zero gain." } else { "One-sided noise at 27 °C" }
            }
            span { class: "toolbar-spacer" }
            if mode() == Mode::Table {
                {pages(offset, PAGE, total, "")}
            }
            {close_button(send)}
        }
    }
}
