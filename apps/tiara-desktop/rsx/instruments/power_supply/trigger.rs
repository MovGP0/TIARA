use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use std::fmt::Write;

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Edge {
    Rising,
    Falling,
    High,
    Low,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Response {
    On,
    Off,
    Toggle,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Quantity {
    Voltage,
    Current,
    Power,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Comparison {
    Below,
    Equal,
    Above,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Condition {
    On,
    Off,
    Auto,
    Measured {
        quantity: Quantity,
        comparison: Comparison,
        value: f64,
    },
}

#[derive(Clone, Copy, Serialize, Deserialize)]
struct Square {
    seconds: f64,
    duty: f64,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
struct Input {
    channels: [bool; 3],
    edge: Edge,
    response: Response,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
struct Output {
    channel: u8,
    condition: Condition,
    negative: bool,
    square: Option<Square>,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(tag = "direction", rename_all = "lowercase")]
enum Line {
    Input(Input),
    Output(Output),
}

impl Line {
    fn invalid(self) -> bool {
        match self {
            Self::Input(input) => !input.channels.contains(&true),
            Self::Output(output) => {
                output.square.is_some_and(|s| {
                    !(0.0001..=2.5).contains(&s.seconds) || !(0.1..=0.9).contains(&s.duty)
                }) || matches!(output.condition, Condition::Measured{value,..} if value < 0.0)
            }
        }
    }
}

#[derive(Deserialize)]
struct Node {
    id: String,
    label: String,
}
use crate::instruments::power::{Tick, interval};

struct Point {
    x: f64,
    high: bool,
}

struct Trace {
    last: String,
    next: Option<String>,
    points: Vec<Point>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sample {
    at_ps: Tick,
    high: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Status {
    connected: bool,
    high: Option<bool>,
    next_ps: Option<Tick>,
    trace: Vec<Sample>,
}

impl Status {
    #[allow(
        clippy::cast_precision_loss,
        reason = "Subtract exact ticks before projecting to display pixels"
    )]
    fn preview(&self) -> Option<Trace> {
        let start = self.trace.first()?.at_ps.ps();
        let last = self.trace.last()?.at_ps.ps();
        let span = self
            .next_ps
            .map_or(last, Tick::ps)
            .saturating_sub(start)
            .max(1);
        let points = self
            .trace
            .iter()
            .map(|sample| Point {
                x: 390.0 * sample.at_ps.ps().saturating_sub(start) as f64 / span as f64,
                high: sample.high,
            })
            .collect();
        Some(Trace {
            last: interval(last),
            next: self.next_ps.map(|v| interval(v.ps())),
            points,
        })
    }
}

#[derive(Deserialize)]
struct InputSnapshot {
    legacy: bool,
    fixed: bool,
    options: Vec<Node>,
    ports: [String; 5],
    disabled: bool,
    lines: Option<Vec<Option<Line>>>,
    status: Option<Vec<Status>>,
}

#[allow(
    clippy::struct_excessive_bools,
    reason = "Independent bench and editor states"
)]
struct Snapshot<'a> {
    legacy: bool,
    fixed: bool,
    options: &'a [Node],
    ports: &'a [String; 5],
    selected: usize,
    disabled: bool,
    line: Option<Line>,
    edited: bool,
    trace: Option<Trace>,
    state: &'static str,
}

enum Command {
    SelectLineCommand { index: usize },
    ConnectLineCommand { index: usize, value: String },
    EditLineCommand { line: Option<Line> },
    ApplyLineCommand,
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum TriggerCommand {
    ConnectLineCommand { index: usize, value: String },
    ApplyLinesCommand { lines: [Option<Line>; 4] },
}

#[derive(Clone, Copy, Default)]
enum Draft {
    #[default]
    Unchanged,
    Edited(Option<Line>),
}

crate::instrument_view!(SupplyTrigger, InputSnapshot, TriggerCommand, trigger);

fn trigger(input: &InputSnapshot, send: Callback<TriggerCommand>) -> Element {
    let mut selection = use_signal(|| 0_usize);
    let mut draft = use_signal(Draft::default);
    let selected = selection();
    let mut lines = std::array::from_fn(|i| {
        input
            .lines
            .as_ref()
            .and_then(|v| v.get(i))
            .copied()
            .flatten()
    });
    let applied = lines[selected];
    let status = input.status.as_ref().and_then(|v| v.get(selected));
    let state = match status {
        Some(s) if s.connected => match (applied, s.high) {
            (None, _) => "Disabled",
            (_, None) => "Waiting",
            (_, Some(true)) => "High",
            (_, Some(false)) => "Low",
        },
        _ => "Unwired",
    };
    let (line, edited) = match draft() {
        Draft::Unchanged => (applied, false),
        Draft::Edited(next) => (next, true),
    };
    lines[selected] = line;
    let edit = use_callback(move |command| match command {
        Command::SelectLineCommand { index } => {
            selection.set(index);
            draft.set(Draft::Unchanged);
        }
        Command::ConnectLineCommand { index, value } => {
            send.call(TriggerCommand::ConnectLineCommand { index, value });
        }
        Command::EditLineCommand { line } => draft.set(Draft::Edited(line)),
        Command::ApplyLineCommand => {
            send.call(TriggerCommand::ApplyLinesCommand { lines });
            draft.set(Draft::Unchanged);
        }
    });
    render(
        &Snapshot {
            legacy: input.legacy,
            fixed: input.fixed,
            options: &input.options,
            ports: &input.ports,
            selected,
            disabled: input.disabled,
            line,
            edited,
            trace: status.and_then(Status::preview),
            state,
        },
        edit,
    )
}

fn render(view: &Snapshot<'_>, send: Callback<Command>) -> Element {
    if view.legacy {
        return rsx! { small { "Place a new supply to use D0–D3. This supply has only its six original output pins." } };
    }
    let selected = view.selected;
    let direction = match view.line {
        Some(Line::Input(_)) => "input",
        Some(Line::Output(_)) => "output",
        None => "off",
    };
    rsx! {
        fieldset { class:"supply-trigger", disabled:view.disabled,
            div { class:"power-keys",
                for index in 0..4 {
                    button { class:"vi-key", r#type:"button", aria_pressed:"{selected==index}",
                        onclick:move |_| send.call(Command::SelectLineCommand{index}),
                        span { class:"vi-lamp", aria_hidden:"true" } "D{index}"
                    }
                }
                strong { class:"supply-state", "{view.state}" }
            }
            div { class:"power-leads",
                for (index,label) in [(selected,format!("D{selected}")),(4,"DGND".to_string())] {
                    if view.fixed {
                        span { class:"vi-port", "{label} · " if view.ports[index].is_empty() { "Open" } else { "Connected" } }
                    } else {
                        label { "{label}"
                            select { value:"{view.ports[index]}",
                                onchange:move |e| send.call(Command::ConnectLineCommand{index,value:e.value()}),
                                option { value:"", "Disconnected" }
                                for node in view.options { option { value:"{node.id}", "{node.label}" } }
                            }
                        }
                    }
                }
            }
            label { "Direction"
                select { value:direction, onchange:move |e| {
                    let line = match e.value().as_str() {
                        "input" => Some(Line::Input(Input{channels:[true,false,false],edge:Edge::Rising,response:Response::On})),
                        "output" => Some(Line::Output(Output{channel:1,condition:Condition::On,negative:false,square:None})),
                        _ => None,
                    };
                    send.call(Command::EditLineCommand{line});
                },
                    option { value:"off", "Disabled" } option { value:"input", "Input" } option { value:"output", "Output" }
                }
            }
            if let Some(Line::Input(line))=view.line { {input_setup(line,send)} }
            if let Some(Line::Output(line))=view.line { {output_setup(line,send)} }
            button { class:"vi-key", r#type:"button", disabled: !view.edited || view.line.is_some_and(Line::invalid),
                onclick:move |_| send.call(Command::ApplyLineCommand), "Apply D{selected}" }
            if let Some(trace) = &view.trace { {preview(trace)} }
        }
    }
}

fn input_setup(line: Input, send: Callback<Command>) -> Element {
    let edit = move |new| {
        send.call(Command::EditLineCommand {
            line: Some(Line::Input(new)),
        });
    };
    let edge = match line.edge {
        Edge::Rising => "rising",
        Edge::Falling => "falling",
        Edge::Low => "low",
        Edge::High => "high",
    };
    let response = match line.response {
        Response::On => "on",
        Response::Off => "off",
        Response::Toggle => "toggle",
    };
    rsx! {
        div { class:"power-keys",
            for (index,on) in line.channels.into_iter().enumerate() {
                button { class:"vi-key", r#type:"button", aria_pressed:"{on}",
                    onclick:move |_| {
                        let mut channels=line.channels;
                        channels[index] = !on;
                        edit(Input{channels,..line});
                    },
                    span { class:"vi-lamp",aria_hidden:"true" } "Control CH{index+1}"
                }
            }
        }
        div { class:"trigger-fields",
            label { "Input condition"
                select { value:edge, onchange:move |e|{
                    let edge = match e.value().as_str() {"falling"=>Edge::Falling, "low"=>Edge::Low,"high"=>Edge::High,_=>Edge::Rising};
                    edit(Input{edge,..line});
                },
                    for name in ["Rising","Falling","High","Low"] { option { value:"{name.to_lowercase()}", "{name}" } }
                }
            }
            label { "Response"
                select { value:response, onchange:move |e|{
                    let response = match e.value().as_str() {"off"=>Response::Off, "toggle"=>Response::Toggle,_=>Response::On};
                    edit(Input{response,..line});
                },
                    option { value:"on","Output on" } option { value:"off","Output off" } option { value:"toggle","Toggle" }
                }
            }
        }
        small { "Low 0–0.8 V · High 2.5–3.3 V · A level fires once on entry." }
    }
}

fn output_setup(line: Output, send: Callback<Command>) -> Element {
    let edit = move |new| {
        send.call(Command::EditLineCommand {
            line: Some(Line::Output(new)),
        });
    };
    let (kind, unit) = match line.condition {
        Condition::On => ("on", ""),
        Condition::Off => ("off", ""),
        Condition::Auto => ("auto", ""),
        Condition::Measured { quantity, .. } => match quantity {
            Quantity::Voltage => ("voltage", "V"),
            Quantity::Current => ("current", "A"),
            Quantity::Power => ("power", "W"),
        },
    };
    let number = |value: String| value.parse::<f64>().unwrap_or_default();
    rsx! {
        div {class:"trigger-fields",
            label {"Source channel"
                select {value:"{line.channel}", onchange:move |e| if let Ok(channel)=e.value().parse() { edit(Output{channel,..line}); },
                    for n in 1..=3 {option{value:"{n}", "CH{n}"}}
                }
            }
            label {"Output condition"
                select {value:kind, onchange:move |e|{
                    let condition=match e.value().as_str(){
                        "on"=>Condition::On,"off"=>Condition::Off,"auto"=>Condition::Auto,
                        name=>{
                            let quantity=match name{"voltage"=>Quantity::Voltage,"current"=>Quantity::Current,_=>Quantity::Power};
                            Condition::Measured{quantity,comparison:Comparison::Above,value:0.0}
                        }
                    };
                    edit(Output{condition,..line});
                },
                    option{value:"on","Output on"} option{value:"off","Output off"}
                    option{value:"voltage","Voltage"} option{value:"current","Current"} option{value:"power","Power"} option{value:"auto","Auto"}
                }
            }
            if let Condition::Measured{quantity,comparison,value}=line.condition {
                label { "Comparison"
                    select { value:match comparison {Comparison::Above=>"above",Comparison::Below=>"below",Comparison::Equal=>"equal"},
                        onchange:move |e|{
                            let comparison=match e.value().as_str(){"below"=>Comparison::Below,"equal"=>Comparison::Equal,_=>Comparison::Above};
                            edit(Output{condition:Condition::Measured{quantity,comparison,value},..line});
                        },
                        option{value:"above","Above"} option{value:"equal","Equal"} option{value:"below","Below"}
                    }
                }
                label {"Threshold ({unit})"
                    input {r#type:"number",step:"any",min:0,required:true,value:"{value}",
                        oninput:move |e|edit(Output{condition:Condition::Measured{quantity,comparison,value:number(e.value())},..line})}
                }
            }
            label { "Signal"
                select { value:if line.square.is_some() {"square"} else {"level"},
                    onchange:move |e|edit(Output{square:(e.value()=="square").then_some(Square{seconds:0.001,duty:0.5}),..line}),
                    option{value:"level","Level"} option{value:"square","Square"}
                }
            }
            label { "Polarity"
                select { value:if line.negative {"negative"} else {"positive"},
                    onchange:move |e|edit(Output{negative:e.value()=="negative",..line}),
                    option{value:"positive","Positive"} option{value:"negative","Negative"}
                }
            }
            if let Some(square)=line.square {
                label {"Period (ms)"
                    input { r#type:"number",min:"0.1",max:2500,step:"any",required:true,value:"{square.seconds*1000.0}",
                        oninput:move |e|edit(Output{square:Some(Square{seconds:number(e.value())/1000.0,..square}),..line}) }
                }
                label {"Duty (%)"
                    input { r#type:"number",min:10,max:90,step:"any",required:true,value:"{square.duty*100.0}",
                        oninput:move |e|edit(Output{square:Some(Square{duty:number(e.value())/100.0,..square}),..line}) }
                }
            }
        }
        small { "0 / 3.3 V output · Square period 0.1–2500 ms · Duty 10–90%" }
    }
}

fn preview(trace: &Trace) -> Element {
    let mut path = String::new();
    for (i, point) in trace.points.iter().enumerate() {
        let y = if point.high { 8 } else { 40 };
        if i == 0 {
            let _ = write!(path, "M0 {y}");
        } else {
            let _ = write!(path, " H{} V{y}", point.x);
        }
    }
    path.push_str(" H400");
    rsx! {
        div { class:"timer-preview",
            div { span {"Last transition · {trace.last}"} span {if let Some(next)=&trace.next {"Next · {next}"}} }
            svg { view_box:"0 0 400 48",preserve_aspect_ratio:"none","aria-label":"Digital transitions",
                path { d:path,fill:"none",stroke:"#76dbff",stroke_width:2,vector_effect:"non-scaling-stroke" }
            }
        }
    }
}
