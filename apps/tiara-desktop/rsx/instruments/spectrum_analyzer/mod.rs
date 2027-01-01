//! Spectrum analyzer front panel and tracking generator.
#![allow(
    clippy::struct_excessive_bools,
    reason = "Snapshots describe independent instrument switches."
)]
use super::controls::{key, slot};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    connected: bool,
    ready: bool,
    running: bool,
    envelope: bool,
    tracking: bool,
    trace: bool,
    peak: bool,
    detail: String,
    error: Option<String>,
    retry: bool,
    tab: String,
    pair: u8,
    detector: String,
    minimum: String,
    reference_error: Option<String>,
    normalized: bool,
    stored: bool,
    power_sweep: bool,
    level: String,
}
#[derive(Clone, Serialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
enum Command {
    Run,
    Stop,
    Single,
    Reset,
    ZeroSpan,
    Peak,
    Retry,
    Tab(&'static str),
    Detector(String),
    Pair(u8),
    Search(&'static str),
    Tracking,
    StoreReference,
    Normalize,
    PowerSweep,
}
crate::instrument_view!(SpectrumAnalyzer, Snapshot, Command, render);

fn choice<C: 'static>(
    label: &str,
    current: &str,
    options: &'static [(&'static str, &'static str)],
    send: Callback<C>,
    action: fn(String) -> C,
) -> Element {
    rsx! {label {"{label}"
      select {value:current,onchange:move |event| send.call(action(event.value())),
        for &(id,title) in options { option {value:id,selected:current==id,"{title}"} }
      }
    }}
}

fn render(v: &Snapshot, send: Callback<Command>) -> Element {
    let state = if !v.ready {
        "disconnected"
    } else if v.running {
        "live"
    } else {
        "stopped"
    };
    let enable = v.connected && v.ready;
    rsx! {
    div {class:"bench-keys vi-summary",
      div {role:"status",class:"vi-status","data-state":state,strong {"{state}"} span {"{v.detail}"}}
      if v.running { {key("Stop",None,false,send,Command::Stop)} } else { {key("Run",None,!enable,send,Command::Run)} }
      {key("Single",None,!enable,send,Command::Single)}
      {key("Clear",None,!v.connected,send,Command::Reset)}
      {key("Zero span",Some(v.envelope),!v.connected||v.tracking,send,Command::ZeroSpan)}
      if !v.envelope { {key("Peak → 1",None,!v.peak,send,Command::Peak)} }
    }
    if let Some(error)=v.error.as_ref().filter(|s| !s.is_empty()) {span {role:"alert","{error}"}}
    if v.retry { {key("Retry",None,false,send,Command::Retry)} }
    if v.envelope { {slot("envelope")} } else {
      div {class:"receiver",
        {slot("plot")}
        fieldset {class:"receiver-bank",disabled:!v.connected,
          div {class:"bench-pair",
            for tab in ["Frequency","Amplitude","Trace","Markers","Limits","Measure"] {
              {key(tab,Some(v.tab==tab),false,send,Command::Tab(tab))}
            }
          }
          if v.tab=="Trace" {
           {slot("traces")}
           {choice("Detector",&v.detector,&[("sample","Sample"),("peak","Peak"),("negativePeak","Negative peak"),("normal","Normal"),("voltageAverage","Voltage average"),("rms","RMS")],send,Command::Detector)}
          }
          if v.tab=="Markers" {
            label { "Marker pair"
              select {value:"{v.pair}",onchange:move |event| if let Ok(n)=event.value().parse(){send.call(Command::Pair(n))},
               for n in 1..=4 {option {value:"{n}",selected:n==v.pair,"{n}"}}
              }
            }
            {slot("markers")}
            div {class:"bench-pair",
              for (name,search) in [("Peak left","left"),("Peak right","right"),("Next peak","next")]{
                {key(name,None,!v.trace,send,Command::Search(search))}
              }
            }
          }
          {slot("fields")}
          if v.tab=="Frequency" {small {"Minimum RBW for this stop frequency is {v.minimum}."}}
        }
      }
    }
    div {class:"bench-fields",
      {slot("input")}
      if !v.envelope { {key("Tracking generator",Some(v.tracking),!v.connected,send,Command::Tracking)} }
    }
    if v.tracking {
      div {class:"bench-fields",
        {slot("output")}
        {key("Store Reference",None,!v.trace&&v.reference_error.is_none(),send,Command::StoreReference)}
        {key("Normalize",Some(v.normalized),!v.normalized&&(!v.trace||!v.stored),send,Command::Normalize)}
        small {if v.stored {"Through reference stored"} else {"Store a through sweep to normalize."}}
        if let Some(error)=&v.reference_error {span {role:"alert","{error}"}}
        {slot("tracking")}
        {key("Power sweep",Some(v.power_sweep),!v.connected,send,Command::PowerSweep)}
        {slot("power")}
        output {"TG readout {v.level} dBm"}
        small {"Offset changes the readout only. Applied power must stay between −20 and 0 dBm."}
      }
    }
    if !v.envelope {small {"Tracking requires a positive start frequency and all other outputs off."}}
    }
}
mod controls;
mod plot;
