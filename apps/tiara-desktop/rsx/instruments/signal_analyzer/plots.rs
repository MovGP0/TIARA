use super::{Callback, Deserialize, Element, slot};
use dioxus::prelude::*;

#[derive(Deserialize)]
struct Trace {
    min: String,
    max: String,
    mean: String,
    points: String,
    trigger: Option<f64>,
    start: String,
    end: String,
    mode: String,
}
#[derive(Deserialize)]
struct Spectrogram {
    range: String,
    bin: String,
    period: String,
    peak: String,
    rows: Vec<Vec<[String; 2]>>,
}
#[derive(Deserialize)]
struct Capture {
    trace: Option<Trace>,
    spectrogram: Option<Spectrogram>,
}

crate::instrument_view!(SignalCapture, Capture, (), capture);

fn capture(view: &Capture, _: Callback<()>) -> Element {
    let Some(t) = &view.trace else {
        return rsx! {
            div { class: "receiver-screen",
                div { class: "receiver-grid" }
                "Awaiting capture"
            }
        };
    };
    let trace = rsx! {
        div { class: "receiver-row",
            b { "Time trace" }
            span { "Min {t.min}" }
            span { "Max {t.max}" }
            span { "Mean {t.mean}" }
        }
        div { class: "receiver-grid", "data-dual": "true",
            svg {
                view_box: "0 0 1000 400",
                preserve_aspect_ratio: "none",
                role: "img",
                "aria-label": "Input voltage over time",
                polyline { points: "{t.points}" }
                if let Some(x) = t.trigger {
                    line {
                        x1: x,
                        x2: x,
                        y1: 0,
                        y2: 400,
                    }
                }
            }
        }
        div { class: "receiver-row",
            span { "{t.start}" }
            b { "{t.mode}" }
            span { "{t.end}" }
        }
    };
    let Some(s) = &view.spectrogram else {
        return trace;
    };
    let width = s.rows.first().map_or(0, Vec::len);
    let height = s.rows.len();
    rsx! {
        div { class: "receiver-screen sa-time",
            {trace}
            div { class: "receiver-row",
                b { "Spectrogram" }
                span { "{s.range}" }
                span { "{s.bin}/bin" }
            }
            svg {
                role: "img",
                "aria-label": "RMS voltage by frequency, earliest time at top",
                width: "100%",
                height: "124",
                view_box: "0 0 {width} {height}",
                preserve_aspect_ratio: "none",
                shape_rendering: "crispEdges",
                for (i, row) in s.rows.iter().enumerate() {
                    g {
                        for (j, [color, hint]) in row.iter().enumerate() {
                            rect {
                                x: "{j}",
                                y: "{i}",
                                width: "1",
                                height: "1",
                                fill: "{color}",
                                title { "{hint}" }
                            }
                        }
                    }
                }
            }
            div { class: "receiver-row",
                span { "↓ {s.period}" }
                span { "Peak {s.peak} RMS · 80 dB scale" }
            }
        }
    }
}

#[derive(Deserialize)]
struct Spectrum {
    density: bool,
    peak: Option<String>,
    points: Option<String>,
    marker: Option<f64>,
    limits: Vec<(String, f64, f64, f64, f64)>,
    top: f64,
    bottom: f64,
    labels: [String; 3],
}
crate::instrument_view!(SignalSpectrum, Spectrum, (), spectrum);
fn spectrum(view: &Spectrum, _: Callback<()>) -> Element {
    let [first, info, last] = &view.labels;
    rsx! {
        div { class: "receiver-row",
            b {
                if view.density {
                    "Latest spectrum"
                } else {
                    "Spectrum"
                }
            }
            if let Some(peak) = &view.peak {
                span { "Peak {peak}" }
            }
        }
        div { class: if view.density { "receiver-grid sa-spectrum sa-tall" } else { "receiver-grid sa-spectrum" },
            if view.density {
                {slot("canvas")}
            }
            svg {
                view_box: "0 0 1000 300",
                preserve_aspect_ratio: "none",
                role: "img",
                "aria-label": "RMS voltage spectrum",
                if let Some(points) = &view.points {
                    polyline { points: "{points}" }
                }
                if let Some(marker) = view.marker {
                    line {
                        x1: marker,
                        x2: marker,
                        y1: 0,
                        y2: 300,
                    }
                }
                for (name, start, lo, stop, hi) in &view.limits {
                    line {
                        class: "sa-{name}",
                        x1: "{start}",
                        y1: "{lo}",
                        x2: "{stop}",
                        y2: "{hi}",
                    }
                }
            }
            small { "{view.top} dBV" }
            small { "{view.bottom} dBV" }
        }
        div { class: "receiver-row",
            span { "{first}" }
            strong { "{info}" }
            span { "{last}" }
        }
    }
}
