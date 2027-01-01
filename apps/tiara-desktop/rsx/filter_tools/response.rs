use super::magnitude::{Curve, Sample, Settings, magnitude};
use crate::instruments::units::reading;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Selectivity {
    Lowpass,
    Highpass,
    Bandpass,
    Bandstop,
}

#[derive(Deserialize)]
struct Specification {
    #[serde(flatten)]
    plot: Settings,
    selectivity: Selectivity,
    edges: Vec<f64>,
    resistance: f64,
}

#[derive(Deserialize)]
struct Part {
    name: String,
    value: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Preview {
    #[serde(flatten)]
    curve: Curve,
    target_edges: Option<Vec<Sample>>,
    order: usize,
    drive: f64,
    load: f64,
    parts: Vec<Part>,
}

#[derive(Deserialize)]
struct Snapshot {
    clip: String,
    spec: Specification,
    preview: Preview,
    labels: Vec<String>,
    exporting: bool,
    disabled: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
enum ResponseCommand {
    Export,
    Download,
}

crate::instrument_view!(FilterResponse, Snapshot, ResponseCommand, render);

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Response,
    Components,
    Spice,
}

impl Specification {
    // The mask constrains pass and stop bands, leaving transition regions free.
    fn warning(&self, points: &[Sample]) -> Option<String> {
        let (pass_loss, stop_loss) = self.plot.limits();
        let mut worst = 1e-6;
        let mut frequency = None;
        for &Sample { hz, db, .. } in points {
            let (pass, stop) = match (&self.selectivity, self.edges.as_slice()) {
                (Selectivity::Lowpass, &[a, b]) => (hz <= a, hz >= b),
                (Selectivity::Highpass, &[a, b]) => (hz >= b, hz <= a),
                (Selectivity::Bandpass, &[a, b, c, d]) => {
                    ((b..=c).contains(&hz), hz <= a || hz >= d)
                }
                (Selectivity::Bandstop, &[a, b, c, d]) => {
                    (hz <= a || hz >= d, (b..=c).contains(&hz))
                }
                _ => return None,
            };
            let excess = if pass {
                db.max(-pass_loss - db)
            } else if stop {
                db + stop_loss
            } else {
                continue;
            };
            if excess > worst {
                frequency = Some(hz);
                worst = excess;
            }
        }
        let hz = reading(frequency?, "Hz");
        let rounded = format!("{worst:.2e}").parse::<f64>().unwrap_or(worst);
        Some(format!(
            "The selected model misses the requested limits by {rounded} dB at {hz}. Check the model, bandwidth and filter settings."
        ))
    }
}

fn edge_table(preview: &Preview, labels: &[String]) -> Element {
    let targets = preview.target_edges.as_deref();
    rsx! {
        table {
            aria_label: "Edge response",
            thead {
                tr {
                    th { "Edge" }
                    th { "Frequency" }
                    th { "Gain" if targets.is_some() { small { "Target" } } }
                    th { "Phase" if targets.is_some() { small { "Target" } } }
                }
            }
            tbody {
                for (i,(edge,label)) in preview.curve.edges.iter().zip(labels).enumerate() {
                    tr {
                        td { "{label}" }
                        td { {reading(edge.hz,"Hz")} }
                        td {
                            "{edge.db:.2} dB"
                            if let Some(target) = targets.and_then(|rows| rows.get(i)) {
                                small { "{target.db:.2} dB" }
                            }
                        }
                        td {
                            "{edge.phase:.2}°"
                            if let Some(target) = targets.and_then(|rows| rows.get(i)) {
                                small { "{target.phase:.2}°" }
                            }
                        }
                    }
                }
            }
        }
        p {
            if targets.is_some() {
                "The curve and first reading show the solved circuit. Targets show the ideal response. "
            }
            "Gain is relative to 1 V at the load. Dashed lines mark the requested passband and stopband limits."
        }
    }
}

fn parts_table(parts: &[Part]) -> Element {
    rsx! {
        div {
            class: "filter-parts",
            table {
                aria_label: "Components",
                thead { tr { th { "Reference" } th { "Value" } } }
                tbody {
                    for part in parts {
                        tr { td { "{part.name}" } td { "{part.value}" } }
                    }
                }
            }
        }
    }
}

fn render(view: &Snapshot, send: Callback<ResponseCommand>) -> Element {
    let mut tab = use_signal(|| Tab::Response);
    let preview = &view.preview;
    let load = reading(preview.load, "Ω");
    let source = reading(view.spec.resistance, "Ω");
    let warning = preview
        .target_edges
        .as_ref()
        .and_then(|_| view.spec.warning(&preview.curve.points));
    rsx! {
        section {
            class: "filter-results",
            aria_label: "Filter preview",
            div {
                class: "filter-views",
                role: "group",
                aria_label: "Preview",
                for (label,choice) in [("Response",Tab::Response),("Components",Tab::Components),("SPICE",Tab::Spice)] {
                    button {
                        r#type: "button",
                        aria_pressed: "{tab() == choice}",
                        onclick: move |_| tab.set(choice),
                        "{label}"
                    }
                }
                button {
                    r#type: "button",
                    class: "filter-export",
                    onclick: move |_| send.call(ResponseCommand::Export),
                    disabled: view.disabled,
                    if view.exporting { "Exporting…" } else { "Download macro (.tsm)" }
                }
            }
            div {
                class: "filter-summary",
                strong { "Order {preview.order}" }
                span { "Drive " {reading(preview.drive,"V")} }
                span { "Load {load}" }
            }
            if let Some(message) = warning {
                p {
                    class: "filter-warning",
                    role: "status",
                    "{message}"
                }
            }
            match tab() {
                Tab::Response => rsx! {
                    {magnitude(&view.clip,&view.spec.plot,&preview.curve)}
                    {edge_table(preview,&view.labels)}
                },
                Tab::Components => parts_table(&preview.parts),
                Tab::Spice => rsx! {
                    div {
                        class: "filter-parts",
                        display: "block",
                        "data-rsx-slot": "netlist",
                    }
                    button {
                        r#type: "button",
                        onclick: move |_| send.call(ResponseCommand::Download),
                        "Download .cir"
                    }
                },
            }
            p { "The macro uses global ground. Connect IN through R1 ({source}) to the source and OUT through R2 ({load}) to ground." }
        }
    }
}
