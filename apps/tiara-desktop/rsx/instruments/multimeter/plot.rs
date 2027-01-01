use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct Grid {
    x: f64,
    y: f64,
    current: String,
    voltage: String,
}
#[derive(Deserialize)]
struct Line {
    path: String,
    selected: bool,
    color: String,
    stroke: String,
}
#[derive(Deserialize)]
struct Graph {
    label: String,
    grid: Vec<Grid>,
    lines: Vec<Line>,
    x: f64,
}
#[derive(Deserialize)]
struct Row {
    temperature: f64,
    color: String,
    current: String,
    delta: String,
    y: Option<f64>,
}
#[derive(Deserialize)]
struct Plot {
    log: bool,
    current: String,
    vx: String,
    graph: Option<Graph>,
    rows: Vec<Row>,
    bias: usize,
    points: usize,
    cursor: usize,
    voltage: String,
    reference: f64,
    biases: Vec<(String, String)>,
}
#[derive(Serialize)]
#[serde(tag = "type")]
enum PlotCommand {
    LogCommand { enabled: bool },
    ExportCommand,
    BiasCommand { index: usize },
    InspectCommand { index: usize },
}
crate::instrument_view!(CharacteristicPlot, Plot, PlotCommand, plot);
fn plot(view: &Plot, send: Callback<PlotCommand>) -> Element {
    rsx! {
        section {class:"dmm-plot",aria_label:"Measured characteristic curves",
            div {class:"dmm-trace-row",
                strong {if view.log {"|{view.current}|"}else{"{view.current}"} " vs {view.vx}"}
                label {input {r#type:"checkbox",checked:view.log,
                    onchange:move|e|send.call(PlotCommand::LogCommand{enabled:e.checked()})} " Log |I|"}
                button {r#type:"button",class:"vi-key",onclick:move |_|send.call(PlotCommand::ExportCommand),"Export curves CSV"}
            }
            if let Some(graph)=&view.graph {
                svg {view_box:"0 0 612 265",role:"img","aria-label":"{graph.label}",
                    for tick in &graph.grid {
                        g {class:"dmm-graticule",
                            path {d:"M85 {tick.y}H588M{tick.x} 14V232"}
                            text {x:"75",y:"{tick.y+4.0}",text_anchor:"end","{tick.current}"}
                            text {x:"{tick.x}",y:"253",text_anchor:"middle","{tick.voltage}"}
                        }
                    }
                    for line in &graph.lines {
                        path {d:"{line.path}",fill:"none",stroke_width:"2",opacity:if line.selected {"1"}else{"0.48"},
                            stroke:"{line.color}",stroke_dasharray:"{line.stroke}"}
                    }
                    path {d:"M{graph.x} 14V232",stroke:"#fff9",stroke_dasharray:"3 3"}
                    for row in &view.rows {
                        if let Some(y)=row.y {circle {cx:"{graph.x}",cy:"{y}",r:"4",fill:"{row.color}",stroke:"#0a1a22"}}
                    }
                }
            }else{p {"No nonzero currents for a logarithmic plot."}}
            if !view.biases.is_empty(){
                div {class:"dmm-trace-row",role:"group",aria_label:"Inspect bias",
                    for (index,(label,stroke)) in view.biases.iter().enumerate(){
                        button {r#type:"button",aria_pressed:"{index==view.bias}",onclick:move |_|send.call(PlotCommand::BiasCommand{index}),
                            svg {width:"26",height:"10","aria-hidden":"true",path {d:"M1 5H25",stroke:"currentColor",stroke_dasharray:"{stroke}"}}
                            "{label}"}
                    }
                }
            }
            label {class:"dmm-cursor","{view.vx} · {view.voltage}"
                input {r#type:"range",min:"0",max:"{view.points-1}",value:"{view.cursor}",aria_label:"Curve cursor",
                    aria_valuetext:"{view.voltage}",oninput:move |e|if let Ok(index)=e.value().parse(){send.call(PlotCommand::InspectCommand{index})}}
            }
            table {
                thead {tr {th {"Junction"} th {"{view.current}"} th {"Δ vs {view.reference} °C"}}}
                tbody {for row in &view.rows{
                    tr {th {color:"{row.color}","● {row.temperature} °C"} td {"{row.current}"} td {"{row.delta}"}}
                }}
            }
        }
    }
}
