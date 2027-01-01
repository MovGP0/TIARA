use super::{Flight, InteractiveSession, Operation, clear_readings, field, set, view};
use js_sys::Object;
use wasm_bindgen::prelude::*;

impl InteractiveSession {
    fn request(&mut self, operation: Operation, argument: &JsValue) -> JsValue {
        let status = self.status();
        let epoch = field(&status, "epoch");
        let command = Object::new();
        self.next_id = self.next_id.wrapping_add(1);
        set(&command, "id", &self.next_id.into());
        set(&command, "kind", &operation.name().into());
        match operation {
            Operation::Read => {}
            Operation::Tick => set(&command, "session", argument),
            Operation::Start | Operation::Stop | Operation::Mode => {
                let owner = Object::new();
                set(&owner, "owner", &field(&status, "owner"));
                set(&owner, "epoch", &epoch);
                set(&command, "owner", &owner);
                if operation == Operation::Mode {
                    set(&command, "mode", argument);
                }
            }
        }
        self.flight = Some(Flight {
            id: self.next_id,
            operation,
            epoch,
        });
        self.snapshot = view(&status, Some(operation), &JsValue::NULL);
        command.into()
    }

    pub(super) fn tick(&mut self, status: &JsValue) -> JsValue {
        let session = field(status, "session");
        if !session.is_truthy() {
            return JsValue::UNDEFINED;
        }
        self.schedule.dirty = false;
        self.request(Operation::Tick, &session)
    }

    fn current(&self, id: u32) -> Option<&Flight> {
        self.flight.as_ref().filter(|flight| flight.id == id)
    }
}

#[wasm_bindgen]
impl InteractiveSession {
    pub fn refresh(&mut self) -> JsValue {
        if self.idle() {
            return self.request(Operation::Read, &JsValue::UNDEFINED);
        }
        JsValue::UNDEFINED
    }

    pub fn start(&mut self) -> JsValue {
        let status = self.status();
        if self.schedule.paused
            || self.flight.is_some()
            || status.is_null()
            || field(&status, "running").is_truthy()
            || field(&status, "busy").is_truthy()
        {
            return JsValue::UNDEFINED;
        }
        self.schedule.dirty = false;
        self.request(Operation::Start, &JsValue::UNDEFINED)
    }

    pub fn stop(&mut self) -> JsValue {
        if self.status().is_null() {
            return JsValue::UNDEFINED;
        }
        self.schedule.dirty = false;
        self.schedule.synchronize = false;
        self.request(Operation::Stop, &JsValue::UNDEFINED)
    }

    pub fn select_mode(&mut self, mode: &str) -> JsValue {
        if self.status().is_null() || self.schedule.paused {
            return JsValue::UNDEFINED;
        }
        self.request(Operation::Mode, &mode.into())
    }

    /// Retain the flight until the callbacks finish so an intervening edit is
    /// coalesced, and an interrupting stop can supersede the response.
    pub fn resolve(&mut self, id: u32, response: &JsValue) -> Option<String> {
        let flight = self.current(id)?;
        let operation = flight.operation;
        if field(response, "owner").as_string() != self.owner {
            self.snapshot = view(&JsValue::NULL, Some(operation), &JsValue::NULL);
            return None;
        }
        let accepted = if operation == Operation::Start && flight.epoch != field(response, "epoch")
        {
            Operation::Read
        } else {
            operation
        };
        let status = if self.schedule.dirty && field(response, "impedances").is_truthy() {
            clear_readings(response)
        } else {
            response.clone()
        };
        self.snapshot = view(&status, Some(operation), &field(&status, "notice"));
        Some(accepted.name().into())
    }

    pub fn reject(&mut self, id: u32, message: &str) -> Option<String> {
        let operation = self.current(id)?.operation;
        self.snapshot = view(&self.status(), Some(operation), &message.into());
        self.schedule.synchronize = operation != Operation::Read;
        Some(self.owner.clone().unwrap_or_default())
    }

    pub fn finish(&mut self, id: u32) -> bool {
        if self.current(id).is_none() {
            // A discarded worker can still finish on the host. Read its state
            // if no newer request is already in progress.
            return self.idle();
        }
        self.clear_operation();
        false
    }
}
