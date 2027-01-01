use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct Waveform {
    continuous: bool,
    wave: Option<Trace>,
}

#[derive(Deserialize)]
struct Trace {
    labels: Vec<String>,
    duration: String,
    half: String,
    path: String,
    markers: Vec<(f64, f64)>,
    cursor: Option<f64>,
    status: String,
    time: String,
    label: String,
    index: isize,
    count: usize,
    interval: Option<String>,
    seconds: f64,
    quantity: String,
    fast: bool,
    paused: bool,
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum WaveCommand {
    EnableCommand,
    PauseCommand,
    CaptureCommand,
    QuantityCommand { quantity: String },
    ModeCommand { fast: bool },
    TimeCommand { seconds: f64 },
    CursorCommand { index: usize },
}

crate::instrument_view!(LoadWaveform, Waveform, WaveCommand, waveform);

fn waveform(view: &Waveform, send: Callback<WaveCommand>) -> Element {
    let enabled = view.wave.is_some();
    let quantity = view.wave.as_ref().map(|w| w.quantity.clone());
    rsx! {
        div {class:"load-waveform","data-quantity":quantity,
            div {class:"power-keys",
                button {class:"vi-key",r#type:"button",aria_pressed:"{enabled}",
                    onclick:move |_|send.call(WaveCommand::EnableCommand),
                    span {class:"vi-lamp",aria_hidden:"true"} "Waveform"}
                if let Some(w)=&view.wave {
                    button {class:"vi-key",r#type:"button",aria_pressed:"{w.paused}",
                        onclick:move |_|send.call(WaveCommand::PauseCommand),
                        span {class:"vi-lamp",aria_hidden:"true"}
                        if w.paused {"Resume display"} else {"Pause display"}}
                    button {class:"vi-key",r#type:"button",disabled:w.count==0,
                        onclick:move |_|send.call(WaveCommand::CaptureCommand),"Capture CSV"}
                }
            }
            if let Some(w)=&view.wave{
                div {class:"load-wave-display",
                    div {b {"{w.status}"} span {"{w.count} points · t = {w.time} s"}}
                    {trace(w)}
                    if w.count>0 {
                        div {span {"{w.label}"} if let Some(interval)=&w.interval {span {"{interval}"}}}
                        input {r#type:"range",min:"0",max:"{w.count-1}",aria_label:"Waveform sample",
                            aria_valuetext:"{w.label}",value:"{w.index}",
                            oninput:move |e|if let Ok(index)=e.value().parse(){send.call(WaveCommand::CursorCommand{index})}}
                    }
                }
                div {class:"load-wave-options",
                    label {"Display mode"
                        select {disabled:!view.continuous,value:if w.fast {"fast"}else{"roll"},
                            onchange:move |e|send.call(WaveCommand::ModeCommand{fast:e.value()=="fast"}),
                            option {value:"roll","Roll"} if view.continuous {option {value:"fast","Fast"}}
                        }
                    }
                    label {"Waveform data"
                        select {value:"{w.quantity}",onchange:move |e|send.call(WaveCommand::QuantityCommand{quantity:e.value()}),
                            option {value:"current","Current"} option {value:"voltage","Voltage"}
                            if !view.continuous {option {value:"power","Power"} option {value:"resistance","Resistance"}}
                        }
                    }
                    if w.fast {
                        label {"Time range"
                            select {value:"{w.seconds}",
                                onchange:move |e|if let Ok(seconds)=e.value().parse(){send.call(WaveCommand::TimeCommand{seconds})},
                                for ms in [0.1,0.2,0.5,1.0,2.0,5.0,10.0,20.0,50.0,100.0]{
                                    option {value:"{ms/1000.0}","{ms} ms"}
                                }
                            }
                        }
                    } else { div {"data-rsx-slot":"range"} }
                }
            }
        }
    }
}

fn trace(w: &Trace) -> Element {
    rsx! {
        svg {view_box:"0 0 448 144",role:"img","aria-label":"Load {w.quantity} over {w.duration}",
            for x in (72..=432).step_by(45) {line {x1:"{x}",x2:"{x}",y1:"16",y2:"116"}}
            for y in (16..=116).step_by(25) {line {x1:"72",x2:"432",y1:"{y}",y2:"{y}"}}
            for (i,label) in w.labels.iter().enumerate(){text{x:"66",y:"{20+50*i}",text_anchor:"end","{label}"}}
            text{x:"72",y:"136","−{w.duration}"} text{x:"252",y:"136",text_anchor:"middle","−{w.half}"}
            text{x:"432",y:"136",text_anchor:"end","0 s"}
            if let Some(x)=w.cursor {line {class:"load-cursor-line",x1:"{x}",x2:"{x}",y1:"16",y2:"116",stroke_dasharray:"3 4"}}
            if w.path.is_empty() {
                text {text_anchor:"middle",x:"252",y:"61",if w.count==0 {"Waiting for input"} else {"No finite values"}}
            } else {
                path {d:"{w.path}",fill:"none",stroke:"currentColor",stroke_width:"1.7",stroke_linejoin:"round"}
                for (x,y) in &w.markers {circle {cx:"{x}",cy:"{y}",r:"2.6",fill:"currentColor"}}
            }
        }
    }
}
