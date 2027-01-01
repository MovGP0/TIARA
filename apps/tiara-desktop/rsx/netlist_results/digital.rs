use super::{Dialog, Mode, ResultsCommand, SendResults, engineering, heading, modes};
use dioxus::prelude::*;
use serde::Deserialize;
use serde_json::json;

crate::instrument_view!(DigitalAnalysis, Dialog<Digital>, ResultsCommand, render);

const TITLE: &str = "Digital Transient";
const PS: f64 = 1e12;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Digital {
    start_ps: f64,
    end_ps: f64,
    ideal: bool,
    busy: bool,
    lanes: Vec<(String, Vec<Edge>)>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Edge {
    at_ps: f64,
    level: Level,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Level {
    Low,
    High,
    DontCare,
    HighImpedance,
}

impl Digital {
    const fn summary(&self) -> &'static str {
        if self.ideal {
            "Ideal gates"
        } else {
            "Typical propagation delays"
        }
    }

    fn plot(&self) -> ResultsCommand {
        let lanes: Vec<_> = self
            .lanes
            .iter()
            .map(|(name, edges)| {
                let events: Vec<_> = edges
                    .iter()
                    .map(|edge| {
                        let value = match edge.level {
                            Level::Low => "0",
                            Level::High => "1",
                            Level::DontCare => "X",
                            Level::HighImpedance => "Z",
                        };
                        json!({ "time": edge.at_ps / PS, "value": value })
                    })
                    .collect();
                json!({ "name": name, "members": [], "events": events })
            })
            .collect();
        ResultsCommand::PlotCommand {
            key: TITLE.to_owned(),
            axes: None,
            run: json!({
                "title": TITLE, "summary": self.summary(), "engine": "TIARA", "domain": "time",
                "table": { "columns": [], "rows": [] },
                "archive": { "plots": [{
                    "title": "Digital timing", "xLabel": "Time [s]", "yLabel": "Logic", "logarithmic": false,
                    "xRange": [self.start_ps / PS, self.end_ps / PS], "curves": [], "digital": lanes
                }] }
            }),
        }
    }
}

fn render(snapshot: &Dialog<Digital>, send: SendResults) -> Element {
    let model = use_context::<Signal<Dialog<Digital>>>();
    let data = &snapshot.data;
    let busy = data.busy;
    let mut end = use_signal(String::new);
    let mut ideal = use_signal(|| data.ideal);
    let mode = use_signal(|| Mode::Curves);
    use_effect(move || {
        let state = model.read();
        if !state.data.busy {
            send.call(state.data.plot());
        }
    });
    let summary = format!(
        "{} · {} signals · {} – {}",
        data.summary(),
        data.lanes.len(),
        engineering(data.start_ps / PS, "s"),
        engineering(data.end_ps / PS, "s")
    );
    rsx! {
        {heading(&snapshot.id, TITLE, "digital results", busy, send)}
        form {
            class: "transfer-controls",
            onsubmit: move |event| {
                event.prevent_default();
                if !busy {
                    let stop = end.read();
                    let text = stop.trim();
                    send.call(ResultsCommand::DigitalCommand {
                        end: (!text.is_empty()).then(|| text.to_owned()),
                        ideal: ideal(),
                    });
                }
            },
            label {
                "Stop time "
                input {
                    value: "{end}",
                    placeholder: ".TRAN or 1u",
                    size: "11",
                    disabled: busy,
                    oninput: move |event| end.set(event.value()),
                }
            }
            label {
                input {
                    r#type: "checkbox",
                    checked: ideal(),
                    disabled: busy,
                    onchange: move |event| ideal.set(event.checked()),
                }
                " Ideal gates"
            }
            button {
                r#type: "submit",
                class: "primary",
                disabled: busy,
                "Run"
            }
            span { class: "toolbar-spacer" }
            {modes(mode, false, Some(send))}
        }
        div { "data-rsx-slot": "results" }
        footer {
            span { "{summary}" }
            span { class: "toolbar-spacer" }
            button {
                r#type: "button",
                disabled: busy,
                onclick: move |_| send.call(ResultsCommand::CloseCommand),
                "Close"
            }
        }
    }
}
