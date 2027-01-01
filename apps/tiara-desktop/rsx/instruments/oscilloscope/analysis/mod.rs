//! Scope analysis editors. The session owns accumulators and SI quantity parsing.
#![allow(
    clippy::enum_variant_names,
    reason = "Explicit Command suffixes identify messages across the bridge"
)]
use super::fields::list;
use crate::instruments::controls::{input_element, slot};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct Analysis {
    tools: Vec<String>,
    tool: String,
}
#[derive(Deserialize)]
struct Source {
    label: String,
    value: usize,
    options: Vec<(String, bool)>,
}
#[derive(Deserialize)]
struct Entry {
    label: String,
    value: String,
    invalid: bool,
}
#[derive(Serialize)]
#[serde(tag = "type")]
enum Command {
    ToolCommand { tool: String },
    SourceCommand { source: usize },
    EditCommand { value: String },
    CommitCommand,
    CancelCommand,
}
crate::instrument_view!(ScopeAnalysis, Analysis, Command, analysis);
crate::instrument_view!(AnalysisSource, Source, Command, source);
crate::instrument_view!(AnalysisEntry, Entry, Command, entry);

fn analysis(view: &Analysis, send: Callback<Command>) -> Element {
    rsx! {
        section {class:"scope-analysis",aria_label:"Waveform analysis",
            {list("Analysis tool",&view.tool,&view.tools,move|tool|send.call(Command::ToolCommand{tool}))}
            {slot("panel")}
        }
    }
}
fn source(view: &Source, send: Callback<Command>) -> Element {
    rsx! {
        label {"{view.label}"
            select {value:"{view.value}",
                onchange:move|e|if let Ok(source)=e.value().parse(){send.call(Command::SourceCommand{source})},
                for (i,(name,disabled)) in view.options.iter().enumerate(){
                    option {value:"{i}",disabled:*disabled,selected:i==view.value,"{name}"}
                }
            }
        }
    }
}
fn entry(view: &Entry, send: Callback<Command>) -> Element {
    rsx! {
        label {"{view.label}"
            input {value:"{view.value}",aria_invalid:"{view.invalid}",
                onfocus:move|e|if let Some(input)=input_element(&e){input.select();},
                oninput:move|e|send.call(Command::EditCommand{value:e.value()}),
                onblur:move |_|send.call(Command::CommitCommand),
                onkeydown:move |e|{
                    let command=match e.key(){Key::Escape=>Command::CancelCommand,Key::Enter=>Command::CommitCommand,_=>return};
                    e.prevent_default();
                    e.stop_propagation();
                    send.call(command);
                }
            }
            if view.invalid {small {role:"alert","Invalid value. Esc restores it."}}
        }
    }
}
mod checks;
mod measurements;
mod monitor;
mod search;
