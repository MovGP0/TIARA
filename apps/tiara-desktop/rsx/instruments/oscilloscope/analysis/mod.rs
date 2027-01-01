//! Scope analysis editors. Drafts are local to the mounted numeric control.
#![allow(
    clippy::enum_variant_names,
    reason = "Explicit Command suffixes identify messages across the bridge"
)]
use super::fields::list;
use crate::instruments::{
    controls::{input_element, slot},
    units,
};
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
#[derive(Deserialize, Clone, Copy, Default)]
#[serde(default)]
struct Limits {
    above: Option<f64>,
    below: Option<f64>,
    min: Option<f64>,
    max: Option<f64>,
    integer: bool,
}
impl Limits {
    fn accepts(self, value: f64) -> bool {
        self.above.is_none_or(|bound| value > bound)
            && self.below.is_none_or(|bound| value < bound)
            && self.min.is_none_or(|bound| value >= bound)
            && self.max.is_none_or(|bound| value <= bound)
            && (!self.integer || value.fract() == 0.)
    }
}
#[derive(Deserialize)]
struct Entry {
    label: String,
    value: f64,
    unit: String,
    #[serde(default)]
    limits: Limits,
}
#[derive(Serialize)]
#[serde(tag = "type")]
enum Command {
    ToolCommand { tool: String },
    SourceCommand { source: usize },
    ValueCommand { value: f64 },
}
crate::instrument_view!(ScopeAnalysis, Analysis, Command, analysis);
crate::instrument_view!(AnalysisSource, Source, Command, source);
crate::instrument_view!(AnalysisEntry, Entry, Command, entry);

fn analysis(view: &Analysis, send: Callback<Command>) -> Element {
    rsx! {
        section {
            class: "scope-analysis",
            aria_label: "Waveform analysis",
            {list("Analysis tool", &view.tool, &view.tools, move |tool| send.call(Command::ToolCommand { tool }))}
            {slot("panel")}
        }
    }
}
fn source(view: &Source, send: Callback<Command>) -> Element {
    rsx! {
        label {
            "{view.label}"
            select {
                value: "{view.value}",
                onchange: move |e| if let Ok(source) = e.value().parse() {
                    send.call(Command::SourceCommand { source });
                },
                for (i,(name,disabled)) in view.options.iter().enumerate() {
                    option {
                        value: "{i}",
                        disabled: *disabled,
                        selected: i == view.value,
                        "{name}"
                    }
                }
            }
        }
    }
}

fn entry(view: &Entry, send: Callback<Command>) -> Element {
    let mut draft = use_signal(|| None::<String>);
    let mut invalid = use_signal(|| false);
    let mut pending = use_signal(|| None::<f64>);
    let original = view.value;
    let limits = view.limits;
    let percent = view.unit == "%";
    let suffix = if percent {
        String::new()
    } else {
        view.unit.clone()
    };
    let value = draft
        .read()
        .clone()
        .unwrap_or_else(|| units::editable(original, &suffix));
    let commit = use_callback(move |()| {
        let Some(input) = draft.peek().clone() else {
            return;
        };
        let Some(value) = units::parse(&input, &suffix).filter(|v| limits.accepts(*v)) else {
            invalid.set(true);
            return;
        };
        invalid.set(false);
        if (value - original).abs() > 0. {
            if pending
                .peek()
                .is_none_or(|previous| (previous - value).abs() > 0.)
            {
                pending.set(Some(value));
                send.call(Command::ValueCommand { value });
            }
        } else {
            draft.set(None);
            pending.set(None);
        }
    });
    use_effect(use_reactive!(|(original)| {
        if pending.read().is_some_and(|v| (v - original).abs() <= 0.) {
            pending.set(None);
            draft.set(None);
        }
    }));
    rsx! {
        label {
            "{view.label}"
            if percent { " (%)" }
            input {
                value,
                aria_invalid: "{invalid}",
                onfocus: move |e| if let Some(input) = input_element(&e) { input.select(); },
                oninput: move |e| {
                    draft.set(Some(e.value()));
                    pending.set(None);
                    invalid.set(false);
                },
                onblur: move |_| commit.call(()),
                onkeydown: move |e| {
                    match e.key() {
                        Key::Escape => {
                            draft.set(None);
                            pending.set(None);
                            invalid.set(false);
                        },
                        Key::Enter => commit.call(()),
                        _ => return,
                    }
                    e.prevent_default();
                    e.stop_propagation();
                }
            }
            if invalid() { small { role: "alert", "Invalid value. Esc restores it." } }
        }
    }
}
mod checks;
mod measurements;
mod monitor;
mod search;
