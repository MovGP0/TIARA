use crate::instruments::{power::Tick, units::reading};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use std::fmt::Write as _;

#[derive(Deserialize)]
struct Report {
    #[serde(rename = "periodSeconds")]
    period: u32,
    running: bool,
    stop: Option<String>,
    samples: Vec<Sample>,
    analysis: Option<ResultData>,
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum RecorderCommand {
    StartCommand {
        period: u32,
    },
    StopCommand,
    ExportRecordCommand {
        header: String,
        rows: Vec<Vec<String>>,
    },
    AnalyzeCommand {
        analyze: Window,
    },
    ClearRecordCommand,
}

crate::instrument_view!(SupplyRecorder, Report, RecorderCommand, recorder);

// Number inputs also accept decimal and exponent forms of whole seconds.
fn whole_seconds(text: &str) -> Option<u32> {
    let value = text.parse::<f64>().ok()?;
    value.to_string().parse().ok()
}

fn recorder(view: &Report, send: Callback<RecorderCommand>) -> Element {
    let running = view.running;
    let report = use_context::<Signal<Report>>();
    let count = view.samples.len();
    let elapsed = view.samples.last().map_or(0, |sample| sample.seconds);
    let ready = count > 0;
    let mut draft = use_signal(|| view.period.to_string());
    let text = if ready || running {
        view.period.to_string()
    } else {
        draft()
    };
    let period = whole_seconds(&text).filter(|n| (1..=99_999).contains(n));
    let status = if running {
        "Recording"
    } else if view.stop.as_deref() == Some("full") {
        "Memory full"
    } else if ready {
        "Stopped"
    } else {
        "Ready"
    };
    rsx! {
        div {class:"supply-recorder",
            div { class:"power-keys",
                label { "Period (s)"
                    input { r#type: "number", min:1, max:99999, disabled: running || ready,
                        aria_invalid: "{period.is_none()}", value:"{text}",
                        oninput:move |e| draft.set(e.value()) }
                }
                button { class:"vi-key", r#type:"button", disabled: !running && (period.is_none() || ready),
                    onclick:move |_| if running{send.call(RecorderCommand::StopCommand)}else if let Some(period)=period{send.call(RecorderCommand::StartCommand{period})},
                    if running { "Stop recorder" } else { "Start recorder" }
                }
                button { class:"vi-key", r#type:"button", disabled: running || !ready,
                    onclick:move |_| send.call(export(&report.read().samples)), "Export record" }
                button { class:"vi-key", r#type:"button", disabled: running || !ready,
                    onclick:move |_| send.call(RecorderCommand::ClearRecordCommand), "Clear record" }
            }
            div { class:"recorder-summary",
                strong { "{status}" } span { "{count} / 2048 samples · {elapsed} s" }
            }
            if period.is_none() { small { role:"alert", "Enter a whole period from 1 to 99999 seconds." } }
            if view.stop.as_deref()==Some("clockLimit") {
                small { role:"alert", "The next sample exceeds the simulation clock. Recording stopped." }
            }
            if !ready || running {
                small { "All three channels are sampled together every period. Disabled outputs read zero."
                    if running { " Stop the recorder to analyze the samples." }
                }
            }
            if ready && !running {Analyzer { send }}
        }
    }
}

fn export(samples: &[Sample]) -> RecorderCommand {
    let timed = samples.iter().any(|sample| sample.at_ps.is_some());
    let mut header = String::from("elapsed_s,channel,volts,amperes,watts");
    if timed {
        header.push_str(",time_ps,time_s");
    }
    let mut rows = Vec::new();
    for sample in samples {
        for (index, channel) in sample.channels.iter().enumerate() {
            let mut row = vec![
                sample.seconds.to_string(),
                (index + 1).to_string(),
                channel.volts.to_string(),
                channel.amperes.to_string(),
                channel.watts.to_string(),
            ];
            if timed {
                row.extend(sample.at_ps.map_or_else(Default::default, |tick| {
                    [tick.ps().to_string(), tick.seconds()]
                }));
            }
            rows.push(row);
        }
    }
    RecorderCommand::ExportRecordCommand { header, rows }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sample {
    seconds: u32,
    at_ps: Option<Tick>,
    channels: Vec<Channel>,
}
#[derive(Deserialize)]
struct Channel {
    volts: f64,
    amperes: f64,
    watts: f64,
}
#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Measure {
    Voltage,
    Current,
    Power,
}
impl Measure {
    const fn description(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Voltage => ("voltage", "Voltage", "V"),
            Self::Current => ("current", "Current", "A"),
            Self::Power => ("power", "Power", "W"),
        }
    }
    const fn value(self, channel: &Channel) -> f64 {
        match self {
            Self::Voltage => channel.volts,
            Self::Current => channel.amperes,
            Self::Power => channel.watts,
        }
    }
}
#[derive(Deserialize, Serialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
struct Window {
    channel: u8,
    quantity: Measure,
    start_seconds: u32,
    end_seconds: u32,
}
#[derive(Deserialize)]
struct ResultData {
    #[serde(flatten)]
    window: Window,
    mean: f64,
    variance: f64,
    minimum: f64,
    maximum: f64,
    range: f64,
    count: usize,
}
struct Analysis {
    channel: u8,
    quantity: String,
    label: String,
    unit: String,
    start: String,
    end: String,
    lower: u32,
    upper: u32,
    table: bool,
    current: Option<Cursor>,
}
struct Cursor {
    time: String,
    elapsed: u32,
    value: String,
    index: usize,
    total: usize,
    graph: Option<Graph>,
    rows: Vec<Row>,
    result: Option<Stats>,
}
struct Graph {
    high: String,
    low: String,
    interval: String,
    trace: String,
    dots: Vec<[f64; 2]>,
    cursor: [f64; 2],
}
struct Row {
    index: usize,
    elapsed: u32,
    value: String,
}
struct Stats {
    mean: String,
    variance: String,
    range: String,
    count: usize,
    minimum: String,
    maximum: String,
}

// The table and variance show significant digits without SI prefixes.
fn significant(value: f64, decimals: usize) -> String {
    if value == 0.0 {
        return "0".into();
    }
    let scientific = format!("{value:.decimals$e}");
    let Some((mantissa, power)) = scientific.split_once('e') else {
        return scientific;
    };
    let exponent = power.parse::<i32>().unwrap_or_default();
    if (-6..21).contains(&exponent) {
        return scientific.parse::<f64>().unwrap_or(value).to_string();
    }
    let short = mantissa.trim_end_matches('0').trim_end_matches('.');
    format!("{short}e{exponent:+}")
}

struct Point {
    time: Option<Tick>,
    elapsed: u32,
    value: f64,
}

fn graph(points: &[Point], index: usize, unit: &str) -> Graph {
    let low = points.iter().map(|p| p.value).fold(f64::INFINITY, f64::min);
    let high = points
        .iter()
        .map(|p| p.value)
        .fold(f64::NEG_INFINITY, f64::max);
    let pad = 0.1
        * if high > low {
            high - low
        } else if high != 0.0 {
            high.abs()
        } else {
            1.0
        };
    let first = points[0].elapsed;
    let last = points[points.len() - 1].elapsed;
    let mut trace = String::new();
    let mut dots = Vec::new();
    let mut cursor = [0.0; 2];
    for (i, p) in points.iter().enumerate() {
        let x = if first == last {
            200.0
        } else {
            4.0 + 392.0 * f64::from(p.elapsed - first) / f64::from(last - first)
        };
        let y = 120.0 * (high - p.value + pad) / (2.0_f64.mul_add(pad, high - low));
        if i > 0 {
            trace.push(' ');
        }
        let _ = write!(trace, "{x},{y}");
        if points.len() <= 64 {
            dots.push([x, y]);
        }
        if i == index {
            cursor = [x, y];
        }
    }
    Graph {
        high: reading(high + pad, unit),
        low: reading(low - pad, unit),
        interval: format!("{first} – {last} s"),
        trace,
        dots,
        cursor,
    }
}
fn cursor(capture: &Report, window: Window, position: usize, table: bool) -> Option<Cursor> {
    let points: Vec<_> = capture
        .samples
        .iter()
        .filter(|s| (window.start_seconds..=window.end_seconds).contains(&s.seconds))
        .filter_map(|s| {
            Some(Point {
                time: s.at_ps,
                elapsed: s.seconds,
                value: window.quantity.value(
                    s.channels
                        .get(usize::from(window.channel.checked_sub(1)?))?,
                ),
            })
        })
        .collect();
    let index = position.min(points.len().checked_sub(1)?);
    let sample = &points[index];
    let unit = window.quantity.description().2;
    let result = capture
        .analysis
        .as_ref()
        .filter(|r| r.window == window)
        .map(|r| Stats {
            count: r.count,
            mean: reading(r.mean, unit),
            range: reading(r.range, unit),
            variance: significant(r.variance, 6),
            minimum: reading(r.minimum, unit),
            maximum: reading(r.maximum, unit),
        });
    let first = index.saturating_sub(2).min(points.len().saturating_sub(5));
    let rows = if table {
        points
            .iter()
            .enumerate()
            .skip(first)
            .take(5)
            .map(|(index, p)| Row {
                index,
                elapsed: p.elapsed,
                value: significant(p.value, 9),
            })
            .collect()
    } else {
        Vec::new()
    };
    Some(Cursor {
        index,
        rows,
        result,
        total: points.len(),
        elapsed: sample.elapsed,
        value: reading(sample.value, unit),
        time: sample
            .time
            .map_or_else(String::new, |t| format!("t = {} s", t.seconds())),
        graph: (!table).then(|| graph(&points, index, unit)),
    })
}
#[component]
fn Analyzer(send: Callback<RecorderCommand>) -> Element {
    let report = use_context::<Signal<Report>>();
    let capture = report.read();
    let lower = capture.samples.first().map_or(0, |p| p.seconds);
    let upper = capture.samples.last().map_or(0, |p| p.seconds);
    let initial = capture.analysis.as_ref().map_or(
        Window {
            channel: 1,
            quantity: Measure::Voltage,
            start_seconds: lower,
            end_seconds: upper,
        },
        |r| r.window,
    );
    let mut channel = use_signal(|| initial.channel);
    let mut measure = use_signal(|| initial.quantity);
    let mut table = use_signal(|| false);
    let mut start = use_signal(|| initial.start_seconds.to_string());
    let mut end = use_signal(|| initial.end_seconds.to_string());
    let mut position = use_signal(|| 0);
    let window = whole_seconds(&start())
        .zip(whole_seconds(&end()))
        .filter(|&(a, b)| lower <= a && a <= b && b <= upper)
        .map(|(start_seconds, end_seconds)| Window {
            channel: channel(),
            quantity: measure(),
            start_seconds,
            end_seconds,
        });
    let (id, name, unit) = measure().description();
    let view = &Analysis {
        lower,
        upper,
        channel: channel(),
        quantity: id.into(),
        label: format!("CH{} {name}", channel()),
        unit: unit.into(),
        table: table(),
        start: start(),
        end: end(),
        current: window.and_then(|w| cursor(&capture, w, position(), table())),
    };
    rsx! {
        div { class:"recorder-grid",
            label { "Channel"
                select { value:"{view.channel}",
                    onchange:move |e| if let Ok(value)=e.value().parse() { channel.set(value); },
                    for n in 1..=3 { option { value:"{n}",selected:n==view.channel,"CH{n}" } }
                }
            }
            label { "Quantity"
                select { value:"{view.quantity}", onchange:move |e| measure.set(match e.value().as_str(){"current"=>Measure::Current,"power"=>Measure::Power,_=>Measure::Voltage}),
                    option { value:"voltage", "Voltage" } option { value:"current", "Current" } option { value:"power", "Power" }
                }
            }
            label { "Start (s)"
                input { r#type:"number", min:view.lower, max:view.upper, value:"{view.start}",
                    oninput:move |e| {start.set(e.value());position.set(0);} }
            }
            label { "End (s)"
                input { r#type:"number", min:view.lower, max:view.upper, value:"{view.end}",
                    oninput:move |e| {end.set(e.value());position.set(0);} }
            }
        }
        div { class:"power-keys",
            for (name,show_table) in [("Graph",false),("Table",true)] {
                button { class:"vi-key", r#type:"button", aria_pressed:"{view.table==show_table}",
                    onclick:move |_| table.set(show_table),
                    span { class:"vi-lamp", aria_hidden:"true" } "{name}"
                }
            }
            button { class:"vi-key", r#type:"button", disabled:view.current.is_none(),
                onclick:move |_| if let Some(analyze)=window{send.call(RecorderCommand::AnalyzeCommand{analyze})}, "Analyze" }
        }
        if let Some(current)=&view.current { {display(view,current,position)} }
        else { small { role:"alert", "Choose whole seconds from {view.lower} to {view.upper} containing at least one sample." } }
    }
}

fn display(view: &Analysis, current: &Cursor, mut position: Signal<usize>) -> Element {
    let mut description = format!("{} s, {}", current.elapsed, current.value);
    if !current.time.is_empty() {
        description.push_str(", ");
        description.push_str(&current.time);
    }
    rsx! {
        div { class:"recorder-display", "data-channel":"{view.channel}",
            if let Some(graph) = &current.graph { {plot(graph,&view.label)} } else {
                table { aria_label:"Recorded samples",
                    thead { tr { th { "Sample" } th { "Elapsed (s)" } th { "{view.label} ({view.unit})" } } }
                    tbody {
                        for row in &current.rows {
                            tr { aria_current:"{row.index == current.index}",
                                td { "{row.index+1}" } td { "{row.elapsed}" } td { "{row.value}" }
                            }
                        }
                    }
                }
            }
            div { class:"recorder-cursor",
                span { "{current.elapsed} s · {current.value}" }
                input { r#type:"range", min:0, max:"{current.total-1}", value:"{current.index}", aria_label:"Current sample",
                    aria_valuetext:description,
                    oninput:move |e| if let Ok(value)=e.value().parse() { position.set(value); } }
            }
            if !current.time.is_empty() { small { "{current.time}" } }
            if let Some(result)=&current.result {
                div { class:"recorder-stats", role:"status",
                    span { "Mean " b { "{result.mean}" } }
                    span { "Variance " b { "{result.variance} {view.unit}²" } }
                    span { "Range " b { "{result.range}" } }
                    span { "{result.count} samples · {result.minimum} to {result.maximum}" }
                }
            }
        }
    }
}

fn plot(graph: &Graph, label: &str) -> Element {
    let [x, y] = graph.cursor;
    rsx! {
        div { class:"recorder-graph",
            div { span { "{graph.high}" } b { "{label}" } }
            svg { role:"img", "aria-label":"{label} versus elapsed time", view_box:"0 0 400 120", preserve_aspect_ratio:"none",
                polyline { fill:"none", stroke:"currentColor", stroke_width:2, points:"{graph.trace}" }
                line { x1:x, x2:x, y1:0, y2:120, stroke:"#e1eff8", stroke_dasharray:"3 4" }
                for [cx,cy] in &graph.dots { circle { cx:"{cx}", cy:"{cy}", r:"2.8", fill:"currentColor" } }
                circle { cx:x, cy:y, r:4, fill:"white" }
            }
            div { span { "{graph.low}" } span { "{graph.interval}" } }
        }
    }
}
