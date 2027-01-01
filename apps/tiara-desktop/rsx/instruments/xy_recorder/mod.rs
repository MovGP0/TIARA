use super::controls::{key, slot};
use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::{Deserialize, Serialize};
use wasm_bindgen::JsCast;

#[derive(Clone, Serialize)]
enum RecorderCommand {
    Record,
    Fit,
    Follow,
    Cursors,
    Guide,
    Clear,
    Export,
    Retry,
    Axis(String),
    Mode(String),
    Window(u16),
    Link(String),
    Polar(String),
    Ratio(String),
}

#[derive(Deserialize)]
struct Crossing {
    name: String,
    x: f64,
    y: f64,
    label: String,
}
#[derive(Deserialize)]
struct Graph {
    x: String,
    y: String,
    last: Option<[String; 2]>,
    points: String,
    origin: [f64; 2],
    cursors: Option<[[f64; 2]; 2]>,
    labels: [String; 3],
    crossings: Vec<Crossing>,
}
#[derive(Deserialize)]
struct Guide {
    ratio: String,
    ratios: Vec<String>,
    legend: Vec<String>,
    hint: Option<String>,
    answer: Option<String>,
}
#[derive(Deserialize)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Independent controls and connection flags"
)]
struct Recorder {
    ready: bool,
    recording: bool,
    active: bool,
    count: usize,
    follow: bool,
    time: bool,
    axis: String,
    mode: String,
    window: u16,
    guide: Option<Guide>,
    linked: [bool; 2],
    polar: Vec<String>,
    error: Option<String>,
    retry: bool,
    graph: Graph,
}

crate::instrument_view!(XyRecorder, Recorder, RecorderCommand, render);

fn render(view: &Recorder, send: Callback<RecorderCommand>) -> Element {
    use RecorderCommand::{
        Axis, Clear, Cursors, Export, Fit, Follow, Guide, Mode, Record, Retry, Window,
    };
    let status = if !view.ready {
        "disconnected"
    } else if view.recording {
        "live"
    } else {
        "stopped"
    };
    let disabled = !view.active;
    let enabled = view.graph.cursors.is_some();
    let signal = view.axis == "signal";
    let window = view.window;
    rsx! {
        div {class:"bench-keys vi-summary",
            div {class:"vi-status",role:"status","data-state":status,strong{"{status}"}span{"{view.count} points"}}
            {key(if view.recording {"Pause"}else{"Record"},None,!view.ready && !view.recording,send,Record)}
            {key("Fit",None,view.count==0,send,Fit)}
            if view.time { {key("Follow",Some(view.follow),disabled,send,Follow)} }
            {key("Cursors",Some(enabled),disabled,send,Cursors)}
            if signal { {key("Lissajous",Some(view.guide.is_some()),false,send,Guide)} }
            {key("Clear",None,disabled,send,Clear)}
            {key("Export CSV",None,view.count==0,send,Export)}
        }
        if let Some(error)=&view.error { if !error.is_empty() { span {role:"alert","{error}"} } }
        if view.retry { {key("Retry",None,false,send,Retry)} }
        div {class:"receiver",
            {plot(&view.graph,view.time)}
            fieldset {class:"receiver-bank",disabled,
                div {class:"bench-pair",
                    label {"Horizontal" select {value:"{view.axis}",onchange:move |e| send.call(Axis(e.value())),
                        option {value:"signal","X signal"} option {value:"time","Time"}
                    }}
                    label {"Mode" select {value:"{view.mode}",onchange:move |e|send.call(Mode(e.value())),
                        option {value:"momentary","Momentary"} option {value:"average","Average"} option {value:"rms","RMS"}
                    }}
                }
                if view.mode!="momentary" {
                    label {"Window (samples)" input {key:"{window}",r#type:"number",min:"1",max:"1024",value:"{window}",
                        onkeydown:move |e|{
                            if e.key()==Key::Enter && let Some(field)=e.as_web_event().target().and_then(|v|v.dyn_into::<web_sys::HtmlElement>().ok()){
                                let _=field.blur();
                            }
                        },
                        onblur:move |e|{
                            if let Some(field)=e.as_web_event().target().and_then(|v|v.dyn_into::<web_sys::HtmlInputElement>().ok()){
                                if let Ok(n @ 1..=1024)=field.value().parse(){ send.call(Window(n)); }
                                else {field.set_value(&window.to_string());}
                            }
                        }
                    }}
                }
                {slot("scales")}
            }
        }
        if enabled {
            if signal {
                div {class:"bench-keys",
                    div {class:"bench-keys",role:"group","aria-label":"Link cursors","Link"
                        for (i,label) in ["ABX","ABY"].into_iter().enumerate(){
                            {key(label,Some(view.linked[i]),disabled,send,RecorderCommand::Link(if i==0{"xDiv"}else{"yDiv"}.into()))}
                        }
                    }
                    div {class:"bench-keys",role:"group","aria-label":"Polar crossings","Polar"
                        for name in ["AA","AB","BA","BB"] {
                            {key(name,Some(view.polar.iter().any(|n|n==name)),disabled,send,RecorderCommand::Polar(name.into()))}
                        }
                    }
                }
            }
            div {class:"bench-fields",{slot("cursors")}}
        }
        if let Some(guide)=&view.guide { {legend(guide,send)} }
        div {class:"bench-fields",{slot("leads")}}
    }
}

fn plot(graph: &Graph, time: bool) -> Element {
    let [ox, oy] = graph.origin;
    let [a, b, delta] = &graph.labels;
    rsx! {
        div {class:"receiver-screen",
            div {class:"receiver-row",b{"X {graph.x}/div"} b{"Y {graph.y}/div"}}
            div {class:"receiver-grid",background_size:"10% 12.5%",height:"clamp(216px, 42vh, 384px)",
                svg {view_box:"0 0 1000 800",preserve_aspect_ratio:"none",role:"img",
                    "aria-label":if time {"Y voltage over time"}else{"Y voltage against X voltage"},
                    polyline {points:"{graph.points}"}
                    if let Some(coords)=graph.cursors {
                        for (i,[x,y]) in coords.into_iter().enumerate(){
                            g {
                                line {x1:x,x2:x,y1:0,y2:800,stroke:if i==0{"#72ddff"}else{"#ebbaff"}}
                                line {x1:0,x2:1000,y1:y,y2:y,stroke:if i==0{"#72ddff"}else{"#ebbaff"}}
                            }
                        }
                    }
                    if !graph.crossings.is_empty() {
                        g {class:"xy-vectors",
                            for cross in &graph.crossings {
                                g {
                                    line {x1:ox,y1:oy,x2:cross.x,y2:cross.y}
                                    circle {cx:cross.x,cy:cross.y,r:8}
                                }
                            }
                            circle {cx:ox,cy:oy,r:12,fill:"none"}
                        }
                    }
                }
                for cross in &graph.crossings {
                    span {class:"xy-crossing",left:"{cross.x/10.0}%",top:"{cross.y/8.0}%",
                        transform: format!("translate({}%, {}%)",if cross.x>500.0{-125}else{25},if cross.y<400.0{35}else{-135}),
                        "{cross.name}"}
                }
            }
            if let Some([x,y])=&graph.last { div {class:"receiver-row",span{"X {x}"}span{"Y {y}"}} }
            if graph.cursors.is_some() {
                div {class:"receiver-row",strong{"A · {a}"}em{"B · {b}"}}
                div {"{delta}"}
                if !graph.crossings.is_empty() {
                    div {class:"xy-polar",for cross in &graph.crossings {
                        output {"aria-label":"{cross.name} polar",b{"{cross.name}"}" {cross.label}"}
                    }}
                }
            }
        }
    }
}

fn legend(guide: &Guide, send: Callback<RecorderCommand>) -> Element {
    rsx! {
        section {class:"xy-guide","aria-label":"Lissajous guide",
            div {class:"receiver-row",b{"Lissajous · Y starting phase"}
                label {"Frequency ratio Y:X " select {value:"{guide.ratio}",onchange:move |e|send.call(RecorderCommand::Ratio(e.value())),
                    for ratio in &guide.ratios {option {selected:ratio==&guide.ratio,"{ratio}"}}
                }}
            }
            div {class:"xy-legend",
                for (i,points) in guide.legend.iter().enumerate() {
                    div {svg {view_box:"-50 -50 100 100",role:"img","aria-label":"{guide.ratio} at {i*45}°",
                        path {d:"M-50 0H50 M0 -50V50",stroke:"#536a79"}
                        polyline {fill:"none",stroke:"#ffda64",stroke_width:"2",points:"{points}"}
                    } "{i*45}°"}
                }
            }
            if guide.hint.as_deref()==Some("unequal") {
                p {"For unequal frequencies the phase difference changes with time. Compare the lobes. The angles above set the starting phase of Y."}
            } else {
                p {"For two zero-centered sinusoids, set " b{"X A"} " to 0 V and " b{"Y A"} " to the trace there. Set " b{"X B"} " and " b{"Y B"} " to the respective peaks."}
                if let Some(answer)=&guide.answer {output {"aria-label":"Possible phase differences","{answer}"}}
                else {p { {match guide.hint.as_deref(){
                    Some("center")=>"Set X A to 0 V to read the vertical intercept.",
                    Some("zero")=>"Both peak amplitudes must be nonzero. Check X B and Y B.",
                    Some("range")=>"The intercept exceeds the peak. Check Y A and Y B.",
                    _=>"Turn on Cursors to try the intercept method.",
                }} }}
                p {"Rising tilt (quadrants I and III) gives 0° to 90°. Falling tilt (II and IV) gives 90° to 180°. Use a time trace to tell which signal leads."}
            }
        }
    }
}
