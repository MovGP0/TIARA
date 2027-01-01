//! Netlist draft and acknowledgement policy. Keep editor snapshots immutable,
//! and retain the original JS handles for transfer ownership and UTF-16 drafts.
mod command;
mod dialog;
mod reply;
mod tables;

use js_sys::{Object, Reflect};
use wasm_bindgen::prelude::*;

fn field(value: &JsValue, key: &str) -> JsValue {
    if value.is_null() || value.is_undefined() {
        return JsValue::UNDEFINED;
    }
    Reflect::get(value, &key.into()).unwrap_or(JsValue::UNDEFINED)
}
fn flag(value: &JsValue, key: &str) -> bool {
    field(value, key).is_truthy()
}
fn num(value: &JsValue, key: &str) -> f64 {
    field(value, key).as_f64().unwrap_or(f64::NAN)
}
fn put(value: &JsValue, key: &str, item: impl Into<JsValue>) {
    // All writes target new, extensible JS objects.
    let _ = Reflect::set(value, &key.into(), &item.into());
}
fn copy(value: &JsValue) -> Object {
    if value.is_object() {
        Object::assign(&Object::new(), value.unchecked_ref())
    } else {
        Object::new()
    }
}
fn same(left: &JsValue, right: &JsValue, keys: &[&str]) -> bool {
    keys.iter().all(|key| field(left, key) == field(right, key))
}
fn modal(info: &JsValue) -> bool {
    ["parameters", "modalRequest", "optionsRequest"]
        .iter()
        .any(|key| flag(info, key))
}

const UNSENT: &str = "Some netlist edits could not be applied. Keep the editor open and retry.";

fn clear_reports(change: &JsValue) {
    for key in ["findings", "ac", "voltages", "transfer"] {
        put(change, key, JsValue::NULL);
    }
}

fn selected(text: &JsValue, info: &JsValue, selection: &JsValue) -> Object {
    let source = Object::new();
    put(&source, "text", text);
    put(&source, "generation", field(info, "generation"));
    put(&source, "selection", selection);
    source
}

#[wasm_bindgen]
pub struct NetlistSession {
    snapshot: Object,
    sequence: u32,
    clipboard: Option<JsValue>,
    modal_running: bool,
}

impl NetlistSession {
    fn info(&self) -> JsValue {
        field(&self.snapshot, "info")
    }
    fn body(&self) -> JsValue {
        field(&self.snapshot, "body")
    }
    fn pending(&self) -> f64 {
        num(&self.snapshot, "pendingEdits")
    }
    fn publish(&mut self, change: &Object) {
        let next = field(change, "info");
        let text = field(change, "body");
        if flag(change, "closed")
            || (!text.is_undefined() && text != self.body())
            || (next.is_object()
                && !same(
                    &next,
                    &self.info(),
                    &["session", "generation", "fileName", "text"],
                ))
        {
            clear_reports(change);
        }
        self.snapshot = Object::assign(&copy(&self.snapshot), change);
    }
    fn update(&mut self, key: &str, value: impl Into<JsValue>) {
        let change = Object::new();
        put(&change, key, value);
        self.publish(&change);
    }
    fn active(&self) -> bool {
        !flag(&self.snapshot, "busy") && !flag(&self.snapshot, "closed") && !modal(&self.info())
    }
    fn idle(&self) -> bool {
        self.ready() && self.pending() <= 0.0 && self.body() == field(&self.info(), "text")
    }
    fn current(&self, source: &JsValue) -> bool {
        field(source, "text") == self.body()
            && field(source, "generation") == field(&self.info(), "generation")
    }
}

#[wasm_bindgen]
impl NetlistSession {
    #[wasm_bindgen(constructor)]
    pub fn new(info: &JsValue) -> Self {
        let snapshot = Object::new();
        clear_reports(&snapshot);
        put(&snapshot, "info", info);
        put(&snapshot, "body", field(info, "text"));
        put(&snapshot, "pendingEdits", 0);
        for key in ["busy", "closed", "exitRequested"] {
            put(&snapshot, key, false);
        }
        put(&snapshot, "error", "");
        put(&snapshot, "restoredSelection", JsValue::NULL);
        put(&snapshot, "selected", JsValue::NULL);
        let search = field(info, "search");
        put(&snapshot, "searchDraft", copy(&field(&search, "options")));
        put(
            &snapshot,
            "replaceDraft",
            copy(&field(&search, "replaceOptions")),
        );
        Self {
            snapshot,
            sequence: 0,
            clipboard: None,
            modal_running: false,
        }
    }
    pub fn snapshot(&self) -> Object {
        self.snapshot.clone()
    }
    pub fn ready(&self) -> bool {
        self.active() && !flag(&self.info(), "pendingAction") && !flag(&self.info(), "openReady")
    }
    pub fn editable(&self) -> bool {
        self.ready() && !flag(&self.info(), "readOnly")
    }
    pub fn can_copy(&self) -> bool {
        let source = field(&self.snapshot, "selected");
        let range = field(&source, "selection");
        self.ready() && self.current(&source) && num(&range, "start") < num(&range, "end")
    }
    pub fn select(&mut self, selection: &JsValue) {
        if self.ready() {
            self.update(
                "selected",
                selected(&self.body(), &self.info(), &copy(selection)),
            );
        }
    }
    pub fn show_finding(&mut self, target: &JsValue) {
        if !self.idle() {
            return;
        }
        let findings = field(&self.snapshot, "findings");
        if !findings.is_array()
            || !js_sys::Array::from(&findings)
                .iter()
                .any(|row| js_sys::Array::from(&field(&row, "targets")).includes(target, 0))
        {
            return;
        }
        let selection = Object::new();
        put(&selection, "start", field(target, "start"));
        put(&selection, "end", field(target, "end"));
        let change = Object::new();
        put(&change, "restoredSelection", &selection);
        put(
            &change,
            "selected",
            selected(&self.body(), &self.info(), &selection),
        );
        self.publish(&change);
    }
    pub fn options(&mut self, replace: bool, options: &Object) {
        if !self.ready() {
            return;
        }
        let key = if replace {
            "replaceDraft"
        } else {
            "searchDraft"
        };
        self.update(
            key,
            Object::assign(&copy(&field(&self.snapshot, key)), options),
        );
    }
    pub fn dismiss_transfer(&mut self) {
        self.update("transfer", JsValue::NULL);
    }
    pub fn dismiss_findings(&mut self) {
        self.update("findings", JsValue::NULL);
    }
    pub fn dismiss_voltages(&mut self) {
        let change = Object::new();
        put(&change, "voltages", JsValue::NULL);
        put(&change, "ac", JsValue::NULL);
        self.publish(&change);
    }
    pub fn request_exit(&mut self) {
        if !flag(&self.snapshot, "closed") {
            let change = Object::new();
            put(&change, "exitRequested", true);
            put(&change, "error", "");
            self.publish(&change);
        }
    }
    pub fn should_close(&self) -> bool {
        self.active()
            && flag(&self.snapshot, "exitRequested")
            && !flag(&self.snapshot, "error")
            && field(&self.info(), "pendingAction") != "close"
    }
    pub fn suspend(&mut self) -> Result<(), JsError> {
        if !self.active() {
            return Err(JsError::new(
                "Finish the current Netlist Editor command first.",
            ));
        }
        let change = Object::new();
        put(&change, "busy", true);
        put(&change, "restoredSelection", JsValue::NULL);
        self.publish(&change);
        Ok(())
    }
    pub fn drained(&self) -> Result<(), JsError> {
        if self.body() == field(&self.info(), "text") {
            Ok(())
        } else {
            Err(JsError::new(UNSENT))
        }
    }
    pub fn resume(&mut self) {
        if !flag(&self.snapshot, "closed") && !self.modal_running {
            self.update("busy", false);
        }
    }
    pub fn start_probe(&mut self) -> JsValue {
        if self.clipboard.is_some() || !self.idle() {
            return JsValue::NULL;
        }
        let info = self.info();
        self.clipboard = Some(info.clone());
        dialog::action(&info, "clipboardStatus").into()
    }
    pub fn finish_probe(&mut self, reply: &JsValue, failed: bool) {
        let Some(stamp) = self.clipboard.take() else {
            return;
        };
        let info = self.info();
        if !self.idle() || !same(&info, &stamp, &["session", "revision", "generation"]) {
            return;
        }
        if !failed
            && (!reply.is_object()
                || !same(
                    reply,
                    &stamp,
                    &["session", "revision", "generation", "text"],
                ))
        {
            return;
        }
        let next = copy(&info);
        put(
            &next,
            "pasteAvailable",
            if failed {
                JsValue::NULL
            } else {
                field(reply, "pasteAvailable")
            },
        );
        self.update("info", next);
    }
}
