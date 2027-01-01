//! Single owner for the source, symbol and pin mapping steps.
mod validation;

use super::{Command, Shape, Shapes, Snapshot, Source};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum WizardEvent {
    Start,
    Edit {
        command: Command,
    },
    Back,
    Submit,
    Source {
        source: Option<Source>,
    },
    Failed {
        message: String,
    },
    Saved,
    Symbols {
        generation: u32,
        list: Vec<Shape>,
        error: String,
    },
    Preview {
        key: String,
        error: String,
    },
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum SourceQuery<'a> {
    Web { url: &'a str },
    File,
    Current,
    Member { token: &'a str, index: usize },
}

#[derive(Serialize)]
struct SymbolQuery<'a> {
    token: &'a str,
    choice: isize,
    generation: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WizardResponse<'a> {
    view: &'a Snapshot,
    error: &'a str,
    excerpt: &'a str,
    label: &'static str,
    disabled: bool,
    preview_key: Option<&'a str>,
    source: Option<SourceQuery<'a>>,
    symbols: Option<SymbolQuery<'a>>,
    finish: Option<&'a str>,
}

#[derive(Default)]
enum Operation {
    #[default]
    Idle,
    Web,
    File,
    Current,
    Member(usize),
    Finish,
}

#[wasm_bindgen]
pub struct MacroWizardSession {
    view: Snapshot,
    operation: Operation,
    error: String,
    excerpt: String,
    generation: u32,
    preview_key: Option<String>,
    completed: Option<String>,
}

#[wasm_bindgen]
impl MacroWizardSession {
    #[wasm_bindgen(constructor)]
    pub fn new(id: String) -> Self {
        Self {
            view: Snapshot {
                id,
                choice: -1,
                ..Snapshot::default()
            },
            operation: Operation::Idle,
            generation: 0,
            excerpt: String::new(),
            error: String::new(),
            preview_key: None,
            completed: None,
        }
    }

    pub fn dispatch(&mut self, input: &str) -> Result<String, JsError> {
        let start = self.update(serde_json::from_str(input)?);
        self.refresh();
        Ok(serde_json::to_string(&self.response(start))?)
    }
}

impl MacroWizardSession {
    fn select(&mut self, index: Option<usize>) {
        self.generation = self.generation.wrapping_add(1);
        self.completed = None;
        let view = &mut self.view;
        view.choice = index.and_then(|i| isize::try_from(i).ok()).unwrap_or(-1);
        view.name = view
            .entry()
            .map_or_else(String::new, |entry| entry.name.clone());
        view.selected = None;
        view.shapes = None;
        view.search.clear();
        view.preview = false;
        view.preview_error.clear();
        view.page = 0;
        if let Command::Shape { pins, .. } = view.choose(None) {
            view.pins = pins;
        }
        self.excerpt = view.excerpt();
    }

    fn source(&mut self, mut next: Source) {
        let view = &mut self.view;
        view.step = 0;
        view.web = false;
        view.address.clear();
        view.embedded = next.schematic || next.must_embed;
        view.hdl = if next.vhdl_inputs.is_some() {
            Some("vhdl".into())
        } else {
            next.verilog_inputs.as_ref().map(|_| "verilog".into())
        };
        view.inputs = next
            .vhdl_inputs
            .take()
            .or_else(|| next.verilog_inputs.take());
        let index = (next.choices.len() == 1).then_some(0);
        view.source = Some(next);
        self.select(index);
    }

    fn fail(&mut self, message: String) {
        match self.operation {
            Operation::Member(_) => {
                // A failed ZIP switch must invalidate the previous model.
                if let Some(source) = self.view.source.as_mut() {
                    source.member = None;
                    source.choices.clear();
                    source.text.clear();
                }
                self.select(None);
            }
            Operation::File if !self.view.source.as_ref().is_some_and(|s| s.current) => {
                self.view.source = None;
                self.view.inputs = None;
                self.view.hdl = None;
                self.select(None);
            }
            _ => {}
        }
        self.operation = Operation::Idle;
        self.error = message;
    }

    fn update(&mut self, event: WizardEvent) -> bool {
        let idle = matches!(self.operation, Operation::Idle);
        match event {
            WizardEvent::Edit { command } if idle => self.edit(command),
            WizardEvent::Back if idle => {
                self.error.clear();
                self.view.step = self.view.step.saturating_sub(1);
            }
            WizardEvent::Submit if idle && self.view.ready() => {
                self.error.clear();
                if self.view.web {
                    self.operation = Operation::Web;
                } else if self.view.step == 2 {
                    self.operation = Operation::Finish;
                } else {
                    self.view.step += 1;
                }
            }
            WizardEvent::Source { source } => {
                self.operation = Operation::Idle;
                if let Some(source) = source {
                    self.source(source);
                }
            }
            WizardEvent::Failed { message } => self.fail(message),
            WizardEvent::Saved => self.operation = Operation::Idle,
            WizardEvent::Symbols {
                generation,
                mut list,
                error,
            } if generation == self.generation => {
                let count = self.view.terminals().len();
                list.retain(|shape| shape.pins.len() == count);
                self.view.shapes = Some(Shapes {
                    list: Some(list),
                    error,
                });
            }
            WizardEvent::Preview { key, error } if self.preview_key.as_ref() == Some(&key) => {
                self.completed = Some(key);
                self.view.preview = error.is_empty();
                self.view.preview_error = error;
            }
            _ => {}
        }
        idle && !matches!(self.operation, Operation::Idle)
    }

    fn edit(&mut self, command: Command) {
        let view = &mut self.view;
        match command {
            Command::File => self.operation = Operation::File,
            Command::Current => self.operation = Operation::Current,
            Command::Member { index } if view.source.is_some() => {
                self.operation = Operation::Member(index);
            }
            Command::Member { .. } => return,
            Command::Choice { index } => return self.select(Some(index)),
            Command::Web => {
                view.web = !view.web;
                view.address.clear();
            }
            Command::Address { value } => view.address = value,
            Command::Name { value } => view.name = value,
            Command::Embed => view.embedded = !view.embedded,
            Command::Retry => view.shapes = None,
            Command::Search { value } => view.search = value,
            Command::Shape { index, pins } => {
                view.selected = index;
                view.pins = pins;
                view.page = 0;
            }
            Command::Page { index } => view.page = index,
            Command::Pins { pins, page } => {
                view.pins = pins;
                view.page = page;
            }
        }
        self.error.clear();
    }

    fn refresh(&mut self) {
        self.view.busy = !matches!(self.operation, Operation::Idle);
        self.preview_key = self.view.validate();
        self.view.valid = self.preview_key.is_some();
        self.view.stale = self.view.valid && self.preview_key != self.completed;
    }

    fn response(&mut self, start: bool) -> WizardResponse<'_> {
        let view = &mut self.view;
        let symbols = if view.step != 0 && view.entry().is_some() && view.shapes.is_none() {
            view.shapes = Some(Shapes {
                list: None,
                error: String::new(),
            });
            view.source.as_ref().map(|source| SymbolQuery {
                token: &source.token,
                choice: view.choice,
                generation: self.generation,
            })
        } else {
            None
        };
        let source = if start {
            match self.operation {
                Operation::Web => Some(SourceQuery::Web {
                    url: view.address.trim(),
                }),
                Operation::Current => Some(SourceQuery::Current),
                Operation::File => Some(SourceQuery::File),
                Operation::Member(index) => view.source.as_ref().map(|s| SourceQuery::Member {
                    token: &s.token,
                    index,
                }),
                _ => None,
            }
        } else {
            None
        };
        let finish = if start && matches!(self.operation, Operation::Finish) {
            self.preview_key.as_deref()
        } else {
            None
        };
        WizardResponse {
            view,
            error: &self.error,
            excerpt: &self.excerpt,
            label: if view.web {
                "Download…"
            } else if view.step == 2 {
                "Save and place…"
            } else {
                "Next"
            },
            disabled: !view.ready(),
            preview_key: if view.stale {
                self.preview_key.as_deref()
            } else {
                None
            },
            source,
            symbols,
            finish,
        }
    }
}
