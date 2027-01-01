use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct Trace {
    name: Option<String>,
    points: String,
    color: Option<String>,
}
#[derive(Deserialize)]
struct Marker {
    x: f64,
    y: f64,
    label: String,
}
#[derive(Deserialize)]
struct Band {
    x: f64,
    width: f64,
    color: String,
}
#[derive(Deserialize)]
struct Legend {
    color: String,
    label: String,
    level: String,
}
#[derive(Deserialize)]
struct Snapshot {
    reading: Option<Reading>,
    label: String,
    reference: String,
    resolution: Option<String>,
    axis: [String; 3],
    trigger: Option<[String; 3]>,
    traces: Vec<Trace>,
    markers: Vec<Marker>,
    bands: Vec<Band>,
    video: Option<f64>,
    limits: Option<String>,
    peak: Option<String>,
    delta: Option<String>,
    details: Option<String>,
    legend: Option<Vec<Option<Legend>>>,
}
#[derive(Clone, Serialize)]
enum Command {}
crate::instrument_view!(SpectrumDisplay, Snapshot, Command, render);

fn render(v: &Snapshot, _send: Callback<Command>) -> Element {
    let [start, span, stop] = &v.axis;
    rsx! {
    div {class:"receiver-screen",
      div {class:"receiver-row",
        b {"{v.reference}"}
        if let Some(resolution)=&v.resolution {span {"10 dB/div"} span {"{resolution}"}} else if let Some([reference,_,_])=&v.trigger {span {"{reference}"}}
      }
      div {class:"receiver-grid",role:"img",aria_label:"{v.label}",
        svg {view_box:"0 0 1000 400",preserve_aspect_ratio:"none","aria-hidden":"true",
          for b in &v.bands {
            rect {x:b.x,y:0,width:b.width,height:400,fill:"{b.color}",fill_opacity:0.14,stroke:"{b.color}",stroke_opacity:0.7}
          }
          if let Some(y)=v.video {line {x1:0,x2:1000,y1:y,y2:y,style:"stroke:#96f2cc"}}
          for t in &v.traces {
            polyline {"data-trace":t.name.clone(),points:"{t.points}",style:t.color.as_ref().map(|c|format!("stroke:{c}"))}
          }
          for (i,p) in v.markers.iter().enumerate(){
            line {x1:p.x,x2:p.x,y1:0,y2:400,style:v.trigger.is_some().then_some(if i==0 {"stroke:#72ddff"}else{"stroke:#ebbaff"})}
          }
        }
        for (i,p) in v.markers.iter().enumerate(){
          i {left:"{p.x/10.0}%",top:"{p.y/4.0}%","{i+1}"}
        }
      }
      div {class:"receiver-row",span {"{start}"} b {"{span}"} span {"{stop}"}}
      if let Some([_,state,status])=&v.trigger {div {class:"receiver-row",span {"{state}"} span {"{status}"}}}
      if let Some(result)=&v.limits {output {aria_label:"Limit result","{result}"}}
      if let Some(peak)=&v.peak {div {"Peak · {peak}"}}
      if let [a,b]=v.markers.as_slice() {
        div {class:"receiver-row",strong {"1 · {a.label}"} em {"2 · {b.label}"}}
        if let Some(delta)=&v.delta {div {"{delta}"}}
        if let Some(details)=&v.details {div {"{details}"}}
      }
      if let Some(legend)=&v.legend {
        section {aria_label:"Trace levels",
          for row in legend.iter().flatten(){div {class:"receiver-row",color:"{row.color}",span {"{row.label}"} span {"{row.level}"}}}
        }
      }
      if let Some(value)=&v.reading { {reading(value)} }
    }
    }
}

#[derive(Deserialize)]
struct Reading {
    title: String,
    result: Option<Measurement>,
}
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum Measurement {
    Unresolved {
        reason: String,
    },
    Channel {
        power: String,
        density: String,
    },
    Adjacent {
        power: String,
        spacing: Option<String>,
        lower: [String; 2],
        upper: [String; 2],
    },
    Occupied {
        width: String,
        error: String,
        lower: String,
        upper: String,
    },
}

fn reading(v: &Reading) -> Element {
    rsx! {
      section {aria_label:"FFT measurement",border_top:"1px solid #536a79",padding_top:"6px",
        div {class:"receiver-row",
          b {"{v.title}"}
          span {if v.result.is_some() {"Latest FFT"} else {"Awaiting sweep"}}
        }
        if let Some(result)=&v.result {
          match result {
            Measurement::Unresolved{reason}=>rsx!{span {role:"alert","{reason}"}},
            Measurement::Channel{power,density}=>rsx!{
              div {class:"receiver-row",strong {"Power {power}"} span {"Density {density}"}}
            },
            Measurement::Adjacent{power,spacing,lower,upper}=>rsx!{
              div {class:"receiver-row",strong {"Main {power}"} if let Some(text)=spacing {span {"{text}"}}}
              for (name,[amplitude,relative]) in [("Lower",lower),("Upper",upper)] {
                div {class:"receiver-row",em {"{name} {amplitude}"} span {"{relative}"}}
              }
            },
            Measurement::Occupied{width,error,lower,upper}=>rsx!{
              div {class:"receiver-row",strong {"Width {width}"} span {"Frequency error {error}"}}
              div {"{lower} – {upper}"}
            }
          }
        }
      }
    }
}
