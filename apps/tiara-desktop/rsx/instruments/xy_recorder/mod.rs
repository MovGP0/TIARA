mod projection;
use super::controls::{key, slot};
use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use projection::{Graph, Trace};
use serde::{Deserialize, Serialize};
use wasm_bindgen::JsCast;

mod controller;
mod cursors;
mod dials;
mod guide;

use controller::{Action, RecorderCommand, use_controls};
use guide::{Hint, Legend, RATIOS};
use projection::Point;

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Axis {
    Signal,
    Time,
}

impl Axis {
    const fn signal(self) -> bool {
        matches!(self, Self::Signal)
    }
    const fn value(self) -> &'static str {
        if self.signal() { "signal" } else { "time" }
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Mode {
    Momentary,
    Average,
    Rms,
}

impl Mode {
    const fn value(self) -> &'static str {
        match self {
            Self::Momentary => "momentary",
            Self::Average => "average",
            Self::Rms => "rms",
        }
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Settings {
    axis: Axis,
    mode: Mode,
    window: u16,
    sample_rate_hz: f64,
    #[serde(flatten)]
    trace: Trace,
}

#[derive(Deserialize)]
struct Recorder {
    id: String,
    leads: usize,
    paused: Option<bool>,
    time: bool,
    settings: Settings,
    points: Vec<Point>,
    error: Option<String>,
    retry: bool,
}

impl Recorder {
    const fn recording(&self) -> bool {
        matches!(self.paused, Some(false))
    }
}

crate::instrument_view!(XyRecorder, Recorder, RecorderCommand, render);

fn render(view: &Recorder, output: Callback<RecorderCommand>) -> Element {
    use Action::{Clear, Cursors, Export, Fit, Follow, Guide, Record, Retry, Window};
    let (state, send) = use_controls(view.time, output);
    let controls = state.read();
    let disabled = view.paused.is_none();
    let ready = !disabled && view.leads == if view.time { 1 } else { 2 };
    let recording = view.recording();
    let count = view.points.len();
    let trace = view.displayed(controls.follow);
    let dials = dials::Dials { view, trace, send };
    let status = if !ready {
        "disconnected"
    } else if recording {
        "live"
    } else {
        "stopped"
    };
    let graph = trace.project(&view.points, view.settings.axis.value(), &controls.polar);
    let enabled = graph.cursors.is_some();
    let signal = view.settings.axis.signal();
    let axis = view.settings.axis.value();
    let mode = view.settings.mode.value();
    let window = view.settings.window;
    rsx! {
        div {class:"bench-keys vi-summary",
            div {class:"vi-status",role:"status","data-state":status,strong{"{status}"}span{"{count} points"}}
            {key(if recording {"Pause"}else{"Record"},None,!ready && !recording,send,Record)}
            {key("Fit",None,count==0,send,Fit)}
            if view.time { {key("Follow",Some(controls.follow),disabled,send,Follow)} }
            {key("Cursors",Some(enabled),disabled,send,Cursors)}
            if signal { {key("Lissajous",Some(controls.guide.is_some()),false,send,Guide)} }
            {key("Clear",None,disabled,send,Clear)}
            {key("Export CSV",None,count==0,send,Export)}
        }
        if let Some(error)=&view.error { if !error.is_empty() { span {role:"alert","{error}"} } }
        if view.retry { {key("Retry",None,false,send,Retry)} }
        div {class:"receiver",
            {plot(&graph,view.time)}
            fieldset {class:"receiver-bank",disabled,
                div {class:"bench-pair",
                    label {"Horizontal" select {value:"{axis}",onchange:move |e| send.call(Action::Axis(if e.value()=="time" {Axis::Time} else {Axis::Signal})),
                        option {value:"signal","X signal"} option {value:"time","Time"}
                    }}
                    label {"Mode" select {value:"{mode}",onchange:move |e|send.call(Action::Mode(match e.value().as_str() { "average"=>Mode::Average,"rms"=>Mode::Rms,_=>Mode::Momentary })),
                        option {value:"momentary","Momentary"} option {value:"average","Average"} option {value:"rms","RMS"}
                    }}
                }
                if !matches!(view.settings.mode,Mode::Momentary) {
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
                {dials.scales()}
            }
        }
        if enabled {
            if signal {
                div {class:"bench-keys",
                    div {class:"bench-keys",role:"group","aria-label":"Link cursors","Link"
                        for (i,label) in ["ABX","ABY"].into_iter().enumerate(){
                            {key(label,Some(controls.linked[i]),disabled,send,Action::Link(i))}
                        }
                    }
                    div {class:"bench-keys",role:"group","aria-label":"Polar crossings","Polar"
                        for name in ["AA","AB","BA","BB"] {
                            {key(name,Some(controls.polar.iter().any(|n|n==name)),disabled,send,Action::Polar(name))}
                        }
                    }
                }
            }
            div {class:"bench-fields",{dials.cursors()}}
        }
        if signal && let Some(guide) = &controls.guide { {legend(guide,trace,send)} }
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

fn legend(guide: &Legend, trace: Trace, send: Callback<Action>) -> Element {
    let result = trace.intercept(true, &guide.ratio);
    rsx! {
        section {class:"xy-guide","aria-label":"Lissajous guide",
            div {class:"receiver-row",b{"Lissajous · Y starting phase"}
                label {"Frequency ratio Y:X " select {value:"{guide.ratio}",onchange:move |e|send.call(Action::Ratio(e.value())),
                    for ratio in RATIOS {option {selected:ratio==guide.ratio,"{ratio}"}}
                }}
            }
            div {class:"xy-legend",
                for (i,points) in guide.paths.iter().enumerate() {
                    div {svg {view_box:"-50 -50 100 100",role:"img","aria-label":"{guide.ratio} at {i*45}°",
                        path {d:"M-50 0H50 M0 -50V50",stroke:"#536a79"}
                        polyline {fill:"none",stroke:"#ffda64",stroke_width:"2",points:"{points}"}
                    } "{i*45}°"}
                }
            }
            if matches!(result,Err(Hint::Unequal)) {
                p {"For unequal frequencies the phase difference changes with time. Compare the lobes. The angles above set the starting phase of Y."}
            } else {
                p {"For two zero-centered sinusoids, set " b{"X A"} " to 0 V and " b{"Y A"} " to the trace there. Set " b{"X B"} " and " b{"Y B"} " to the respective peaks."}
                if let Ok(answer)=result {output {"aria-label":"Possible phase differences",{answer.answer()}}}
                else {p { {match result{
                    Err(Hint::Center)=>"Set X A to 0 V to read the vertical intercept.",
                    Err(Hint::Zero)=>"Both peak amplitudes must be nonzero. Check X B and Y B.",
                    Err(Hint::Range)=>"The intercept exceeds the peak. Check Y A and Y B.",
                    _=>"Turn on Cursors to try the intercept method.",
                }} }}
                p {"Rising tilt (quadrants I and III) gives 0° to 90°. Falling tilt (II and IV) gives 90° to 180°. Use a time trace to tell which signal leads."}
            }
        }
    }
}
