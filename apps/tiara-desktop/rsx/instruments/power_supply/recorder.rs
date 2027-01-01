use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct Report {
    period: String,
    valid: bool,
    running: bool,
    stop: Option<String>,
    count: usize,
    elapsed: f64,
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum RecorderCommand {
    SetPeriodCommand { value: String },
    ToggleRecordingCommand,
    ExportRecordCommand,
    ClearRecordCommand,
}

crate::instrument_view!(SupplyRecorder, Report, RecorderCommand, recorder);

fn recorder(view: &Report, send: Callback<RecorderCommand>) -> Element {
    let running = view.running;
    let ready = view.count > 0;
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
        div { class:"power-keys",
            label { "Period (s)"
                input { r#type: "number", min:1, max:99999, disabled: running || ready,
                    aria_invalid: "{!view.valid}", value:"{view.period}",
                    oninput:move |e| send.call(RecorderCommand::SetPeriodCommand { value:e.value() }) }
            }
            button { class:"vi-key", r#type:"button", disabled: !running && (!view.valid || ready),
                onclick:move |_| send.call(RecorderCommand::ToggleRecordingCommand),
                if running { "Stop recorder" } else { "Start recorder" }
            }
            button { class:"vi-key", r#type:"button", disabled: running || !ready,
                onclick:move |_| send.call(RecorderCommand::ExportRecordCommand), "Export record" }
            button { class:"vi-key", r#type:"button", disabled: running || !ready,
                onclick:move |_| send.call(RecorderCommand::ClearRecordCommand), "Clear record" }
        }
        div { class:"recorder-summary",
            strong { "{status}" } span { "{view.count} / 2048 samples · {view.elapsed} s" }
        }
        if !view.valid { small { role:"alert", "Enter a whole period from 1 to 99999 seconds." } }
        if view.stop.as_deref()==Some("clockLimit") {
            small { role:"alert", "The next sample exceeds the simulation clock. Recording stopped." }
        }
        if !ready || running {
            small { "All three channels are sampled together every period. Disabled outputs read zero."
                if running { " Stop the recorder to analyze the samples." }
            }
        }
    }
}

#[derive(Deserialize)]
struct Analysis {
    channel: u8,
    quantity: String,
    label: String,
    unit: String,
    start: String,
    end: String,
    lower: f64,
    upper: f64,
    table: bool,
    current: Option<Cursor>,
}
#[derive(Deserialize)]
struct Cursor {
    time: String,
    elapsed: f64,
    value: String,
    index: usize,
    total: usize,
    graph: Option<Graph>,
    rows: Vec<Row>,
    result: Option<Stats>,
}
#[derive(Deserialize)]
struct Graph {
    high: String,
    low: String,
    interval: String,
    trace: String,
    dots: Vec<[f64; 2]>,
    cursor: [f64; 2],
}
#[derive(Deserialize)]
struct Row {
    index: usize,
    elapsed: f64,
    value: String,
}
#[derive(Deserialize)]
struct Stats {
    mean: String,
    variance: String,
    range: String,
    count: usize,
    minimum: String,
    maximum: String,
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum AnalysisCommand {
    SelectChannelCommand { value: u8 },
    MoveCursorCommand { value: usize },
    SelectQuantityCommand { value: String },
    StartCommand { value: String },
    EndCommand { value: String },
    DisplayCommand { table: bool },
    AnalyzeCommand,
}

crate::instrument_view!(SupplyAnalysis, Analysis, AnalysisCommand, analysis);

fn analysis(view: &Analysis, send: Callback<AnalysisCommand>) -> Element {
    rsx! {
        div { class:"recorder-grid",
            label { "Channel"
                select { value:"{view.channel}",
                    onchange:move |e| if let Ok(value)=e.value().parse() { send.call(AnalysisCommand::SelectChannelCommand{value}); },
                    for n in 1..=3 { option { value:"{n}", "CH{n}" } }
                }
            }
            label { "Quantity"
                select { value:"{view.quantity}", onchange:move |e| send.call(AnalysisCommand::SelectQuantityCommand{value:e.value()}),
                    option { value:"voltage", "Voltage" } option { value:"current", "Current" } option { value:"power", "Power" }
                }
            }
            label { "Start (s)"
                input { r#type:"number", min:view.lower, max:view.upper, value:"{view.start}",
                    oninput:move |e| send.call(AnalysisCommand::StartCommand{value:e.value()}) }
            }
            label { "End (s)"
                input { r#type:"number", min:view.lower, max:view.upper, value:"{view.end}",
                    oninput:move |e| send.call(AnalysisCommand::EndCommand{value:e.value()}) }
            }
        }
        div { class:"power-keys",
            for (name,table) in [("Graph",false),("Table",true)] {
                button { class:"vi-key", r#type:"button", aria_pressed:"{view.table==table}",
                    onclick:move |_| send.call(AnalysisCommand::DisplayCommand{table}),
                    span { class:"vi-lamp", aria_hidden:"true" } "{name}"
                }
            }
            button { class:"vi-key", r#type:"button", disabled:view.current.is_none(),
                onclick:move |_| send.call(AnalysisCommand::AnalyzeCommand), "Analyze" }
        }
        if let Some(current)=&view.current { {display(view,current,send)} }
        else { small { role:"alert", "Choose whole seconds from {view.lower} to {view.upper} containing at least one sample." } }
    }
}

fn display(view: &Analysis, current: &Cursor, send: Callback<AnalysisCommand>) -> Element {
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
                    oninput:move |e| if let Ok(value)=e.value().parse() { send.call(AnalysisCommand::MoveCursorCommand{value}); } }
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
