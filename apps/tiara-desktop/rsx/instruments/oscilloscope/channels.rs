use crate::instruments::controls::{key, slot};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(ScopeControls, Controls, Command, render);

#[derive(Deserialize)]
struct Controls {
    disabled: bool,
    selected: usize,
    enabled: bool,
    cursors: Option<usize>,
    xy: Option<[usize; 2]>,
    edge: Option<Edge>,
}
#[derive(Deserialize)]
struct Edge {
    source: usize,
    slope: String,
    auto: bool,
}

#[derive(Clone, Serialize)]
#[serde(tag = "type")]
#[allow(
    clippy::enum_variant_names,
    reason = "Explicit message suffixes across the bridge"
)]
enum Command {
    ToggleChannelCommand,
    ToggleCursorsCommand,
    CursorSourceCommand { source: usize },
    TriggerSourceCommand { source: usize },
    SlopeCommand { slope: String },
    SweepCommand { auto: bool },
}

fn source(label: &str, current: usize, send: Callback<Command>, cursor: bool) -> Element {
    rsx! {
        label { "{label}"
            select { value:"{current}", onchange:move |event| {
                if let Ok(source)=event.value().parse() {
                    send.call(if cursor {Command::CursorSourceCommand{source}} else {Command::TriggerSourceCommand{source}});
                }
            },
                for i in 0..4 {
                    option { value:"{i}",selected:i==current,"CH{i+1}" }
                }
            }
        }
    }
}

fn render(c: &Controls, send: Callback<Command>) -> Element {
    let channel = c.selected + 1;
    rsx! {
        fieldset { disabled:c.disabled,
            div {class:"scope-row",
                span {class:"vi-trace","data-channel":"ch{channel}","CH{channel} · Vertical"}
                button { class:"vi-key",r#type:"button",aria_pressed:"{c.enabled}", "data-channel":"ch{channel}",
                    onclick:move |_|send.call(Command::ToggleChannelCommand),
                    span { class:"vi-lamp",aria_hidden:"true" }
                    if c.enabled {"Enabled"} else {"Off"}
                }
                {key("Cursors",Some(c.cursors.is_some()),false,send,Command::ToggleCursorsCommand)}
            }
            if let Some(i)=c.cursors {
                if let Some([x,y])=c.xy {small {"X CH{x+1} · Y CH{y+1}"}}
                else { {source("Cursor source",i,send,true)} }
                div { class:"scope-bank",{slot("cursorA")} }
                div { class:"scope-bank",{slot("cursorB")} }
            } else {
                div { class:"scope-bank",{slot("vertical")} }
                div { class:"scope-bank",{slot("horizontal")} }
                if let Some(edge)=&c.edge {
                    div { class:"scope-edge",
                        {source("Trigger source",edge.source,send,false)}
                        label { "Slope"
                            select { value:"{edge.slope}",onchange:move |e| send.call(Command::SlopeCommand{slope:e.value()}),
                                for (value,label) in [("rising","Rising"),("falling","Falling"),("either","Either")] {
                                    option { value,selected:value==edge.slope,"{label}" }
                                }
                            }
                        }
                        label { "Trigger"
                            select { value:if edge.auto {"auto"} else {"normal"},
                                onchange:move |e|send.call(Command::SweepCommand{auto:e.value()=="auto"}),
                                option { value:"auto",selected:edge.auto,"Auto" }
                                option { value:"normal",selected:!edge.auto,"Normal" }
                            }
                        }
                    }
                    {slot("level")}
                }
            }
        }
    }
}
