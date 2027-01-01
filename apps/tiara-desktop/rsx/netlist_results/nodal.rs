use super::{engineering, number, precision};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(NodalVoltages, Voltages, VoltageCommand, render);

#[derive(Deserialize)]
struct Voltages {
    ac: Option<Frequency>,
    rows: Vec<Row>,
}

#[derive(Deserialize)]
struct Frequency {
    hertz: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    node: String,
    volts: f64,
    phase_degrees: Option<f64>,
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum VoltageCommand {
    CloseCommand,
}

fn row(data: &Row, ac: bool) -> Element {
    let voltage = engineering(data.volts, "V");
    let title = number(data.volts);
    let degrees = data.phase_degrees.unwrap_or(f64::NAN);
    rsx! {
        tr {
            th {
                scope: "row",
                "{data.node}"
            }
            td {
                title: "{title} V",
                "{voltage}"
            }
            if ac {
                if data.volts == 0.0 {
                    td {
                        title: "Phase is undefined at zero magnitude",
                        "—"
                    }
                } else {
                    td {
                        title: format!("{}°", number(degrees)),
                        {format!("{}°", number(precision(degrees, 6)))}
                    }
                }
            }
        }
    }
}

fn render(data: &Voltages, send: Callback<VoltageCommand>) -> Element {
    let ac = data.ac.is_some();
    let mode = if ac { "AC" } else { "DC" };
    let title = format!("{mode} nodal voltages");
    rsx! {
        section {
            class: "netlist-voltages",
            aria_label: "{title}",
            header {
                h3 { "{title}" }
                button {
                    r#type: "button",
                    aria_label: "Close {title}",
                    onclick: move |_| send.call(VoltageCommand::CloseCommand),
                    "×"
                }
            }
            p {
                if let Some(frequency) = &data.ac {
                    strong {
                        title: format!("{} Hz", number(frequency.hertz)),
                        {engineering(frequency.hertz, "Hz")}
                    }
                    " · "
                }
                "Reference node 0"
            }
            table {
                aria_label: "{mode} voltages relative to node 0",
                thead {
                    tr {
                        th {
                            scope: "col",
                            "Node"
                        }
                        th {
                            scope: "col",
                            if ac { "Magnitude" } else { "Voltage" }
                        }
                        if ac {
                            th {
                                scope: "col",
                                "Phase"
                            }
                        }
                    }
                }
                tbody {
                    for item in &data.rows {
                        {row(item, ac)}
                    }
                }
            }
        }
    }
}
