use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::{Deserialize, Serialize};
use std::{cell::OnceCell, fmt::Write as _};
use wasm_bindgen::JsCast;

use crate::instruments::units::{quantity, reading};

const LEFT: f64 = 85.0;
const WIDTH: f64 = 588.0 - LEFT;

const COLORS: [&str; 8] = [
    "#6bc6ff", "#64e0b0", "#ffba62", "#f789a9", "#bd9bff", "#faea80", "#a9deff", "#fc8a5d",
];
const STROKES: [&str; 8] = [
    "", "8 4", "2 3", "12 3 2 3", "5 3", "14 5", "6 3 1 3", "10 5 2 5",
];

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Mode {
    Diode,
    Input,
    Output,
    Transfer,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sweep {
    device: String,
    saturation_a: f64,
    emission: f64,
    beta: f64,
    beta_exponent: f64,
    early_v: f64,
    mode: Mode,
    temperatures_c: Vec<f64>,
    biases: Vec<f64>,
    start_v: f64,
    stop_v: f64,
    points: u32,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Curve {
    temperature_c: f64,
    bias: Option<f64>,
    samples: Vec<[f64; 2]>,
}
#[derive(Deserialize)]
struct Capture {
    request: Sweep,
    curves: Vec<Curve>,
    // A cursor move or bias change only affects the inspection markers.
    #[serde(skip)]
    graphs: [OnceCell<Option<Graph>>; 2],
}

impl Sweep {
    const fn initial_cursor(&self, last: u32) -> usize {
        let tenths = if matches!(self.mode, Mode::Output) {
            6
        } else {
            9
        };
        ((last * tenths + 5) / 10) as usize
    }

    const fn axes(&self) -> (&'static str, &'static str) {
        match self.mode {
            Mode::Diode => ("VAK", "ID"),
            Mode::Input => ("VBE", "IB"),
            Mode::Output => ("VCE", "IC"),
            Mode::Transfer => ("VBE", "IC"),
        }
    }
    fn x(&self, v: f64) -> f64 {
        let fraction = (v - self.start_v.min(self.stop_v)) / (self.stop_v - self.start_v).abs();
        fraction.mul_add(WIDTH, LEFT)
    }
    fn bias_label(&self, value: f64) -> String {
        if matches!(self.mode, Mode::Output) {
            format!("IB {}", reading(value, "A"))
        } else {
            format!("VCE {}", reading(value, "V"))
        }
    }
    fn color(&self, curve: &Curve) -> &'static str {
        COLORS[self
            .temperatures_c
            .iter()
            .position(|v| v.to_bits() == curve.temperature_c.to_bits())
            .unwrap_or_default()
            % COLORS.len()]
    }
    fn bias(&self, curve: &Curve) -> usize {
        self.biases
            .iter()
            .position(|v| Some(v.to_bits()) == curve.bias.map(f64::to_bits))
            .unwrap_or_default()
    }
}
struct Grid {
    x: f64,
    y: f64,
    current: String,
    voltage: String,
}
struct Line {
    path: String,
    bias: usize,
    color: &'static str,
    stroke: &'static str,
}
struct Graph {
    label: String,
    grid: Vec<Grid>,
    lines: Vec<Line>,
    min: f64,
    max: f64,
    log: bool,
}

fn scaled(i: f64, log: bool) -> f64 {
    if log { i.abs().log10() } else { i }
}
impl Graph {
    fn y(&self, i: f64) -> Option<f64> {
        let fraction = (scaled(i, self.log) - self.min) / (self.max - self.min);
        let y = fraction.mul_add(-218.0, 232.0);
        y.is_finite().then_some(y)
    }
    fn new(capture: &Capture, log: bool) -> Option<Self> {
        let request = &capture.request;
        let (vx, current) = request.axes();
        let temps = request
            .temperatures_c
            .iter()
            .map(f64::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        let mut min = if log { f64::INFINITY } else { 0.0 };
        let mut max = if log { f64::NEG_INFINITY } else { 0.0 };
        for sample in capture.curves.iter().flat_map(|curve| &curve.samples) {
            let i = scaled(sample[1], log);
            if i.is_finite() {
                min = min.min(i);
                max = max.max(i);
            }
        }
        if !min.is_finite() {
            return None;
        }
        if log {
            min = min.floor();
            max = max.ceil();
        }
        if min >= max {
            min -= 1.0;
            max += 1.0;
        }
        let grid = (0..=5)
            .map(|i| {
                let f = f64::from(i) / 5.0;
                let v = f.mul_add(
                    (request.stop_v - request.start_v).abs(),
                    request.start_v.min(request.stop_v),
                );
                let a = f.mul_add(max - min, min);
                Grid {
                    x: request.x(v),
                    y: f.mul_add(-218.0, 232.0),
                    current: quantity(if log { 10.0_f64.powf(a) } else { a }, "A", 2),
                    voltage: quantity(v, "V", 2),
                }
            })
            .collect();
        let mut graph = Self {
            label: format!("{current} versus {vx} at {temps} °C"),
            grid,
            lines: Vec::new(),
            min,
            max,
            log,
        };
        for curve in &capture.curves {
            let mut path = String::new();
            let mut command = 'M';
            for &[v, i] in &curve.samples {
                if let Some(y) = graph.y(i) {
                    let x = request.x(v);
                    let _ = write!(path, "{command}{x:.2} {y:.2}");
                    command = 'L';
                } else {
                    command = 'M';
                }
            }
            let bias = request.bias(curve);
            graph.lines.push(Line {
                path,
                bias,
                color: request.color(curve),
                stroke: STROKES[bias % STROKES.len()],
            });
        }
        Some(graph)
    }
}
struct Row {
    temperature: f64,
    color: &'static str,
    current: String,
    delta: String,
    y: Option<f64>,
}
#[derive(Serialize)]
#[serde(tag = "type")]
struct ExportCommand {
    name: String,
    header: String,
    rows: Vec<Vec<serde_json::Value>>,
}

impl Capture {
    fn export(&self) -> ExportCommand {
        use serde_json::json;
        let r = &self.request;
        let mode = match r.mode {
            Mode::Diode => "diode",
            Mode::Input => "input",
            Mode::Output => "output",
            Mode::Transfer => "transfer",
        };
        let (x, y) = r.axes();
        let diode = r.device == "diode";
        let bias = if diode {
            ""
        } else if matches!(r.mode, Mode::Output) {
            "IB_A,"
        } else {
            "VCE_V,"
        };
        let mut rows = Vec::new();
        for curve in &self.curves {
            for [voltage, current] in &curve.samples {
                let mut row = vec![json!(r.device), json!(mode), json!(curve.temperature_c)];
                if let Some(bias) = curve.bias {
                    row.push(json!(bias));
                }
                row.extend([
                    json!(voltage),
                    json!(current),
                    json!(r.saturation_a),
                    json!(r.emission),
                ]);
                row.extend(if diode {
                    [json!(""), json!(""), json!("")]
                } else {
                    [json!(r.beta), json!(r.beta_exponent), json!(r.early_v)]
                });
                rows.push(row);
            }
        }
        ExportCommand {
            name: format!("{}-{mode}.csv", r.device),
            header: format!("device,mode,temperature_C,{bias}{x}_V,{y}_A,IS_A,N,BF,XTB,VAF_V"),
            rows,
        }
    }
}
crate::instrument_view!(CharacteristicPlot, Capture, ExportCommand, plot);
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "Clamped to the bounds of the sample array before rounding"
)]
fn sample_index(x: f64, last: u32, descending: bool) -> usize {
    let fraction = ((x - LEFT) / WIDTH).clamp(0.0, 1.0);
    let normalized = if descending { 1.0 - fraction } else { fraction };
    (normalized * f64::from(last)).round() as usize
}
fn pointer_x(pointer: &web_sys::PointerEvent) -> Option<f64> {
    let svg = pointer
        .target()?
        .dyn_into::<web_sys::Element>()
        .ok()?
        .closest("svg")
        .ok()??;
    // Both coordinates are in viewport pixels, including desktop zoom.
    let bounds = svg.get_bounding_client_rect();
    (bounds.width() > 0.0)
        .then(|| 612.0 * (f64::from(pointer.client_x()) - bounds.left()) / bounds.width())
}

fn plot(capture: &Capture, send: Callback<ExportCommand>) -> Element {
    let source = use_context::<Signal<Capture>>();
    let request = &capture.request;
    let last = request.points.saturating_sub(1);
    let descending = request.stop_v < request.start_v;
    let (vx, current) = request.axes();
    let mut logarithmic = use_signal(|| false);
    let mut selected = use_signal(|| 0);
    let mut position = use_signal(|| request.initial_cursor(last));
    let cursor = position().min(last as usize);
    let log = logarithmic();
    let bias = selected();
    let graph = capture.graphs[usize::from(log)].get_or_init(|| Graph::new(capture, log));
    let curves: Vec<_> = capture
        .curves
        .iter()
        .filter(|c| request.bias(c) == bias)
        .collect();
    let Some(first) = curves.first() else {
        return rsx! {p{role:"alert","Incomplete characteristic sweep."}};
    };
    let Some(&[v, base]) = first.samples.get(cursor) else {
        return rsx! {p{role:"alert","Incomplete characteristic sweep."}};
    };
    let voltage = reading(v, "V");
    let x = request.x(v);
    let reference = first.temperature_c;
    let rows: Vec<_> = curves
        .iter()
        .filter_map(|curve| {
            let i = curve.samples.get(cursor)?[1];
            Some(Row {
                temperature: curve.temperature_c,
                color: request.color(curve),
                current: reading(i, "A"),
                delta: reading(i - base, "A"),
                y: graph.as_ref().and_then(|g| g.y(i)),
            })
        })
        .collect();
    rsx! {
        section {class:"dmm-plot",aria_label:"Measured characteristic curves",
            div {class:"dmm-trace-row",
                strong {if log {"|{current}|"}else{"{current}"} " vs {vx}"}
                label {input {r#type:"checkbox",checked:log,
                    onchange:move|e|logarithmic.set(e.checked())} " Log |I|"}
                button {r#type:"button",class:"vi-key",onclick:move |_|send.call(source.peek().export()),"Export curves CSV"}
            }
            if let Some(graph)=graph {
                svg {view_box:"0 0 612 265",role:"img","aria-label":"{graph.label}",
                    onpointermove:move|event|{
                        if let Some(x) = pointer_x(&event.as_web_event()) {
                            let index = sample_index(x, last, descending);
                            if index != *position.peek() {
                                position.set(index);
                            }
                        }
                    },
                    for tick in &graph.grid {
                        g {class:"dmm-graticule",
                            path {d:"M85 {tick.y}H588M{tick.x} 14V232"}
                            text {x:"75",y:"{tick.y+4.0}",text_anchor:"end","{tick.current}"}
                            text {x:"{tick.x}",y:"253",text_anchor:"middle","{tick.voltage}"}
                        }
                    }
                    for line in &graph.lines {
                        path {d:"{line.path}",fill:"none",stroke_width:"2",opacity:if line.bias==bias {"1"}else{"0.48"},
                            stroke:"{line.color}",stroke_dasharray:"{line.stroke}"}
                    }
                    path {d:"M{x} 14V232",stroke:"#fff9",stroke_dasharray:"3 3"}
                    for row in &rows {
                        if let Some(y)=row.y {circle {cx:"{x}",cy:"{y}",r:"4",fill:"{row.color}",stroke:"#0a1a22"}}
                    }
                }
            }else{p {"No nonzero currents for a logarithmic plot."}}
            if !request.biases.is_empty(){
                div {class:"dmm-trace-row",role:"group",aria_label:"Inspect bias",
                    for (index,value) in request.biases.iter().enumerate(){
                        button {r#type:"button",aria_pressed:"{index==bias}",onclick:move |_|selected.set(index),
                            svg {width:"26",height:"10","aria-hidden":"true",path {d:"M1 5H25",stroke:"currentColor",stroke_dasharray:STROKES[index%STROKES.len()]}}
                            {request.bias_label(*value)}}
                    }
                }
            }
            label {class:"dmm-cursor","{vx} · {voltage}"
                input {r#type:"range",min:"0",max:"{last}",value:"{cursor}",aria_label:"Curve cursor",
                    aria_valuetext:"{voltage}",oninput:move |e|if let Ok(index)=e.value().parse(){position.set(index)}}
            }
            table {
                thead {tr {th {"Junction"} th {"{current}"} th {"Δ vs {reference} °C"}}}
                tbody {for row in &rows{
                    tr {th {color:"{row.color}","● {row.temperature} °C"} td {"{row.current}"} td {"{row.delta}"}}
                }}
            }
        }
    }
}
