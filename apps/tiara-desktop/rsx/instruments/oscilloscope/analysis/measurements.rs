use super::super::fields::choice;
use crate::instruments::controls::{key, slot};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct Thresholds {
    source: String,
    label: String,
    percent: bool,
    method: String,
}
#[derive(Serialize, Clone)]
#[serde(tag = "type")]
enum ThresholdCommand {
    DefaultsCommand,
    PercentCommand { percent: bool },
    MethodCommand { method: String },
}
crate::instrument_view!(AnalysisThresholds, Thresholds, ThresholdCommand, thresholds);
fn thresholds(view: &Thresholds, send: Callback<ThresholdCommand>) -> Element {
    let unit = if view.percent { "%" } else { &view.label };
    rsx! {
        details {
            summary {"{view.source} thresholds · {unit}"}
            div {class:"sa-grid",
                {choice("Threshold type",if view.percent {"%"}else{"absolute"},[("%","Percent"),("absolute","Absolute")],
                    move |s|send.call(ThresholdCommand::PercentCommand{percent:s=="%"}))}
                {choice("Top / base",&view.method,[("auto","Plateaus"),("extrema","Extrema"),("manual","Manual")],
                    move |method|send.call(ThresholdCommand::MethodCommand{method}))}
                {slot("lower")} {slot("middle")} {slot("upper")}
                if view.method=="manual" {{slot("base")} {slot("top")}}
                {key("Defaults",None,false,send,ThresholdCommand::DefaultsCommand)}
            }
            small {"Keep lower < middle < upper. Percent thresholds span base to top."}
        }
    }
}

#[derive(Deserialize)]
struct Stats {
    count: usize,
    min: String,
    max: String,
    mean: String,
    deviation: String,
}
#[derive(Deserialize)]
struct Reading {
    title: String,
    value: String,
    data: Option<Stats>,
}
#[derive(Deserialize)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Source pairing, duplicate results and zoom visibility are separate settings"
)]
struct Measurements {
    quantity: String,
    names: Vec<(String, String)>,
    pair: bool,
    first: String,
    second: String,
    added: bool,
    zoom: bool,
    available: bool,
    readings: Vec<Reading>,
}
#[derive(Serialize, Clone)]
#[serde(tag = "type")]
enum MeasurementCommand {
    QuantityCommand { quantity: String },
    EdgeCommand { field: &'static str, edge: String },
    RegionCommand { zoom: bool },
    AddCommand,
    ResetCommand,
    RemoveCommand { index: usize },
}
crate::instrument_view!(
    AnalysisMeasurements,
    Measurements,
    MeasurementCommand,
    measurements
);
fn measurements(view: &Measurements, send: Callback<MeasurementCommand>) -> Element {
    rsx! {
        div {class:"sa-grid",
            {slot("a")}
            {choice("Measurement",&view.quantity,view.names.iter().map(|(id,name)|(id,name)),move|quantity|send.call(MeasurementCommand::QuantityCommand{quantity}))}
            if view.pair {
                {slot("b")}
                for (field,title,value) in [("first","Edge A",&view.first),("second","Edge B",&view.second)] {
                    {choice(title,value,[("rising","Rising"),("falling","Falling")],move|edge|send.call(MeasurementCommand::EdgeCommand{field,edge}))}
                }
            }
            {key("Add result",None,view.added,send,MeasurementCommand::AddCommand)}
            label {"Measure region"
                select {value:if view.zoom {"zoom"}else{"main"},
                    onchange:move|e|send.call(MeasurementCommand::RegionCommand{zoom:e.value()=="zoom"}),
                    option {value:"main","Main"} option {value:"zoom",disabled:!view.available,"Zoom"}
                }
            }
        }
        if view.pair {small {"First complete edges, B minus A. Phase uses A’s first cycle, wrapped to [−180°, 180°)."}}
        if view.zoom && !view.available {small {"Enable zoom or switch to Main."}}
        {slot("primary")} {slot("secondary")}
        if !view.readings.is_empty() {
            div {class:"sa-grid",
                {slot("window")}
                {key("Reset statistics",None,false,send,MeasurementCommand::ResetCommand)}
            }
            for (index,row) in view.readings.iter().enumerate(){
                div {class:"sa-result",
                    button {r#type:"button",aria_label:"Remove {row.title}",onclick:move |_|send.call(MeasurementCommand::RemoveCommand{index}),"×"}
                    "{row.title}" output {"{row.value}"}
                    if let Some(data)=&row.data {
                        small {"n {data.count} · Min {data.min} · Max {data.max}" br {} "Mean {data.mean} · σ {data.deviation}"}
                    } else {small {"No samples"}}
                }
            }
            small {"Times relative to trigger or record centre. Pulses need both edges. A dash means insufficient data."}
        }
    }
}

#[derive(Deserialize)]
struct Tracking {
    axis: String,
    linked: bool,
    hits: Vec<String>,
    delta: Option<String>,
}
#[derive(Serialize, Clone)]
#[serde(tag = "type")]
enum TrackingCommand {
    AxisCommand { axis: String },
    LinkCommand,
}
crate::instrument_view!(AnalysisTracking, Tracking, TrackingCommand, tracking);
fn tracking(view: &Tracking, send: Callback<TrackingCommand>) -> Element {
    rsx! {
        div {class:"sa-grid",
            {choice("Tracking",&view.axis,[("off","Off"),("seconds","X → Y"),("value","Y → X")],move|axis|send.call(TrackingCommand::AxisCommand{axis}))}
            {key("Link cursors",Some(view.linked),view.axis=="off",send,TrackingCommand::LinkCommand)}
        }
        if view.axis!="off"{
            for (i,hit) in view.hits.iter().enumerate(){
                div {class:"sa-result",
                    div {class:"sa-grid",div {"data-rsx-slot":"cursor{i}"}}
                    output {"{hit}"}
                }
            }
        }
        if let Some(delta)=&view.delta {small {"Δt {delta}"}}
        small {"Times relative to trigger or record centre. Y → X chooses the nearest intersection, earlier on a tie."}
    }
}
