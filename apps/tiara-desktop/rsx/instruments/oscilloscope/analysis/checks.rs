use super::super::fields::choice;
use crate::instruments::controls::{key, slot};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
#[derive(Deserialize)]
struct Distribution {
    horizontal: bool,
    bins: u16,
    height: u16,
    histogram: Option<Histogram>,
}
#[derive(Deserialize)]
struct Histogram {
    bars: Vec<(f64, String)>,
    count: u64,
    peak: u64,
    width: String,
    min: String,
    max: String,
    mean: String,
    deviation: String,
}
#[derive(Serialize, Clone)]
#[serde(tag = "type")]
enum HistogramCommand {
    DirectionCommand { direction: String },
    BinsCommand { bins: u16 },
    HeightCommand { height: u16 },
    ToggleCommand,
    ResetCommand,
}
crate::instrument_view!(AnalysisHistogram, Distribution, HistogramCommand, histogram);
fn histogram(view: &Distribution, send: Callback<HistogramCommand>) -> Element {
    let width = 256.0 / f64::from(view.bins);
    let direction = if view.horizontal {
        "horizontal"
    } else {
        "vertical"
    };
    rsx! {
        div {class:"sa-grid",
            {slot("source")}
            {choice("Distribution",direction,[("vertical","Vertical"),("horizontal","Horizontal")],move|direction|send.call(HistogramCommand::DirectionCommand{direction}))}
            {slot("left")} {slot("right")} {slot("low")} {slot("high")}
            {choice("Bins",&view.bins.to_string(),[8,16,32,64,128].map(|n|(n,n.to_string())),move |s|if let Ok(bins)=s.parse(){send.call(HistogramCommand::BinsCommand{bins})})}
            {choice("Height",&view.height.to_string(),(1..=4).map(|h|(h,format!("{h} div"))),move |s|if let Ok(height)=s.parse(){send.call(HistogramCommand::HeightCommand{height})})}
            {key("Histogram",Some(view.histogram.is_some()),false,send,HistogramCommand::ToggleCommand)}
            {key("Reset histogram",None,view.histogram.is_none(),send,HistogramCommand::ResetCommand)}
        }
        small {if view.horizontal {"Times of crossings at the band centre."}else{"Levels of samples in the selected rectangle."}
            " Changing bins or bounds restarts accumulation."}
        if let Some(h)=&view.histogram {
            div {class:"sa-result",
                svg {view_box:"0 0 256 100",preserve_aspect_ratio:"none",style:"height:{view.height*32}px",role:"img","aria-label":"Histogram counts",
                    for (i,(value,label)) in (0u16..).zip(&h.bars) {
                        rect {x:"{f64::from(i)*width}",y:"{100.0-value}",width:"{width-1.0}",height:"{value}",fill:"#64dbca",
                            title {"{label}"}}
                    }
                }
                output {"{h.count} hits · Peak {h.peak}"}
                small {"Bin {h.width}" if h.count>0 {br {} "Min {h.min} · Max {h.max}" br {} "Mean {h.mean} · σ {h.deviation}"}}
            }
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Check {
    build: bool,
    stop: bool,
    show_failure: bool,
    mask: Option<Mask>,
}
#[derive(Deserialize)]
struct Mask {
    running: bool,
    failure: bool,
    passed: u64,
    failed: u64,
    result: String,
}
#[derive(Serialize, Clone)]
#[serde(tag = "type")]
enum MaskCommand {
    BuildCommand,
    RunCommand,
    StopCommand,
    FailureCommand,
    ResetCommand,
    RemoveCommand,
}
crate::instrument_view!(AnalysisMask, Check, MaskCommand, mask);
fn mask(view: &Check, send: Callback<MaskCommand>) -> Element {
    rsx! {
        div {class:"sa-grid",
            {slot("source")} {slot("time")} {slot("level")}
            {key("Build mask",None,!view.build,send,MaskCommand::BuildCommand)}
        }
        small {"Build from a reference capture. Test each subsequent trace on the same sampling grid."}
        if let Some(mask)=&view.mask {
            div {class:"sa-grid",
                {key(if mask.running {"Stop test"}else{"Start test"},Some(mask.running),false,send,MaskCommand::RunCommand)}
                {key("Stop on failure",Some(view.stop),false,send,MaskCommand::StopCommand)}
                {key("Failed trace",Some(view.show_failure),!mask.failure,send,MaskCommand::FailureCommand)}
                {key("Reset test",None,false,send,MaskCommand::ResetCommand)}
                {key("Remove mask",None,false,send,MaskCommand::RemoveCommand)}
            }
            div {class:"sa-result","Pass {mask.passed} · Fail {mask.failed}"
                output {"data-alert":(mask.result=="Fail").to_string(),"{mask.result}"}
            }
        }
    }
}
