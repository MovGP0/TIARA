use super::{NetlistSession, field, flag, modal, num, put, reply, same, selected};
use js_sys::Object;
use wasm_bindgen::prelude::*;

pub(super) fn action(info: &JsValue, kind: &str) -> Object {
    let request = Object::new();
    put(&request, "type", kind);
    for key in ["session", "revision"] {
        put(&request, key, field(info, key));
    }
    request
}

#[wasm_bindgen]
impl NetlistSession {
    pub fn start_parameters(
        &mut self,
        request: &JsValue,
        operation: &JsValue,
    ) -> Result<Object, JsError> {
        let info = self.info();
        if flag(&self.snapshot, "busy")
            || flag(&self.snapshot, "closed")
            || !request.is_truthy()
            || &field(&field(&info, "parameters"), "session") != request
        {
            return Err(JsError::new("This Set Parameters request has expired."));
        }
        let message = action(&info, "finishParameters");
        put(&message, "generation", field(&info, "generation"));
        put(&message, "request", request);
        put(&message, "action", operation);
        self.update("busy", true);
        Ok(message)
    }
    pub fn parameters(
        &mut self,
        info: &JsValue,
        reply: &JsValue,
        cancel: bool,
    ) -> Result<(), JsError> {
        if !reply::revision(reply, info)
            || modal(reply)
            || &self.info() != info
            || (cancel && field(reply, "text") != field(info, "text"))
        {
            return Err(JsError::new(
                "The Set Parameters result does not belong to this editor revision.",
            ));
        }
        let change = Object::new();
        let text = field(reply, "text");
        let range = field(reply, "selection");
        put(&change, "info", reply);
        put(&change, "body", &text);
        put(&change, "restoredSelection", &range);
        put(&change, "selected", selected(&text, reply, &range));
        put(&change, "error", "");
        self.publish(&change);
        Ok(())
    }
    pub fn start_modal(&mut self) {
        self.modal_running = true;
        let change = Object::new();
        put(&change, "busy", true);
        put(&change, "error", "");
        put(&change, "restoredSelection", JsValue::NULL);
        self.publish(&change);
    }
    pub fn modal_response(
        &mut self,
        reply: &JsValue,
        opening: bool,
        request: &JsValue,
    ) -> Result<(), JsError> {
        let info = self.info();
        let valid = if opening {
            request.is_object() && field(request, "generation") == field(&info, "generation")
        } else {
            !modal(reply)
        };
        if !valid
            || !same(reply, &info, &["session", "generation"])
            || field(reply, "text") != self.body()
            || num(reply, "revision").partial_cmp(&num(&info, "revision"))
                != Some(std::cmp::Ordering::Greater)
        {
            return Err(JsError::new(if opening {
                "The Netlist Editor dialog reservation did not open for the current source."
            } else {
                "The Netlist Editor dialog completion is no longer current."
            }));
        }
        self.update("info", reply);
        Ok(())
    }
    pub fn modal_error(&mut self, error: &JsValue) {
        let change = Object::new();
        put(&change, "error", error);
        put(&change, "exitRequested", false);
        self.publish(&change);
    }
    pub fn finish_modal(&mut self) {
        self.modal_running = false;
        let change = Object::new();
        put(&change, "busy", false);
        let selection = field(&field(&self.snapshot, "selected"), "selection");
        put(
            &change,
            "restoredSelection",
            if selection.is_object() {
                selection
            } else {
                JsValue::NULL
            },
        );
        self.publish(&change);
    }
}
