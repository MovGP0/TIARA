use dioxus::prelude::*;

pub(super) struct Plane {
    pub(super) scale: f64,
    pub(super) polar: bool,
    pub(super) memory: Option<String>,
    pub(super) data: Option<String>,
    pub(super) markers: Vec<Option<[f64; 2]>>,
}
pub(super) struct Overlay {
    pub(super) lines: Vec<(String, String)>,
    pub(super) failures: Vec<Failure>,
}
pub(super) struct Failure {
    pub(super) index: usize,
    pub(super) x: f64,
    pub(super) y: f64,
    pub(super) label: String,
}
pub(super) struct Response {
    pub(super) title: String,
    pub(super) range: String,
    pub(super) memory: Option<String>,
    pub(super) data: Option<String>,
    pub(super) limits: Option<Overlay>,
    pub(super) markers: Vec<Option<f64>>,
}
pub(super) struct LimitResult {
    pub(super) status: String,
    pub(super) failed: usize,
    pub(super) checked: usize,
}
pub(super) struct Marker {
    pub(super) mode: String,
    pub(super) reading: String,
    pub(super) matching: Option<String>,
}
pub(super) struct Delta {
    pub(super) reference: u8,
    pub(super) text: Option<String>,
}
pub(super) struct Snapshot {
    pub(super) parameter: String,
    pub(super) reference: String,
    pub(super) calibration: String,
    pub(super) normalized: bool,
    pub(super) processing: Option<String>,
    pub(super) memory: bool,
    pub(super) status: Option<LimitResult>,
    pub(super) plane: Option<Plane>,
    pub(super) responses: Vec<Response>,
    pub(super) start: String,
    pub(super) stop: String,
    pub(super) axis: String,
    pub(super) markers: Vec<Marker>,
    pub(super) delta: Option<Delta>,
}
pub(super) fn render(v: &Snapshot) -> Element {
    rsx! {
        div { class: "receiver-screen",
            div { class: "receiver-row",
                b { "{v.parameter} · {v.reference}" }
                span {
                    "{v.calibration}"
                    if v.normalized {
                        " · Normalized"
                    }
                }
            }
            if v.memory || v.processing.is_some() {
                div { class: "receiver-row",
                    if let Some(info) = &v.processing {
                        b { "Data{info}" }
                    }
                    if v.memory {
                        span { color: "#96f2cc", "Memory" }
                    }
                }
            }
            if let Some(s) = v.status.as_ref().filter(|s| s.status != "off") {
                div {
                    role: "status",
                    class: "receiver-row network-limit-status",
                    "data-status": "{s.status}",
                    b { "Limit test · {s.status.to_uppercase()}" }
                    span {
                        if s.status == "pending" {
                            "Waiting for samples in each active limit"
                        } else {
                            "{s.failed} failed · {s.checked} checked"
                        }
                    }
                }
            }
            if let Some(p) = &v.plane {
                {plane(p)}
            } else if v.responses.is_empty() {
                div { class: "receiver-grid" }
            } else {
                for row in &v.responses {
                    {response(row, v.responses.len() > 1)}
                }
            }
            div { class: "receiver-row",
                span { "{v.start}" }
                b { "{v.axis}" }
                span { "{v.stop}" }
            }
            for (i, m) in v.markers.iter().enumerate() {
                div { class: "network-marker",
                    "M{i+1}"
                    if v.delta.as_ref().is_some_and(|d| usize::from(d.reference) == i) {
                        " Ref"
                    }
                    "{m.mode} · {m.reading}"
                    if let Some(info) = &m.matching {
                        div { "{info}" }
                    }
                }
            }
            if let Some(d) = &v.delta {
                if let Some(text) = &d.text {
                    div { class: "receiver-row",
                        b { "Δ M{2-d.reference} − M{d.reference+1}" }
                        span { "{text}" }
                    }
                } else {
                    div { "Δ unavailable" }
                }
            }
        }
    }
}

const fn color(i: usize) -> &'static str {
    if i == 0 { "#72ddff" } else { "#ebbaff" }
}

fn plane(p: &Plane) -> Element {
    const GRID: [f64; 5] = [0.2, 0.5, 1.0, 2.0, 5.0];
    let s = p.scale;
    rsx! {
        svg {
            class: "network-smith",
            view_box: "-{s} -{s} {2.0*s} {2.0*s}",
            role: "img",
            "aria-label": if p.polar { "Polar plot" } else { "Smith chart" },
            circle { r: 100 }
            path { d: "M-100 0H100" }
            if p.polar {
                for radius in [25, 50, 75] {
                    circle { r: radius }
                }
                for angle in [30, 60, 90, 120, 150] {
                    path { d: "M-100 0H100", transform: "rotate({angle})" }
                }
            } else {
                for r in GRID {
                    circle { cx: 100.0 * r / (r + 1.0), r: 100.0 / (r + 1.0) }
                }
                for x in GRID.into_iter().flat_map(|x| [x, -x]) {
                    path { d: reactance_arc(x) }
                }
            }
            if let Some(path) = &p.memory {
                path {
                    d: "{path}",
                    stroke: "#96f2cc",
                    stroke_width: 2,
                    stroke_dasharray: "5 3",
                    vector_effect: "non-scaling-stroke",
                }
            }
            if let Some(path) = &p.data {
                path {
                    d: "{path}",
                    stroke: "#ffda64",
                    stroke_width: 2,
                    vector_effect: "non-scaling-stroke",
                }
            }
            for (i, marker) in p.markers.iter().enumerate() {
                if let Some([x, y]) = marker {
                    circle {
                        cx: *x,
                        cy: *y,
                        r: s / 40.0,
                        fill: color(i),
                    }
                }
            }
        }
    }
}

fn reactance_arc(x: f64) -> String {
    let denominator = x.mul_add(x, 1.0);
    let re = 100.0 * x.mul_add(x, -1.0) / denominator;
    let im = -200.0 * x / denominator;
    let r = 100.0 / x.abs();
    let sweep = u8::from(x < 0.0);
    format!("M {re} {im} A {r} {r} 0 0 {sweep} 100 0")
}

fn response(v: &Response, dual: bool) -> Element {
    rsx! {
        div { class: "receiver-row",
            b { "{v.title}" }
            span { "{v.range}" }
        }
        div { class: "receiver-grid", "data-dual": dual.to_string(),
            svg {
                view_box: "0 0 1000 400",
                preserve_aspect_ratio: "none",
                role: "img",
                "aria-label": "{v.title}",
                if let Some(d) = &v.memory {
                    path {
                        d: "{d}",
                        style: "stroke:#96f2cc;stroke-dasharray:5 3",
                    }
                }
                if let Some(d) = &v.data {
                    path { d: "{d}" }
                }
                if let Some(overlay) = &v.limits {
                    g { class: "network-limit-overlay",
                        for (kind, points) in &overlay.lines {
                            polyline { "data-limit": "{kind}", points: "{points}" }
                        }
                        for f in &overlay.failures {
                            circle {
                                "data-limit-fail": "{f.index}",
                                cx: f.x,
                                cy: f.y,
                                r: 5,
                                "aria-label": "{f.label}",
                                title { "{f.label}" }
                            }
                        }
                    }
                }
                for (i, marker) in v.markers.iter().enumerate() {
                    if let Some(x) = marker {
                        line {
                            x1: *x,
                            x2: *x,
                            y1: 0,
                            y2: 400,
                            style: "stroke:{color(i)}",
                        }
                    }
                }
            }
        }
    }
}
