use super::{choice, key};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Deserialize)]
pub(super) struct Trace {
    pub index: u8,
    pub count: Option<u16>,
    pub mode: Option<String>,
    pub math: String,
    pub a: Option<u8>,
    pub b: Option<u8>,
}
#[derive(Clone, Serialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
pub(super) enum TraceCommand {
    Select(u8),
    Mode(String),
    Count(f64),
    Operation(String),
    A(String),
    B(String),
}

pub(super) fn traces(v: &Trace, send: Callback<TraceCommand>, offset: Element) -> Element {
    const SOURCES: &[(&str, &str)] = &[("1", "T1"), ("2", "T2"), ("3", "T3")];
    let count = v.count.unwrap_or(100);
    let mode = v.mode.as_deref().unwrap_or_default();
    rsx! {
    div {class:"bench-keys",role:"group",aria_label:"Select trace",
      for (index,title) in (0..).zip(["T1","T2","T3","Math"]) {
        {key(title,Some(index==v.index),false,send,TraceCommand::Select(index))}
      }
    }
    if v.index==3 {
      {choice("Operation",&v.math,&[("off","Off"),("difference","A − B"),("offset","A + offset")],send,TraceCommand::Operation)}
      if let Some(a)=v.a {
        div {class:"bench-pair",
          {choice("Trace A",&a.to_string(),SOURCES,send,TraceCommand::A)}
          if let Some(b)=v.b { {choice("Trace B",&b.to_string(),SOURCES,send,TraceCommand::B)} }
        }
      }
      if v.math=="offset" { {offset} }
      small {"Differences compare the same display positions in dB. Use a negative offset to subtract."}
    } else {
      {choice("Trace type",mode,&[("live","Live"),("maxHold","Max hold"),("minHold","Min hold"),("videoAverage","Video average"),("powerAverage","Power average"),("freeze","Freeze"),("blank","Blank")],send,TraceCommand::Mode)}
      if matches!(mode,"videoAverage"|"powerAverage") {
        label {"Average count"
          for id in [format!("{}/{}",v.index,count)] {
            input {key:"{id}",r#type:"number",min:1,max:1000,step:1,initial_value:"{count}",
              onkeydown:move |event|super::super::controls::commit_on_enter(&event),
              onblur:move |event|if let Some(field)=super::super::controls::input_element(&event) {
                let value=field.value_as_number();
                if (1.0..=1000.0).contains(&value)&&value.fract()==0.0 {send.call(TraceCommand::Count(value));}
                else {field.set_value(&count.to_string());}
              }
            }
          }
        }
      }
      if v.index==0 {
        {key("Max hold",Some(mode=="maxHold"),false,send,TraceCommand::Mode(if mode=="maxHold"{"live"}else{"maxHold"}.to_owned()))}
      }
      small {"Markers and limits follow T1. All three traces share the detector, RBW and VBW."}
    }
    }
}

#[derive(Clone, Deserialize)]
pub(super) struct Measurement {
    pub kind: String,
    pub center: String,
    pub tracking: bool,
}
#[derive(Clone, Serialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
pub(super) enum MeasureCommand {
    Kind(String),
    Apply,
}

pub(super) fn measure(v: &Measurement, send: Callback<MeasureCommand>, dials: Element) -> Element {
    if v.tracking {
        return rsx! {small {"Turn off the tracking generator to measure FFT power."}};
    }
    rsx! {
    {choice("Measurement",&v.kind,&[("off","Off"),("channel","Channel power"),("adjacent","Adjacent channel power"),("occupied","Occupied bandwidth")],send,MeasureCommand::Kind)}
    if matches!(v.kind.as_str(),"channel"|"adjacent"){small {"Center {v.center}"}}
    {dials}
    if v.kind=="adjacent" {small {"Spacing runs from the main center to each adjacent center. Keep all three bands separate and inside the span."}}
    if v.kind=="occupied" {small {"Equal power is excluded from each end of the span, to the nearest available FFT bins."}}
    {key("Apply measurement",None,false,send,MeasureCommand::Apply)}
    small {"Uses the latest FFT before detector, VBW and Max hold. Select Off and apply to remove the measurement."}
    }
}

#[derive(Clone, Deserialize)]
pub(super) struct Line {
    pub enabled: bool,
    pub text: String,
}
#[derive(Clone, Deserialize)]
pub(super) struct Mask {
    pub upper: Line,
    pub lower: Line,
    pub error: String,
    pub unit: String,
}
#[derive(Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub(super) enum LimitCommand {
    Enable { side: &'static str, value: bool },
    Edit { side: &'static str, value: String },
    Apply,
    Clear,
}

pub(super) fn limits(v: &Mask, send: Callback<LimitCommand>) -> Element {
    rsx! {
    small {"Enter Hz and {v.unit} separated by a space, one point per line. Levels interpolate linearly in dB and stay constant beyond the endpoints. Missing levels fail the test."}
    for (side,label,line) in [("upper","Upper limit",&v.upper),("lower","Lower limit",&v.lower)]{
      div {
        label {input {r#type:"checkbox",checked:line.enabled,onchange:move |event| send.call(LimitCommand::Enable{side,value:event.checked()})} "{label}"}
        textarea {rows:3,aria_label:"{label} points",placeholder:"1000 -10\n10000 -15",value:"{line.text}",
          oninput:move |event| send.call(LimitCommand::Edit{side,value:event.value()})}
      }
    }
    if !v.error.is_empty(){span {role:"alert","{v.error}"}}
    {key("Apply limits",None,false,send,LimitCommand::Apply)}
    {key("Clear statistics",None,false,send,LimitCommand::Clear)}
    }
}
#[derive(Clone, Deserialize)]
pub(super) struct Envelope {
    pub detector: String,
    pub video: bool,
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum EnvelopeCommand {
    Detector(String),
    VideoDbm(Option<i32>),
}

pub(super) fn envelope(
    v: &Envelope,
    send: Callback<EnvelopeCommand>,
    parts: super::controller::EnvelopeParts,
) -> Element {
    let averaging = matches!(v.detector.as_str(), "rms" | "voltageAverage");
    rsx! {
    div {class:"receiver",
      {parts.plot}
      fieldset {class:"receiver-bank",
        {parts.setup}
        label {"Detector"
          select {value:"{v.detector}",onchange:move |event| send.call(EnvelopeCommand::Detector(event.value())),
            for (id,name) in [("sample","Sample"),("peak","Peak"),("negativePeak","Negative peak"),("normal","Normal"),("voltageAverage","Voltage average"),("rms","RMS")]{
              option {value:id,selected:v.detector==id,disabled:v.video&&matches!(id,"voltageAverage"|"rms"),"{name}"}
            }
          }
        }
        label {"Trigger"
          select {value:if v.video{"video"}else{"free"},onchange:move |event| send.call(EnvelopeCommand::VideoDbm((event.value()=="video").then_some(0))),
            option {value:"free",selected:!v.video,"Free run"}
            option {value:"video",selected:v.video,disabled:averaging,"Video"}
          }
        }
        if v.video { {parts.trigger} }
        small {"Video waits for the carrier level to exceed the threshold. RMS and voltage average require free run."}
        {parts.reference}
      }
    }
    div {class:"bench-fields", {parts.markers} }
    small {"Each estimate fits eight samples near one carrier cycle. Choose a sweep of 2 to 131072 cycles. Press Zero span again to return to the swept analyzer."}
    }
}
