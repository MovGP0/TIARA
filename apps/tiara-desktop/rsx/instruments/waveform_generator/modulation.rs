use super::{choice, key, slot};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct Snapshot {
    kind: String,
    source: String,
    waveform: String,
    pulse: bool,
    inverted: bool,
    suppressed: bool,
    levels: Option<[String; 2]>,
    excursion: bool,
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
enum Command {
    Kind(String),
    Source(String),
    Waveform(String),
    Inverted(bool),
    Suppressed(bool),
}

crate::instrument_view!(WaveformModulation, Snapshot, Command, render);

fn render(v: &Snapshot, send: Callback<Command>) -> Element {
    let external = v.source == "external";
    let polarity = if v.inverted { "negative" } else { "positive" };
    rsx! {
    div { class:"gen-section gen-source",
      div { class:"gen-compact gen-three",
       label { "Modulation type"
        select { disabled:v.pulse,value:"{v.kind}",onchange:move |event| send.call(Command::Kind(event.value())),
         for kind in ["am","fm","pm","pwm","ask","fsk","psk"] {
           option { value:kind,disabled:(kind=="pwm")!=v.pulse,selected:v.kind==kind,"{kind.to_uppercase()}" }
         }
        }
       }
       {choice("Modulation source",&v.source,&[("internal","Internal"),("external","External")],false,send,Command::Source)}
       if v.levels.is_some() {
         {choice("Polarity",polarity,&[("positive","Positive"),("negative","Negative")],false,send,|s| Command::Inverted(s=="negative"))}
       } else if !external {
         {choice("Modulation waveform",&v.waveform,&[("sine","Sine"),("square","Square"),("triangle","Triangle"),("upRamp","Up ramp"),("downRamp","Down ramp"),("noise","Noise"),("arbitrary","Arbitrary")],false,send,Command::Waveform)}
       }
       {slot("fields")}
       if v.kind=="am" {
         label { class:"gen-suppress",
           input {r#type:"checkbox",checked:v.suppressed,onchange:move |event| send.call(Command::Suppressed(event.checked()))}
           "Suppress carrier"
         }
       }
      }
      if let Some([low,high])=&v.levels {
        small { if external {"External key"} else {"Square key · 50% duty"} " · Low {low} · High {high}" }
      }
      if v.excursion {small {"The FM excursion exceeds 25 MHz. Sine output is limited to 2 Vpp."}}
      if v.pulse {small {"PWM varies the pulse width in both directions. Select a different carrier for other modulation types."}}
      if external { {slot("input")} } else if v.levels.is_none() {
        if v.waveform=="noise" {small {"Noise · 32 held samples per modulation cycle."}}
        if v.waveform=="arbitrary" {small {"One cycle uses the channel’s arbitrary samples below."}}
      }
    }
    }
}

#[derive(Deserialize)]
struct Sum {
    source: String,
    amplitude: String,
    rate: String,
}

crate::instrument_view!(WaveformSum, Sum, Command, sum);

fn sum(v: &Sum, send: Callback<Command>) -> Element {
    rsx! {div {class:"gen-section gen-source",
      div {class:"gen-compact gen-three",
        {choice("Sum source",&v.source,&[("sine","Sine"),("square","Square"),("ramp","Ramp"),("noise","Noise"),("arbitrary","Arbitrary")],false,send,Command::Source)}
        {slot("fields")}
      }
      small {"Added amplitude · {v.amplitude}"
       if v.source=="arbitrary" {" · Uses the channel’s arbitrary samples below."}
       if v.source=="noise" {" · Noise samples at {v.rate}"}
      }
    }}
}

#[derive(Deserialize)]
struct External {
    digital: bool,
    text: String,
    valid: bool,
    dirty: bool,
}
#[derive(Clone, Serialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
enum InputCommand {
    Draft(String),
    Apply,
}

crate::instrument_view!(WaveformExternal, External, InputCommand, input_view);

fn input_view(v: &External, send: Callback<InputCommand>) -> Element {
    rsx! {div {class:"gen-samples",
     div {class:"gen-input",
       label {
         if v.digital {"External bits"} else {"External voltages"}
         textarea {spellcheck:"false",rows:1,value:"{v.text}",aria_invalid:(!v.valid).to_string(),oninput:move |event| send.call(InputCommand::Draft(event.value()))}
       }
       {key("Apply input",None,!v.valid||!v.dirty,send,InputCommand::Apply)}
     }
     small {role:(!v.valid).then_some("alert"),
       "Simulated input · Enter 1–8192 "
       if v.digital {"bits (0 or 1)"} else {"voltages from −5 to 5 V, separated by commas or spaces"}
       ". Each sample is held until the next. The sequence repeats."
     }
    }}
}
