//! One native layout or validation at a time. A late reply cannot authorize
//! printing a newer drawing. Close waits for the outstanding layout to finish.
use super::measurement::{Bounds, Document, Measurement, Readiness};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;
use web_sys::Element;

#[derive(Deserialize)]
struct Layout {
    revision: String,
    left: f64,
    top: f64,
    scale: f64,
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
enum PreviewEvent {
    Invalidate,
    Bounds { id: i64, bounds: Bounds },
    Measure { version: u32 },
    Layout { layout: Layout },
    Print,
    Validated,
    Printed,
    AfterPrint,
    Close,
    Closed,
    Failed { reason: String },
}

#[derive(Serialize)]
#[serde(tag = "action", rename_all = "camelCase")]
enum NativeCommand {
    Layout { measured: Vec<Measurement> },
    Validate { revision: String },
    Print,
    Close,
    Dismiss,
}

#[derive(Serialize)]
struct PreviewResponse<'a> {
    version: u32,
    ready: bool,
    busy: bool,
    automatic: bool,
    error: &'a str,
    status: &'a str,
    transform: Option<String>,
    command: Option<NativeCommand>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Operation {
    Idle,
    Layout(u32),
    Drain,
    Validate(u32),
    Printing,
    Closing,
    Closed,
}

#[derive(PartialEq, Eq)]
enum Mode {
    Manual,
    Automatic,
    Started,
    WaitingForPrinter,
    Finished,
}

#[wasm_bindgen]
pub struct PrintPreviewSession {
    document: Document,
    version: u32,
    layout: Option<Layout>,
    ready: bool,
    error: String,
    status: &'static str,
    operation: Operation,
    mode: Mode,
}

#[wasm_bindgen]
impl PrintPreviewSession {
    #[wasm_bindgen(constructor)]
    pub fn new(document: &str, automatic: bool) -> Result<Self, JsError> {
        Ok(Self {
            document: serde_json::from_str(document)?,
            version: 0,
            layout: None,
            ready: false,
            error: String::new(),
            status: "",
            operation: Operation::Idle,
            mode: if automatic {
                Mode::Automatic
            } else {
                Mode::Manual
            },
        })
    }

    #[allow(
        clippy::needless_pass_by_value,
        reason = "wasm-bindgen requires owned handles for nullable DOM parameters"
    )]
    pub fn dispatch(&mut self, event: &str, paper: Option<Element>) -> Result<String, JsValue> {
        let event: PreviewEvent = serde_json::from_str(event).map_err(JsError::from)?;
        let command = self.apply(event, paper.as_ref())?;
        let view = PreviewResponse {
            version: self.version,
            ready: self.ready,
            busy: !matches!(self.operation, Operation::Idle | Operation::Layout(_)),
            automatic: self.ready && self.mode == Mode::Automatic,
            error: &self.error,
            status: self.status,
            transform: self.layout.as_ref().map(|layout| {
                format!(
                    "translate({} {}) scale({})",
                    layout.left, layout.top, layout.scale
                )
            }),
            command,
        };
        Ok(serde_json::to_string(&view).map_err(JsError::from)?)
    }
}

impl PrintPreviewSession {
    const fn invalidate(&mut self) {
        self.ready = false;
        self.version = self.version.wrapping_add(1);
    }

    fn measure(&mut self, svg: &Element) -> Result<Option<NativeCommand>, JsValue> {
        match self.document.readiness(svg)? {
            Readiness::Error(message) => self.error = message,
            Readiness::Waiting => {}
            Readiness::Ready => {
                self.error.clear();
                let measured = self.document.measure(svg)?;
                self.operation = Operation::Layout(self.version);
                return Ok(Some(NativeCommand::Layout { measured }));
            }
        }
        Ok(None)
    }

    fn validate(&mut self) -> Option<NativeCommand> {
        let layout = self.layout.as_ref()?;
        self.error.clear();
        self.status = "";
        self.operation = Operation::Validate(self.version);
        if self.mode == Mode::Automatic {
            self.mode = Mode::Started;
        }
        Some(NativeCommand::Validate {
            revision: layout.revision.clone(),
        })
    }

    fn print(
        &mut self,
        version: u32,
        paper: Option<&Element>,
    ) -> Result<Option<NativeCommand>, JsValue> {
        let readiness = paper.map(|svg| self.document.readiness(svg)).transpose()?;
        match readiness {
            Some(Readiness::Error(message)) => self.error = format!("Error: {message}"),
            Some(Readiness::Waiting) | None => {
                self.error =
                    "Error: Schematic pictures are still loading. Wait for the current preview."
                        .into();
            }
            Some(Readiness::Ready) if version != self.version => {
                self.error =
                    "Error: The print layout changed. Wait for the current preview.".into();
            }
            Some(Readiness::Ready) => {
                if self.mode == Mode::Started {
                    self.mode = Mode::WaitingForPrinter;
                }
                self.operation = Operation::Printing;
                return Ok(Some(NativeCommand::Print));
            }
        }
        self.operation = Operation::Idle;
        if version != self.version {
            self.invalidate();
        }
        Ok(None)
    }

    const fn close(&mut self) -> NativeCommand {
        self.operation = Operation::Closing;
        NativeCommand::Close
    }

    fn apply(
        &mut self,
        event: PreviewEvent,
        paper: Option<&Element>,
    ) -> Result<Option<NativeCommand>, JsValue> {
        use self::PreviewEvent as Event;
        use Operation as Op;
        match (self.operation, event) {
            (Op::Closing, Event::Closed) => {
                self.operation = Op::Closed;
                return Ok(Some(NativeCommand::Dismiss));
            }
            (Op::Drain, Event::Layout { .. } | Event::Failed { .. }) | (Op::Idle, Event::Close) => {
                return Ok(Some(self.close()));
            }
            (Op::Layout(_), Event::Close) => self.operation = Op::Drain,
            (Op::Drain | Op::Closed, _) => return Ok(None),
            (Op::Layout(version) | Op::Validate(version), Event::Failed { .. })
                if version != self.version =>
            {
                self.operation = Op::Idle;
                self.invalidate();
            }
            (_, Event::Failed { reason }) => {
                self.operation = Op::Idle;
                self.error = reason;
                if self.mode != Mode::Manual && self.mode != Mode::Automatic {
                    self.mode = Mode::Started;
                }
            }
            (Op::Closing, _) => return Ok(None),
            (_, Event::Invalidate) => self.invalidate(),
            (_, Event::Bounds { id, bounds }) => {
                self.document.set_part(id, bounds);
                self.invalidate();
            }
            (Op::Idle, Event::Measure { version }) if version == self.version => {
                if let Some(svg) = paper {
                    return self.measure(svg);
                }
            }
            (Op::Layout(version), Event::Layout { layout }) => {
                self.operation = Op::Idle;
                if version == self.version {
                    self.layout = Some(layout);
                    self.ready = true;
                } else {
                    self.invalidate();
                }
            }
            (Op::Idle, Event::Print) if self.ready => return Ok(self.validate()),
            (Op::Validate(version), Event::Validated) => return self.print(version, paper),
            (Op::Printing, Event::Printed) => {
                self.operation = Op::Idle;
                self.status = "Print dialog requested.";
                if self.mode == Mode::Finished {
                    return Ok(Some(self.close()));
                }
                if !self.ready {
                    self.invalidate();
                }
            }
            (_, Event::AfterPrint) if self.mode == Mode::WaitingForPrinter => {
                self.mode = Mode::Finished;
                if self.operation == Op::Idle {
                    return Ok(Some(self.close()));
                }
                if matches!(self.operation, Op::Layout(_)) {
                    self.operation = Op::Drain;
                }
            }
            _ => {}
        }
        Ok(None)
    }
}
