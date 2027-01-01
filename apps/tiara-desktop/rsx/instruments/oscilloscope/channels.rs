use crate::instruments::controls::inputs::{Dial, DialCommand, RotaryDial, Scale};
use crate::instruments::controls::key;
use dioxus::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};

crate::instrument_view!(ScopeControls, Controls, Value, render);

#[derive(Deserialize)]
struct Controls {
    id: String,
    disabled: bool,
    selected: usize,
    settings: Value,
    xy: Option<Axes>,
}

#[derive(Deserialize)]
struct Axes {
    enabled: bool,
    x: usize,
    y: usize,
}

#[derive(Clone, Copy)]
enum Axis {
    Time,
    X(usize),
    Y(usize),
}

#[derive(Clone, Copy)]
enum Target {
    Vertical,
    Offset,
    Horizontal,
    Position,
    Level,
    Cursor(Axis, usize),
}

#[derive(Clone)]
enum ScopeControlsCommand {
    Dial { target: Target, value: f64 },
    ToggleChannelCommand,
    ToggleCursorsCommand,
    CursorSourceCommand { source: usize },
    TriggerSourceCommand { source: usize },
    SlopeCommand { slope: String },
    SweepCommand { auto: bool },
}

fn source(
    label: &str,
    current: usize,
    send: Callback<ScopeControlsCommand>,
    cursor: bool,
) -> Element {
    rsx! {
        label { "{label}"
            select { value:"{current}", onchange:move |event| {
                if let Ok(source)=event.value().parse() {
                    send.call(if cursor {ScopeControlsCommand::CursorSourceCommand{source}} else {ScopeControlsCommand::TriggerSourceCommand{source}});
                }
            },
                for i in 0..4 {
                    option { value:"{i}",selected:i==current,"CH{i+1}" }
                }
            }
        }
    }
}

fn render(c: &Controls, change: Callback<Value>) -> Element {
    let model = use_context::<Signal<Controls>>();
    let send = use_callback(move |command| change.call(model.peek().apply(command)));
    let trigger = &c.settings["trigger"];
    let edge = c.settings["acquisition"]["mode"] != "roll"
        && (trigger["condition"].is_null() || trigger["condition"]["kind"] == "edge");
    let slope = trigger["slope"].as_str().unwrap_or_default();
    let auto = trigger["auto"] == true;
    let enabled = c.settings["channels"][c.selected]["enabled"] == true;
    let cursors = c.settings["cursors"]["enabled"] == true;
    let xy = c.xy.as_ref().filter(|v| v.enabled);
    let channel = c.selected + 1;
    rsx! {
        fieldset { disabled:c.disabled,
            div {class:"scope-row",
                span {class:"vi-trace","data-channel":"ch{channel}","CH{channel} · Vertical"}
                button { class:"vi-key",r#type:"button",aria_pressed:"{enabled}", "data-channel":"ch{channel}",
                    onclick:move |_|send.call(ScopeControlsCommand::ToggleChannelCommand),
                    span { class:"vi-lamp",aria_hidden:"true" }
                    if enabled {"Enabled"} else {"Off"}
                }
                {key("Cursors",Some(cursors),false,send,ScopeControlsCommand::ToggleCursorsCommand)}
            }
            if cursors {
                if let Some(Axes{x,y,..})=xy {small {"X CH{x+1} · Y CH{y+1}"}}
                else { {source("Cursor source",index(&c.settings["cursors"]),send,true)} }
                div { class:"scope-bank",{pair(c,xy,0,send)} }
                div { class:"scope-bank",{pair(c,xy,1,send)} }
            } else {
                div { class:"scope-bank",{knob(c, Target::Vertical, send)} {knob(c,Target::Offset,send)} }
                div { class:"scope-bank",{knob(c,Target::Horizontal,send)} {knob(c,Target::Position,send)} }
                if edge {
                    div { class:"scope-edge",
                        {source("Trigger source",index(trigger),send,false)}
                        label { "Slope"
                            select { value:"{slope}",onchange:move |e| send.call(ScopeControlsCommand::SlopeCommand{slope:e.value()}),
                                for (value,label) in [("rising","Rising"),("falling","Falling"),("either","Either")] {
                                    option { value,selected:value==slope,"{label}" }
                                }
                            }
                        }
                        label { "Trigger"
                            select { value:if auto {"auto"} else {"normal"},
                                onchange:move |e|send.call(ScopeControlsCommand::SweepCommand{auto:e.value()=="auto"}),
                                option { value:"auto",selected:auto,"Auto" }
                                option { value:"normal",selected:!auto,"Normal" }
                            }
                        }
                    }
                    {knob(c,Target::Level,send)}
                }
            }
        }
    }
}

fn index(value: &Value) -> usize {
    value["source"]
        .as_u64()
        .and_then(|n| usize::try_from(n).ok())
        .unwrap_or_default()
}

fn number(value: &Value) -> f64 {
    value.as_f64().unwrap_or_default()
}

impl Controls {
    fn apply(&self, command: ScopeControlsCommand) -> Value {
        let mut next = self.settings.clone();
        let channel = self.selected;
        match command {
            ScopeControlsCommand::ToggleChannelCommand => {
                next["channels"][channel]["enabled"] =
                    json!(next["channels"][channel]["enabled"] != true);
            }
            ScopeControlsCommand::ToggleCursorsCommand => {
                next["cursors"]["enabled"] = json!(next["cursors"]["enabled"] != true);
            }
            ScopeControlsCommand::CursorSourceCommand { source } => {
                next["cursors"]["source"] = json!(source);
            }
            ScopeControlsCommand::TriggerSourceCommand { source } => {
                next["trigger"]["source"] = json!(source);
            }
            ScopeControlsCommand::SlopeCommand { slope } => next["trigger"]["slope"] = slope.into(),
            ScopeControlsCommand::SweepCommand { auto } => next["trigger"]["auto"] = auto.into(),
            ScopeControlsCommand::Dial { target, value } => match target {
                Target::Vertical => next["channels"][channel]["voltsPerDiv"] = value.into(),
                Target::Offset => next["channels"][channel]["offsetVolts"] = value.into(),
                Target::Horizontal => next["secondsPerDiv"] = value.into(),
                Target::Position => {
                    next["positionDiv"] = (value / number(&next["secondsPerDiv"]))
                        .clamp(-5.0, 5.0)
                        .into();
                }
                Target::Level => next["trigger"]["levelVolts"] = value.into(),
                Target::Cursor(axis, i) => {
                    let (key, limit) = axis.bounds();
                    let div = match axis {
                        Axis::Time => {
                            value / number(&next["secondsPerDiv"]) + number(&next["positionDiv"])
                        }
                        Axis::X(ch) | Axis::Y(ch) => {
                            let vertical = &next["channels"][ch];
                            (value + number(&vertical["offsetVolts"]))
                                / number(&vertical["voltsPerDiv"])
                        }
                    };
                    next["cursors"][key][i] = div.clamp(-limit, limit).into();
                }
            },
        }
        next
    }
}

impl Axis {
    const fn bounds(self) -> (&'static str, f64) {
        match self {
            Self::Y(_) => ("voltageDiv", 4.0),
            Self::Time | Self::X(_) => ("timeDiv", 5.0),
        }
    }
}

fn pair(
    c: &Controls,
    xy: Option<&Axes>,
    i: usize,
    send: Callback<ScopeControlsCommand>,
) -> Element {
    let (a, b) = xy.map_or_else(
        || (Axis::Time, Axis::Y(index(&c.settings["cursors"]))),
        |axes| (Axis::X(axes.x), Axis::Y(axes.y)),
    );
    rsx! {
        {knob(c, Target::Cursor(a,i),send)}
        {knob(c, Target::Cursor(b,i),send)}
    }
}

const fn linear(value: f64, min: f64, max: f64, step: f64) -> Scale {
    Scale {
        value,
        min,
        max,
        coarse: step / 2.0,
        fine: step / 20.0,
        logarithmic: false,
    }
}
const fn logarithmic(value: f64, min: f64, max: f64) -> Scale {
    Scale {
        value,
        min,
        max,
        coarse: 2.0,
        fine: 1.05,
        logarithmic: true,
    }
}
fn unit(channel: &Value) -> &str {
    channel["unit"].as_str().unwrap_or("V")
}

#[allow(
    clippy::suboptimal_flops,
    reason = "Keep cursor coordinate rounding consistent with the graticule"
)]
fn cursor(c: &Controls, axis: Axis, i: usize) -> (String, String, Scale) {
    let s = &c.settings;
    let (key, limit) = axis.bounds();
    let div = number(&s["cursors"][key][i]);
    let (label, units, step, at) = match axis {
        Axis::Time => {
            let step = number(&s["secondsPerDiv"]);
            let pos = number(&s["positionDiv"]);
            (
                "Time",
                "s",
                step,
                [-limit, limit, div].map(|d| (d - pos) * step),
            )
        }
        Axis::X(ch) | Axis::Y(ch) => {
            let channel = &s["channels"][ch];
            let units = unit(channel);
            let label = if matches!(axis, Axis::X(_)) {
                "X"
            } else if c.xy.as_ref().is_some_and(|v| v.enabled) {
                "Y"
            } else if units == "V" {
                "Voltage"
            } else {
                "Level"
            };
            let step = number(&channel["voltsPerDiv"]);
            let offset = number(&channel["offsetVolts"]);
            (
                label,
                units,
                step,
                [-limit, limit, div].map(|d| d * step - offset),
            )
        }
    };
    let letter = if i == 0 { "A" } else { "B" };
    (
        format!("{label} {letter}"),
        units.into(),
        Scale {
            value: at[2],
            min: at[0],
            max: at[1],
            coarse: step / 5.0,
            fine: step / 50.0,
            logarithmic: false,
        },
    )
}

fn knob(c: &Controls, target: Target, send: Callback<ScopeControlsCommand>) -> Element {
    let settings = &c.settings;
    let channel = &settings["channels"][c.selected];
    let volts = number(&channel["voltsPerDiv"]);
    let seconds = number(&settings["secondsPerDiv"]);
    let units = unit(channel);
    let (label, unit, scale) = match target {
        Target::Vertical => (
            if units == "V" {
                "Volts/div".into()
            } else {
                format!("{units}/div")
            },
            units.into(),
            logarithmic(volts, 1e-30, 1e30),
        ),
        Target::Offset => (
            "Vertical offset".into(),
            units.into(),
            linear(number(&channel["offsetVolts"]), -1e30, 1e30, volts),
        ),
        Target::Horizontal => (
            "Time/div".into(),
            "s".into(),
            logarithmic(seconds, 1e-10, 100.0),
        ),
        Target::Position => (
            "Horizontal position".into(),
            "s".into(),
            linear(
                number(&settings["positionDiv"]) * seconds,
                -5.0 * seconds,
                5.0 * seconds,
                seconds,
            ),
        ),
        Target::Level => {
            let trigger = &settings["trigger"];
            let source = &settings["channels"][index(trigger)];
            (
                "Trigger level".into(),
                unit(source).into(),
                linear(
                    number(&trigger["levelVolts"]),
                    -1e30,
                    1e30,
                    number(&source["voltsPerDiv"]),
                ),
            )
        }
        Target::Cursor(axis, i) => cursor(c, axis, i),
    };
    let channel_key = if matches!(target, Target::Vertical | Target::Offset) {
        c.selected
    } else {
        0
    };
    let id = format!("{}-{}-{channel_key}", c.id, label.replace(' ', "-"));
    let view = Dial {
        id: id.clone(),
        label,
        unit,
        scale,
        linked: false,
        disabled: c.disabled,
    };
    rsx! {
        RotaryDial {
            key:"{id}",
            view,
            send:move |event:DialCommand|{
                if event.value.total_cmp(&scale.value).is_ne() {
                    send.call(ScopeControlsCommand::Dial{target,value:event.value});
                }
            },
        }
    }
}
