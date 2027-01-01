//! Standalone equation document. Browser callbacks supply clipboard, file and
//! formatting services. Keep the draft and checkpoint in UTF-16 for DOM ranges.
mod frame;
mod menu;
mod shortcuts;

use super::{Mode, Operation};
pub(super) use frame::heading;
use js_sys::{Function, JsString};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Replacement {
    New,
    Open,
}

#[derive(Serialize)]
struct EditorResponse {
    mode: Mode,
    operation: Option<Operation>,
    error: String,
    settings: bool,
    replacement: Option<Replacement>,
}

#[derive(Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
enum EditorEvent {
    Mode(Mode),
    Edited,
    Error(String),
    Settings(bool),
    ResetReplacement,
    Finished,
}

struct Generated {
    body: JsString,
    user_text: JsString,
}

#[wasm_bindgen]
pub struct EquationSession {
    view: EditorResponse,
    checkpoint: JsString,
    generated: Option<Generated>,
    displayed_result: JsValue,
    keep: bool,
    cursor: u32,
}

fn joined(prefix: &JsString, expression: &JsString, line: bool) -> JsString {
    if line && prefix.length() > 0 && prefix.slice(prefix.length() - 1, prefix.length()) != "\n" {
        prefix.concat(&JsValue::from_str("\n")).concat(expression)
    } else {
        prefix.concat(expression)
    }
}

fn prepare(validate: &Function, body: &JsString) -> Result<JsString, JsValue> {
    validate
        .call1(&JsValue::UNDEFINED, body)?
        .dyn_into::<JsString>()
}

#[wasm_bindgen]
impl EquationSession {
    #[wasm_bindgen(constructor)]
    #[allow(
        clippy::missing_const_for_fn,
        reason = "wasm-bindgen cannot export const functions"
    )]
    pub fn new(source: JsString) -> Self {
        Self {
            view: EditorResponse {
                mode: Mode::Edit,
                operation: None,
                error: String::new(),
                settings: false,
                replacement: None,
            },
            checkpoint: source,
            generated: None,
            displayed_result: JsValue::UNDEFINED,
            keep: false,
            cursor: 0,
        }
    }

    pub fn snapshot(&self) -> Result<String, JsError> {
        Ok(serde_json::to_string(&self.view)?)
    }

    pub fn dispatch(&mut self, message: &str) -> Result<(), JsError> {
        match serde_json::from_str(message)? {
            EditorEvent::Mode(mode) => self.view.mode = mode,
            EditorEvent::Edited => {
                self.view.mode = Mode::Edit;
                self.view.error.clear();
            }
            EditorEvent::Error(message) => self.view.error = message,
            EditorEvent::Settings(open) => self.view.settings = open,
            EditorEvent::ResetReplacement => self.view.replacement = None,
            EditorEvent::Finished => self.view.operation = None,
        }
        Ok(())
    }

    pub fn begin(&mut self, operation: &str) -> Result<bool, JsError> {
        if self.view.operation.is_some() {
            return Ok(false);
        }
        self.view.operation = Some(serde_json::from_str(operation)?);
        self.view.error.clear();
        Ok(true)
    }

    pub fn request(&mut self, action: &str, source: &JsString) -> Result<bool, JsError> {
        if self.view.operation.is_some() || self.view.replacement.is_some() {
            return Ok(false);
        }
        if *source == self.checkpoint {
            return Ok(true);
        }
        self.view.replacement = Some(serde_json::from_str(action)?);
        Ok(false)
    }

    pub fn replace_document(&mut self, source: JsString, preview: bool) {
        self.checkpoint = source;
        self.generated = None;
        self.view.error.clear();
        self.view.mode = if preview { Mode::View } else { Mode::Edit };
    }

    pub fn saved(&mut self, source: JsString) {
        self.checkpoint = source;
    }

    #[allow(
        clippy::missing_const_for_fn,
        reason = "wasm-bindgen cannot export const functions"
    )]
    pub fn keep_results(&mut self, value: bool) {
        self.keep = value;
    }

    pub fn accept_result(&mut self, result: JsValue) -> bool {
        if self.view.operation.is_some()
            || self.view.replacement.is_some()
            || self.view.settings
            || self.displayed_result == result
        {
            return false;
        }
        self.displayed_result = result;
        true
    }

    /// Retain the manually typed prefix across consecutive generated results.
    pub fn generated_result(
        &mut self,
        source: &JsString,
        expression: &JsString,
        validate: &Function,
    ) -> Result<JsString, JsValue> {
        let user_text = if *source == self.checkpoint {
            JsString::from("")
        } else if let Some(previous) = &self.generated
            && previous.body == *source
        {
            previous.user_text.clone()
        } else {
            source.clone()
        };
        let prefix = if self.keep { source } else { &user_text };
        let body = prepare(validate, &joined(prefix, expression, true))?;
        self.cursor = body.length();
        self.generated = Some(Generated {
            body: body.clone(),
            user_text,
        });
        Ok(body)
    }

    pub fn insert_result(
        &mut self,
        source: &JsString,
        expression: &JsString,
        start: u32,
        end: u32,
        validate: &Function,
    ) -> Result<JsString, JsValue> {
        let preview = self.view.mode == Mode::View;
        let (start, end) = if preview {
            (source.length(), source.length())
        } else {
            (start, end)
        };
        let left = joined(&source.slice(0, start), expression, preview);
        let body = prepare(validate, &left.concat(&source.slice(end, source.length())))?;
        self.cursor = left.length();
        Ok(body)
    }

    #[allow(
        clippy::missing_const_for_fn,
        reason = "wasm-bindgen cannot export const getters"
    )]
    pub fn cursor(&self) -> u32 {
        self.cursor
    }
}
