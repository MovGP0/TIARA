use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(InterpreterSymbols, Snapshot, SymbolCommand, render);

#[derive(Deserialize)]
struct Snapshot {
    symbols: Vec<Symbol>,
    #[serde(default)]
    disabled: bool,
}

#[derive(Deserialize)]
struct Symbol {
    name: String,
    origin: String,
    value: Option<f64>,
    parameter: Option<String>,
    error: Option<String>,
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum SymbolCommand {
    InsertCommand { index: usize },
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Group {
    Variable,
    Function,
    Unavailable,
}

impl Symbol {
    fn group(&self) -> Group {
        if self.error.as_deref().is_some_and(|s| !s.is_empty()) {
            Group::Unavailable
        } else if self.parameter.as_deref().is_some_and(|s| !s.is_empty()) {
            Group::Function
        } else {
            Group::Variable
        }
    }

    fn button(&self, index: usize, disabled: bool, send: Callback<SymbolCommand>) -> Element {
        let label = self
            .parameter
            .as_deref()
            .filter(|value| !value.is_empty())
            .map_or_else(
                || self.name.clone(),
                |parameter| format!("{}({parameter})", self.name),
            );
        let value = self.value.map(|number| {
            if number == 0.0 {
                "0".to_owned()
            } else if (1e-6..1e21).contains(&number.abs()) {
                number.to_string()
            } else if number.abs() >= 1e21 {
                format!("{number:e}").replace('e', "e+")
            } else {
                format!("{number:e}")
            }
        });
        let description = [
            Some(self.origin.as_str()),
            value.as_deref(),
            self.error.as_deref(),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ");
        rsx! {
            button {
                r#type: "button",
                aria_label: "Insert {label}",
                "aria-description": description,
                disabled: disabled || self.group() == Group::Unavailable,
                onclick: move |_| send.call(SymbolCommand::InsertCommand { index }),
                code { "{label}" }
                if let Some(text) = value {
                    span { "{text}" }
                }
                small { "{self.origin}" }
                if let Some(error) = self.error.as_deref().filter(|s| !s.is_empty()) {
                    small {
                        class: "symbol-error",
                        "{error}"
                    }
                }
            }
        }
    }
}

fn render(snapshot: &Snapshot, send: Callback<SymbolCommand>) -> Element {
    rsx! {
        div {
            class: "interpreter-symbols",
            for (group, title) in [
                (Group::Variable, "Circuit variables"),
                (Group::Function, "External Functions"),
                (Group::Unavailable, "Unavailable"),
            ] {
                if snapshot.symbols.iter().any(|entry| entry.group() == group) {
                    section {
                        aria_label: title,
                        h4 { "{title}" }
                        for (index, symbol) in snapshot.symbols.iter().enumerate().filter(|(_, s)| s.group() == group) {
                            {symbol.button(index, snapshot.disabled, send)}
                        }
                    }
                }
            }
            if snapshot.symbols.is_empty() {
                p { "No symbols in the active circuit. Label a component or run an analysis to add symbols." }
            }
        }
    }
}
