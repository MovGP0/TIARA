use super::fields::{choice, number};
use crate::instruments::controls::{key, slot};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(ScopeTrigger, Editor, Command, render);

#[derive(Deserialize)]
struct Editor {
    trigger: Trigger,
    condition: Condition,
    channels: Vec<String>,
    units: Vec<String>,
    running: bool,
    range: Option<[f64; 2]>,
    standards: Vec<String>,
    rates: Vec<f64>,
    lines: f64,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Trigger {
    source: usize,
    slope: String,
    level_volts: f64,
    auto: bool,
    coupling: Option<String>,
    noise_reject: Option<bool>,
    holdoff_seconds: Option<f64>,
}
#[derive(Deserialize)]
struct Timing {
    test: String,
    lower: Option<f64>,
    upper: Option<f64>,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum Condition {
    Edge,
    Pulse {
        timing: Timing,
    },
    Slope {
        low: f64,
        high: f64,
        timing: Timing,
    },
    Pattern {
        bits: Vec<String>,
        levels: Vec<f64>,
        timing: Option<Timing>,
    },
    Timeout {
        seconds: f64,
    },
    Runt {
        low: f64,
        high: f64,
        timing: Option<Timing>,
    },
    Window {
        low: f64,
        high: f64,
        event: String,
        seconds: f64,
    },
    Delay {
        other: usize,
        level: f64,
        edge: String,
        timing: Timing,
    },
    SetupHold {
        data: usize,
        level: f64,
        setup: Option<f64>,
        hold: Option<f64>,
    },
    Nth {
        count: f64,
        idle: f64,
    },
    Video {
        standard: String,
        rate: f64,
        sync: String,
        line: f64,
    },
    Bus {
        on: Match,
    },
}
#[derive(Deserialize)]
struct Match {
    event: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
enum Edit {
    Auto(bool),
    NoiseReject(bool),
    HoldoffSeconds(f64),
    Coupling(String),
    Slope(String),
    LevelVolts(f64),
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
enum ConditionEdit {
    Low(f64),
    High(f64),
    Other(usize),
    Data(usize),
    Level(f64),
    Edge(String),
    Setup(f64),
    Hold(f64),
    Event(String),
    Seconds(f64),
    Idle(f64),
    Count(f64),
    Rate(f64),
    Sync(String),
    Line(f64),
}
#[derive(Clone, Serialize)]
#[serde(tag = "type")]
#[allow(
    clippy::enum_variant_names,
    reason = "Explicit message suffixes across the bridge"
)]
enum Command {
    KindCommand { kind: String },
    ForceCommand,
    EditCommand { patch: Edit },
    ConditionCommand { patch: ConditionEdit },
    SourceCommand { source: usize },
    BandCommand,
    MidpointCommand,
    BitCommand { index: usize, state: String },
    ThresholdCommand { index: usize, value: f64 },
    QualifyCommand { enabled: bool },
    ViolationCommand { violation: String },
    DurationCommand { test: String },
    LimitCommand { lower: bool, value: f64 },
    StandardCommand { standard: String },
}

pub(super) fn title(name: &str) -> String {
    match name {
        "ntsc" => "NTSC".into(),
        "pal" => "PAL/SECAM".into(),
        "i2c" => "I²C".into(),
        "uart" => "RS232 / UART".into(),
        "spi" | "can" | "dc" | "ac" | "tx" | "rx" => name.to_uppercase(),
        _ if name.starts_with(['i', 'p'])
            && name.as_bytes().get(1).is_some_and(u8::is_ascii_digit) =>
        {
            format!("{}{}", &name[1..], &name[..1])
        }
        _ => {
            let mut out = String::new();
            for (i, c) in name.chars().enumerate() {
                if i == 0 {
                    out.push(c.to_ascii_uppercase());
                } else if c.is_ascii_uppercase() {
                    out.push(' ');
                    out.push(c.to_ascii_lowercase());
                } else {
                    out.push(c);
                }
            }
            out
        }
    }
}

pub(super) fn options(
    label: &str,
    current: &str,
    items: &[&str],
    set: impl Fn(String) + 'static,
) -> Element {
    choice(
        label,
        current,
        items.iter().map(|name| (*name, title(name))),
        set,
    )
}

fn source(
    label: &str,
    value: usize,
    channels: &[String],
    set: impl Fn(usize) + 'static,
) -> Element {
    choice(
        label,
        &value.to_string(),
        channels.iter().enumerate(),
        move |s| {
            if let Ok(index) = s.parse() {
                set(index);
            }
        },
    )
}

fn levels(v: &Editor, send: Callback<Command>) -> Element {
    let t = &v.trigger;
    let c = &v.condition;
    let unit = &v.units[t.source];
    let label = match c {
        Condition::Delay { .. } => "Source A",
        Condition::SetupHold { .. } => "Clock",
        _ => "Trigger source",
    };
    let bipolar = matches!(
        c,
        Condition::Pulse { .. } | Condition::Runt { .. } | Condition::Video { .. }
    );
    let slopes = if matches!(
        c,
        Condition::Edge
            | Condition::Timeout { .. }
            | Condition::Window { .. }
            | Condition::Bus { .. }
    ) {
        &["rising", "falling", "either"][..]
    } else {
        &["rising", "falling"][..]
    };
    let edit = move |patch| send.call(Command::EditCommand { patch });
    let put = move |patch| send.call(Command::ConditionCommand { patch });
    let band = match c {
        Condition::Slope { low, high, .. }
        | Condition::Runt { low, high, .. }
        | Condition::Window { low, high, .. } => Some((*low, *high)),
        _ => None,
    };
    rsx! {
        div {class:"scope-bank",
            {source(label,t.source,&v.channels,move |source|send.call(Command::SourceCommand{source}))}
            if bipolar {
                {options("Polarity",if t.slope=="falling" {"negative"} else {"positive"},&["positive","negative"],
                    move |s|edit(Edit::Slope(if s=="negative" {"falling".into()} else {"rising".into()})))}
            } else {
                {options("Slope",&t.slope,slopes,move |s|edit(Edit::Slope(s)))}
            }
        }
        if let Some((low,high))=band {
            div {class:"scope-bank",
                {number(&format!("Lower level ({unit})"),low,None,None,false,move |n|put(ConditionEdit::Low(n)))}
                {number(&format!("Upper level ({unit})"),high,None,None,false,move |n|put(ConditionEdit::High(n)))}
            }
            {key("Set 10% / 90%",None,v.range.is_none_or(|[a,b]|a.to_bits()==b.to_bits()),send,Command::BandCommand)}
        } else {
            div {class:"scope-bank",
                {number(&format!("Trigger level ({unit})"),t.level_volts,None,None,false,move |n|edit(Edit::LevelVolts(n)))}
                {key("Set 50%",None,v.range.is_none(),send,Command::MidpointCommand)}
            }
        }
    }
}

fn seconds(label: &str, value: f64, set: impl Fn(f64) + 'static) -> Element {
    number(label, value, Some(1e-12), Some(10.0), false, set)
}

fn timing(c: &Condition, send: Callback<Command>) -> Element {
    let limits = match c {
        Condition::Pulse { timing }
        | Condition::Slope { timing, .. }
        | Condition::Delay { timing, .. } => Some(timing),
        Condition::Pattern { timing, .. } | Condition::Runt { timing, .. } => timing.as_ref(),
        _ => None,
    };
    let tests = if matches!(c, Condition::Pattern { .. } | Condition::Delay { .. }) {
        &["less", "greater", "inside", "outside"][..]
    } else {
        &["less", "greater", "inside"][..]
    };
    rsx! {
        if matches!(c,Condition::Pattern{..}|Condition::Runt{..}) {
            label {input {r#type:"checkbox",checked:limits.is_some(),onchange:move |event|send.call(Command::QualifyCommand{enabled:event.checked()})} " Qualify duration"}
        }
        if let Some(t)=limits {
            {options("Time comparison",&t.test,tests,move |test|send.call(Command::DurationCommand{test}))}
            div {class:"scope-bank",
                if let Some(value)=t.lower { {seconds("Lower (s)",value,move |value|send.call(Command::LimitCommand{lower:true,value}))} }
                if let Some(value)=t.upper { {seconds("Upper (s)",value,move |value|send.call(Command::LimitCommand{lower:false,value}))} }
            }
        }
    }
}

fn specific(v: &Editor, send: Callback<Command>) -> Element {
    let put = move |patch| send.call(Command::ConditionCommand { patch });
    let c = &v.condition;
    let states = if matches!(
        c,
        Condition::Pattern {
            timing: Some(_),
            ..
        }
    ) {
        &["ignore", "high", "low"][..]
    } else {
        &["ignore", "high", "low", "rising", "falling"][..]
    };
    rsx! {
        if let Condition::Pattern{bits,levels,..}=c {
            for (index,state) in bits.iter().enumerate() {
                div {class:"scope-bank",
                    {options(&format!("CH{} state",index+1),state,states,move |state|send.call(Command::BitCommand{index,state}))}
                    {number(&format!("CH{} threshold ({})",index+1,v.units[index]),levels[index],None,None,false,
                        move |value|send.call(Command::ThresholdCommand{index,value}))}
                }
            }
        }
        if let Condition::Delay{other,level,edge,..}=c {
            div {class:"scope-bank",
                {source("Source B",*other,&v.channels,move |n|put(ConditionEdit::Other(n)))}
                {number(&format!("Second level ({})",v.units[*other]),*level,None,None,false,move |n|put(ConditionEdit::Level(n)))}
                {options("Edge B",edge,&["rising","falling"],move |s|put(ConditionEdit::Edge(s)))}
            }
        }
        if let Condition::SetupHold{data,level,setup,hold}=c {
            div {class:"scope-bank",
                {source("Data",*data,&v.channels,move |n|put(ConditionEdit::Data(n)))}
                {number(&format!("Second level ({})",v.units[*data]),*level,None,None,false,move |n|put(ConditionEdit::Level(n)))}
            }
            {options("Violation",if setup.is_none() {"hold"} else if hold.is_none() {"setup"} else {"both"},
                &["setup","hold","both"],move |violation|send.call(Command::ViolationCommand{violation}))}
            if let Some(value)=setup { {seconds("Setup (s)",*value,move |n|put(ConditionEdit::Setup(n)))} }
            if let Some(value)=hold { {seconds("Hold (s)",*value,move |n|put(ConditionEdit::Hold(n)))} }
        }
        if let Condition::Window{event,seconds:duration,..}=c {
            {options("Window event",event,&["enter","exit","dwell"],move |s|put(ConditionEdit::Event(s)))}
            if event=="dwell" { {seconds("Dwell (s)",*duration,move |n|put(ConditionEdit::Seconds(n)))} }
        }
        if let Condition::Timeout{seconds:duration}=c {
            {seconds("Timeout (s)",*duration,move |n|put(ConditionEdit::Seconds(n)))}
        }
        if let Condition::Nth{idle,count}=c {
            div {class:"scope-bank",
                {seconds("Idle (s)",*idle,move |n|put(ConditionEdit::Idle(n)))}
                {number("Edge count",*count,Some(1.0),None,true,move |n|put(ConditionEdit::Count(n)))}
            }
        }
        {timing(c,send)}
        if let Condition::Video{standard,rate,sync,line}=c {
            div {class:"scope-bank",
                {choice("Standard",standard,v.standards.iter().map(|s|(s,title(s))),move |standard|send.call(Command::StandardCommand{standard}))}
                {choice("Rate (Hz)",&rate.to_string(),v.rates.iter().map(|r|(r,r.to_string())),move |s|if let Ok(n)=s.parse(){put(ConditionEdit::Rate(n));})}
                {options("Sync",sync,if matches!(standard.as_str(),"ntsc"|"pal"){&["all","line","odd","even"]} else {&["all","line"]},
                    move |s|put(ConditionEdit::Sync(s)))}
                if sync=="line" { {number("Line number",*line,Some(1.0),Some(v.lines),true,move |n|put(ConditionEdit::Line(n)))} }
            }
        }
        if matches!(c,Condition::Bus{..}) { {slot("bus")} }
    }
}

fn render(v: &Editor, send: Callback<Command>) -> Element {
    let t = &v.trigger;
    let edit = move |patch| send.call(Command::EditCommand { patch });
    let show_edge = match &v.condition {
        Condition::Pattern { .. } => false,
        Condition::Bus { on } => on.event == "observe",
        _ => true,
    };
    let kind = match &v.condition {
        Condition::Edge => "edge",
        Condition::Pulse { .. } => "pulse",
        Condition::Slope { .. } => "slope",
        Condition::Pattern { .. } => "pattern",
        Condition::Timeout { .. } => "timeout",
        Condition::Runt { .. } => "runt",
        Condition::Window { .. } => "window",
        Condition::Delay { .. } => "delay",
        Condition::SetupHold { .. } => "setupHold",
        Condition::Nth { .. } => "nth",
        Condition::Video { .. } => "video",
        Condition::Bus { .. } => "bus",
    };
    rsx! {
        div {class:"scope-tool",
            div {class:"scope-bank",
                {options("Trigger type",kind,&["edge","pulse","slope","video","pattern","timeout","runt","window","delay","setupHold","nth","bus"],
                    move |kind|send.call(Command::KindCommand{kind}))}
                {options("Sweep",if t.auto {"auto"} else {"normal"},&["auto","normal"],move |s|edit(Edit::Auto(s=="auto")))}
            }
            div {class:"scope-row",
                {key("Force trigger",None,!v.running,send,Command::ForceCommand)}
                label {input {r#type:"checkbox",checked:t.noise_reject.unwrap_or_default(),onchange:move |event|edit(Edit::NoiseReject(event.checked()))} "Noise reject"}
            }
            div {class:"scope-bank",
                {number("Holdoff (s)",t.holdoff_seconds.unwrap_or(8e-9),Some(8e-9),Some(10.0),false,move |n|edit(Edit::HoldoffSeconds(n)))}
                if matches!(v.condition,Condition::Edge) {
                    {options("Trigger coupling",t.coupling.as_deref().unwrap_or("dc"),&["dc","ac","lowReject","highReject"],move |s|edit(Edit::Coupling(s)))}
                }
            }
            if show_edge { {levels(v,send)} }
            {specific(v,send)}
            small {"Use at least one sample per time limit. Trigger filters affect detection only. AC and low reject use 10 Hz and 75 kHz high-pass filters. High reject uses a 75 MHz low-pass. Noise reject weights each new sample by 25%. Signals above Nyquist may alias."}
        }
    }
}
