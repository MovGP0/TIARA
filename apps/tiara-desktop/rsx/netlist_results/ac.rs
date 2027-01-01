use super::{Dialog, Mode, ResultsCommand, SendResults, close_button, heading, modes, range};
use dioxus::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};

crate::instrument_view!(AcTransferResults, Dialog<Transfer>, ResultsCommand, render);

#[derive(Deserialize)]
struct Transfer {
    voltage: Response,
    current: Option<Response>,
}

#[derive(Deserialize)]
struct Response {
    columns: Vec<String>,
    rows: Vec<Vec<f64>>,
    plots: Vec<Value>,
}

const TITLE: &str = "AC Transfer Characteristic";

impl Transfer {
    fn response(&self, current: bool) -> &Response {
        if current {
            self.current.as_ref().unwrap_or(&self.voltage)
        } else {
            &self.voltage
        }
    }

    fn plot(&self, current: bool) -> ResultsCommand {
        let response = self.response(current);
        let unit = if current { "A" } else { "V" };
        let summary = if current {
            "Voltage-source currents"
        } else {
            "Node voltages"
        };
        let columns: Vec<_> = response
            .columns
            .iter()
            .enumerate()
            .map(|(index, name)| {
                if index == 0 {
                    "Frequency [Hz]".to_owned()
                } else if index % 2 == 1 {
                    format!("{name} [{unit}]")
                } else {
                    format!("Phase {} [°]", response.columns[index - 1])
                }
            })
            .collect();
        let mut plots = response.plots.clone();
        for plot in &mut plots {
            plot["frequencyTicks"] = json!(plot["xLabel"] == "Frequency [Hz]");
        }
        ResultsCommand::PlotCommand {
            key: summary.to_owned(),
            axes: None,
            run: json!({
                "title": TITLE, "engine": "TIARA", "domain": "frequency", "summary": summary,
                "table": { "columns": columns, "rows": response.rows }, "plots": plots,
            }),
        }
    }
}

fn render(snapshot: &Dialog<Transfer>, send: SendResults) -> Element {
    let model = use_context::<Signal<Dialog<Transfer>>>();
    let mut current = use_signal(|| false);
    let mode = use_signal(|| {
        if snapshot.data.voltage.plots.is_empty() {
            Mode::Table
        } else {
            Mode::Curves
        }
    });
    use_effect(move || {
        send.call(model.read().data.plot(current()));
        send.call(ResultsCommand::ModeCommand { mode: *mode.peek() });
    });
    let response = snapshot.data.response(current());
    let samples = range(&response.rows, "Hz");
    rsx! {
        {heading(&snapshot.id, TITLE, "transfer results", false, send)}
        div {
            class: "transfer-controls",
            if snapshot.data.current.is_some() {
                label {
                    "Output "
                    select {
                        onchange: move |event| current.set(event.value() == "current"),
                        option {
                            value: "voltage",
                            selected: !current(),
                            "Node voltages"
                        }
                        option {
                            value: "current",
                            selected: current(),
                            "Voltage-source currents"
                        }
                    }
                }
            } else {
                span { "Node voltages" }
            }
            span { "{samples}" }
            span { class: "toolbar-spacer" }
            {modes(mode, response.plots.is_empty(), Some(send))}
        }
        div { "data-rsx-slot": "results" }
        footer {
            span {
                if current() {
                    "Positive current enters the positive terminal of the source."
                } else {
                    "Voltages are relative to node 0."
                }
            }
            span { class: "toolbar-spacer" }
            {close_button(send)}
        }
    }
}
