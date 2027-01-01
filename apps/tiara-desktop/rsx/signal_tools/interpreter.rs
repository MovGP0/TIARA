use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use std::fmt::Write as _;

#[derive(Clone, Deserialize, Serialize)]
pub struct Program {
    source: String,
    start: String,
    end: String,
    subdivisions: String,
}

impl Default for Program {
    fn default() -> Self {
        Self {
            source: "Function Signal(t);\nBegin\n  Signal := sin(2*pi*1000*t);\nEnd;".into(),
            start: "0".into(),
            end: "0.001".into(),
            subdivisions: "100".into(),
        }
    }
}

impl Program {
    pub fn from_values(values: &[String]) -> Self {
        match values {
            [source, end, subdivisions, ..] => Self {
                source: source.clone(),
                start: "0".into(),
                end: end.clone(),
                subdivisions: subdivisions.clone(),
            },
            _ => Self::default(),
        }
    }

    pub fn into_values(self) -> Vec<String> {
        vec![self.source, self.end, self.subdivisions]
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Editor {
    program: Program,
    busy: bool,
    sample_count: Option<usize>,
    symbols_loaded: bool,
    symbol_error: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
enum EditCommand {
    Source(String),
    Start(String),
    End(String),
    Subdivisions(String),
}

crate::instrument_view!(InterpreterSignalDialog, Editor, EditCommand, render);

fn render(view: &Editor, edit: Callback<EditCommand>) -> Element {
    let program = &view.program;
    rsx! {
        div { class: "signal-program",
            div {
                label { "Interpreter program"
                    textarea {
                        onmounted: move |event| async move { let _ = event.set_focus(true).await; },
                        spellcheck: false,
                        wrap: "off",
                        rows: 6,
                        value: "{program.source}",
                        oninput: move |event| edit.call(EditCommand::Source(event.value())),
                    }
                }
                div { class: "signal-fields",
                    label { "Start [s]"
                        input {
                            r#type: "number",
                            step: "any",
                            min: 0,
                            value: "{program.start}",
                            oninput: move |event| edit.call(EditCommand::Start(event.value())),
                        }
                    }
                    label { "End [s]"
                        input {
                            r#type: "number",
                            step: "any",
                            min: 0,
                            value: "{program.end}",
                            oninput: move |event| edit.call(EditCommand::End(event.value())),
                        }
                    }
                    label { "Subdivisions"
                        input {
                            r#type: "number",
                            min: 1,
                            max: 1000,
                            value: "{program.subdivisions}",
                            oninput: move |event| edit.call(EditCommand::Subdivisions(event.value())),
                        }
                    }
                }
                p { "Preview before DC bias"
                    if let Some(count) = view.sample_count { " · {count} samples" }
                }
                div {
                    class: "signal-preview",
                    "aria-busy": view.busy,
                    if view.sample_count.is_some() {
                        div { "data-rsx-slot": "preview" }
                    } else {
                        p { if view.busy { "Sampling…" } else { "Select Test to preview Signal(t)." } }
                    }
                }
            }
            aside { "aria-label": "Insert a symbol",
                if !view.symbol_error.is_empty() {
                    p { role: "alert", "{view.symbol_error}" }
                } else if view.symbols_loaded {
                    div { "data-rsx-slot": "symbols" }
                } else {
                    p { "Loading symbols…" }
                }
            }
        }
        p { "Start at 0 s to save the editable Signal(t) program. Use samples as PWL saves a fixed table for the tested interval." }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Actions {
    program: Program,
    busy: bool,
    existing_pwl: bool,
    samples: Option<Vec<[f64; 2]>>,
}

#[derive(Serialize)]
enum SignalCommand {
    Error(&'static str),
    Test {
        start: f64,
        end: f64,
        subdivisions: f64,
    },
    Confirm(String),
    Accept(String),
}

impl Program {
    fn test(&self) -> SignalCommand {
        let start = self.start.trim().parse::<f64>().unwrap_or(f64::NAN);
        let end = self.end.trim().parse::<f64>().unwrap_or(f64::NAN);
        if !(start >= 0. && start < end && end.is_finite()) {
            return SignalCommand::Error(
                "Enter a nonnegative start time and a later end time in seconds.",
            );
        }
        let subdivisions = self.subdivisions.trim().parse::<f64>().unwrap_or(f64::NAN);
        if !(1.0..=1000.).contains(&subdivisions) || subdivisions.fract() != 0. {
            return SignalCommand::Error("Enter a whole number of subdivisions from 1 to 1000.");
        }
        SignalCommand::Test {
            start,
            end,
            subdivisions,
        }
    }
}

// Preserve the browser's exponent notation for very small samples.
fn number(value: f64) -> String {
    js_sys::Number::from(value)
        .to_string_with_radix(10)
        .map_or_else(|_| value.to_string(), String::from)
}

impl Actions {
    fn pwl(&self) -> Option<SignalCommand> {
        let mut text = String::new();
        for &[time, level] in self.samples.as_ref()? {
            let _ = writeln!(text, "{} {}", number(time), number(level));
        }
        Some(if self.existing_pwl {
            SignalCommand::Confirm(text)
        } else {
            SignalCommand::Accept(text)
        })
    }
}

crate::instrument_view!(InterpreterSignalActions, Actions, SignalCommand, actions);

fn actions(view: &Actions, send: Callback<SignalCommand>) -> Element {
    let current = use_context::<Signal<Actions>>();
    rsx! {
        button {
            r#type: "button",
            disabled: view.busy,
            onclick: move |_| {
                let command = current.peek().program.test();
                send.call(command);
            },
            "Test"
        }
        button {
            r#type: "button",
            disabled: view.busy || view.samples.is_none(),
            onclick: move |_| {
                let command = current.peek().pwl();
                if let Some(command) = command { send.call(command); }
            },
            "Use samples as PWL"
        }
    }
}
