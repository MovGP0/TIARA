use super::fields::{choice, list, number};
use crate::instruments::controls::key;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(ScopeMath, MathQuery, MathCommand, controller);

#[derive(Deserialize)]
struct Peaks {
    count: f64,
    threshold: f64,
    excursion: f64,
    order: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Curve {
    enabled: bool,
    invert: bool,
    log: bool,
    label: String,
    operation: String,
    source: usize,
    other: usize,
    a: f64,
    b: f64,
    low: f64,
    high: f64,
    integral_offset: f64,
    smoothing: f64,
    threshold_a: f64,
    threshold_b: f64,
    peaks: Peaks,
    window: String,
    start: f64,
    stop: f64,
    scale: f64,
    offset: f64,
}
struct Editor {
    index: usize,
    curve: Curve,
    enabled: Vec<bool>,
    palette: Vec<String>,
    sources: Vec<String>,
    references: Vec<Option<String>>,
    operations: Vec<String>,
    windows: Vec<String>,
    two: bool,
    kind: Kind,
    unit: String,
    error: Option<String>,
    available: bool,
}
enum Kind {
    Simple,
    Logic,
    Linear,
    Integral,
    Derivative,
    Filter,
    Band,
    Fft,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
enum Edit {
    Enabled(bool),
    Invert(bool),
    Log(bool),
    Label(String),
    Operation(String),
    Source(usize),
    Other(usize),
    A(f64),
    B(f64),
    Low(f64),
    High(f64),
    IntegralOffset(f64),
    Smoothing(f64),
    ThresholdA(f64),
    ThresholdB(f64),
    Window(String),
    Start(f64),
    Stop(f64),
    Scale(f64),
    Offset(f64),
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
enum Peak {
    Count(f64),
    Order(String),
    Excursion(f64),
    Threshold(f64),
}

#[derive(Clone, Serialize)]
#[serde(tag = "type")]
#[allow(
    clippy::enum_variant_names,
    reason = "Explicit message suffixes across the bridge"
)]
enum Command {
    SelectCurveCommand { index: usize },
    EditCurveCommand { patch: Edit },
    EditPeaksCommand { patch: Peak },
    FitCommand,
}

fn input(v: &Editor, other: bool, send: Callback<Command>) -> Element {
    let source = if other { v.curve.other } else { v.curve.source };
    let label = if other { "Input B" } else { "Input A" };
    rsx! {
        label { "{label}"
            select {value:"{source}",onchange:move |event| {
                if let Ok(index)=event.value().parse() {
                    send.call(Command::EditCurveCommand{patch:if other {Edit::Other(index)} else {Edit::Source(index)}});
                }
            },
                for (i,text) in v.sources.iter().enumerate(){
                    option {value:"{i}",selected:i==source,"{text}"}
                }
                for (i,name) in v.references.iter().enumerate(){
                    option {value:"{i+12}",selected:i+12==source,disabled:name.is_none(),"Ref{i+1}" if let Some(text)=name {" · {text}"}}
                }
            }
        }
    }
}

fn render(v: &Editor, send: Callback<Command>) -> Element {
    let c = &v.curve;
    let edit = move |patch| send.call(Command::EditCurveCommand { patch });
    let peak = move |patch| send.call(Command::EditPeaksCommand { patch });
    let toggle = |label: &str, enabled, patch| {
        key(
            label,
            Some(enabled),
            false,
            send,
            Command::EditCurveCommand { patch },
        )
    };
    let positive = Some(f64::from_bits(1));
    let unit = if v.unit.is_empty() { "Units" } else { &v.unit };
    rsx! {
        div {class:"scope-row",
            for (index,color) in v.palette.iter().enumerate() {
                button {class:"vi-key",r#type:"button",aria_pressed:"{index==v.index}",onclick:move |_|send.call(Command::SelectCurveCommand{index}),
                    span {class:"vi-lamp",aria_hidden:"true"}
                    span {style:"color:{color}",if v.enabled[index] {"● "}"M{index+1}"}
                }
            }
        }
        div {class:"scope-pair",
            {toggle(&format!("Math{}",v.index+1),c.enabled,Edit::Enabled(!c.enabled))}
            {toggle("Invert",c.invert,Edit::Invert(!c.invert))}
        }
        label {"Trace label" input {r#type:"text",maxlength:"32",value:"{c.label}",oninput:move |e|edit(Edit::Label(e.value()))}}
        {list("Operation",&c.operation,&v.operations,move |name|edit(Edit::Operation(name)))}
        {input(v,false,send)}
        if v.two { {input(v,true,send)} }
        if matches!(v.kind,Kind::Logic) {
            div {class:"scope-pair",
                {number("Threshold A",c.threshold_a,None,None,false,move |n|edit(Edit::ThresholdA(n)))}
                if v.two { {number("Threshold B",c.threshold_b,None,None,false,move |n|edit(Edit::ThresholdB(n)))} }
            }
            small {"High only above the threshold."}
        }
        if matches!(v.kind,Kind::Linear) {
            div {class:"scope-pair",
                {number("Gain A",c.a,None,None,false,move |n|edit(Edit::A(n)))}
                {number("Bias B",c.b,None,None,false,move |n|edit(Edit::B(n)))}
            }
        }
        if matches!(v.kind,Kind::Integral) {
            {number("Integral offset",c.integral_offset,None,None,false,move |n|edit(Edit::IntegralOffset(n)))}
            small {"Trapezoid sum, restarted at each gap."}
        }
        if matches!(v.kind,Kind::Derivative) {
            {number("Smoothing radius (samples)",c.smoothing,Some(1.0),None,true,move |n|edit(Edit::Smoothing(n)))}
            small {"Centered difference, clipped to one side at the endpoints."}
        }
        if matches!(v.kind,Kind::Filter|Kind::Band) {
            div {class:"scope-pair",
                {number("Cutoff (Hz)",c.low,Some(0.0),None,false,move |n|edit(Edit::Low(n)))}
                if matches!(v.kind,Kind::Band) {
                    {number("Upper (Hz)",c.high,Some(0.0),None,false,move |n|edit(Edit::High(n)))}
                }
            }
            small {"Ideal zero-phase spectral mask. The record repeats at its boundaries."}
        }
        if matches!(v.kind,Kind::Fft) {
            {list("FFT window",&c.window,&v.windows,move |name|edit(Edit::Window(name)))}
            div {class:"scope-pair",
                {number("Start (Hz)",c.start,Some(0.0),None,false,move |n|edit(Edit::Start(n)))}
                {number("Stop (Hz, 0 auto)",c.stop,Some(0.0),None,false,move |n|edit(Edit::Stop(n)))}
            }
            {toggle("Log amplitude",c.log,Edit::Log(!c.log))}
            div {class:"scope-pair",
                {number("Peak count (0 off)",c.peaks.count,Some(0.0),Some(50.0),true,move |n|peak(Peak::Count(n)))}
                {choice("Rank by",&c.peaks.order,[("amplitude","Amplitude"),("frequency","Frequency")],move |name|peak(Peak::Order(name)))}
                {number(&format!("Threshold ({})",v.unit),c.peaks.threshold,Some(0.0),None,false,move |n|peak(Peak::Threshold(n)))}
                {number(&format!("Excursion ({})",v.unit),c.peaks.excursion,Some(0.0),None,false,move |n|peak(Peak::Excursion(n)))}
            }
            small {"Single-sided peak amplitude corrected by the sum of window weights. dB relative to one input unit."}
        } else {
            div {class:"scope-pair",
                {number(&format!("{unit}/div"),c.scale,positive,None,false,move |n|edit(Edit::Scale(n)))}
                {number("Math offset",c.offset,None,None,false,move |n|edit(Edit::Offset(n)))}
            }
            {key("Fit trace",None,!v.available,send,Command::FitCommand)}
        }
        if let Some(error)=&v.error {small {role:"status","{error}"}}
    }
}

use super::merge_patch;
use serde_json::Value;

#[derive(Deserialize)]
struct Trace {
    unit: String,
    error: Option<String>,
    available: bool,
}

#[derive(Deserialize)]
struct MathQuery {
    math: Vec<Value>,
    results: Vec<Trace>,
    palette: Vec<String>,
    sources: Vec<String>,
    references: Vec<Option<String>>,
    operations: Vec<String>,
    windows: Vec<String>,
    binary: Vec<String>,
    logic: Vec<String>,
    filters: Vec<String>,
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum MathCommand {
    FitCommand { index: usize },
    ChangeCommand { math: Vec<Value> },
}

impl MathQuery {
    fn editor(&self, index: usize) -> Option<Editor> {
        let curve: Curve = serde_json::from_value(self.math.get(index)?.clone()).ok()?;
        let result = self.results.get(index)?;
        let kind = match curve.operation.as_str() {
            "AX + B" => Kind::Linear,
            "Integral" => Kind::Integral,
            "Derivative" => Kind::Derivative,
            "FFT" => Kind::Fft,
            _ if self.logic.contains(&curve.operation) => Kind::Logic,
            op if self.filters.contains(&curve.operation) => {
                if op.starts_with("Band") {
                    Kind::Band
                } else {
                    Kind::Filter
                }
            }
            _ => Kind::Simple,
        };
        Some(Editor {
            index,
            kind,
            two: self.binary.contains(&curve.operation),
            curve,
            enabled: self.math.iter().map(|c| c["enabled"] == true).collect(),
            sources: self.sources.iter().take(8 + index).cloned().collect(),
            references: self.references.clone(),
            palette: self.palette.clone(),
            operations: self.operations.clone(),
            windows: self.windows.clone(),
            unit: result.unit.clone(),
            error: result.error.clone(),
            available: result.available,
        })
    }
}

fn controller(v: &MathQuery, send: Callback<MathCommand>) -> Element {
    let model = use_context::<Signal<MathQuery>>();
    let mut selected = use_signal(|| 0);
    let dispatch = use_callback(move |command| {
        let index = *selected.peek();
        let mut math = model.peek().math.clone();
        match command {
            Command::SelectCurveCommand { index } => return selected.set(index),
            Command::EditCurveCommand { patch } => merge_patch(&mut math[index], patch),
            Command::EditPeaksCommand { patch } => merge_patch(&mut math[index]["peaks"], patch),
            Command::FitCommand => return send.call(MathCommand::FitCommand { index }),
        }
        send.call(MathCommand::ChangeCommand { math });
    });
    let Some(editor) = v.editor(selected()) else {
        return rsx! {};
    };
    render(&editor, dispatch)
}
