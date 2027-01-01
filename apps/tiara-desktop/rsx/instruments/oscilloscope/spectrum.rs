use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct Spectrum {
    color: String,
    label: String,
    spacing: String,
    peak: String,
    trace: String,
    x: f64,
    y: f64,
    start: String,
    range: String,
    end: String,
    peaks: Option<Vec<Peak>>,
}
#[derive(Deserialize)]
struct Peak {
    bin: usize,
    selected: bool,
    text: String,
}
#[derive(Serialize)]
enum SpectrumCommand {
    Select(usize),
}

#[derive(Deserialize)]
struct Snapshot(Option<Spectrum>);
fn render(view: &Snapshot, send: Callback<SpectrumCommand>) -> Element {
    let Some(s) = &view.0 else {
        return rsx! {
            small { "No frequency bins in range" }
        };
    };
    rsx! {
        section { class: "scope-spectrum", color: "{s.color}",
            div { class: "scope-info",
                strong { color: "{s.color}", "{s.label} · FFT" }
                span { "Δf {s.spacing}" }
                span { "Peak {s.peak}" }
            }
            svg {
                view_box: "0 0 1000 200",
                preserve_aspect_ratio: "none",
                role: "img",
                "aria-label": "{s.label} frequency spectrum",
                path {
                    d: "M0 10h1000M0 100h1000M0 190h1000M250 0v200M500 0v200M750 0v200",
                    stroke: "#344754",
                }
                path { d: "{s.trace}", stroke: "currentColor", fill: "none" }
                path {
                    d: "M{s.x} 0v200",
                    stroke: "currentColor",
                    stroke_dasharray: "3 5",
                }
                circle {
                    cx: "{s.x}",
                    cy: "{s.y}",
                    r: "5",
                    fill: "currentColor",
                }
            }
            div { class: "scope-info", justify_content: "space-between",
                span { "{s.start}" }
                span { "{s.range}" }
                span { "{s.end}" }
            }
            if let Some(peaks) = &s.peaks {
                div {
                    class: "scope-tabs",
                    role: "group",
                    "aria-label": "Spectrum peaks",
                    if peaks.is_empty() {
                        small { "No interior peaks meet the criteria" }
                    }
                    for Peak { bin, selected, text } in peaks {
                        button {
                            r#type: "button",
                            aria_pressed: "{selected}",
                            onclick: {
                                let index = *bin;
                                move |_| send.call(SpectrumCommand::Select(index))
                            },
                            "{text}"
                        }
                    }
                }
            }
        }
    }
}
crate::instrument_view!(ScopeSpectrum, Snapshot, SpectrumCommand, render);
