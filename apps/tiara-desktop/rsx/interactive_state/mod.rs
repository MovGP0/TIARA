//! Interactive simulation scheduling. The native status can contain full
//! analysis pages, so keep its JS identity and only copy edited metadata.
mod menu;
mod requests;

use js_sys::{Object, Reflect};
use wasm_bindgen::prelude::*;

fn field(value: &JsValue, key: &str) -> JsValue {
    if value.is_null() || value.is_undefined() {
        return JsValue::UNDEFINED;
    }
    Reflect::get(value, &key.into()).unwrap_or(JsValue::UNDEFINED)
}

fn set(value: &JsValue, key: &str, item: &JsValue) {
    // All publications are new extensible objects.
    let _ = Reflect::set(value, &key.into(), item);
}

fn copy(value: &JsValue) -> Object {
    Object::assign(&Object::new(), value.unchecked_ref())
}

fn clear_readings(status: &JsValue) -> JsValue {
    let next = copy(status);
    set(&next, "impedances", &JsValue::UNDEFINED);
    next.into()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Operation {
    Read,
    Start,
    Stop,
    Mode,
    Tick,
}

impl Operation {
    const fn name(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Start => "start",
            Self::Stop => "stop",
            Self::Mode => "mode",
            Self::Tick => "tick",
        }
    }
}

struct Flight {
    id: u32,
    operation: Operation,
    epoch: JsValue,
}

#[derive(Default)]
struct Schedule {
    paused: bool,
    dirty: bool,
    synchronize: bool,
}

#[wasm_bindgen]
pub struct InteractiveSession {
    owner: Option<String>,
    snapshot: JsValue,
    next_id: u32,
    flight: Option<Flight>,
    schedule: Schedule,
}

fn view(status: &JsValue, operation: Option<Operation>, error: &JsValue) -> JsValue {
    let result = Object::new();
    set(&result, "status", status);
    set(
        &result,
        "operation",
        &operation.map_or(JsValue::NULL, |kind| kind.name().into()),
    );
    set(&result, "error", error);
    result.into()
}

impl Default for InteractiveSession {
    fn default() -> Self {
        Self {
            owner: None,
            snapshot: view(&JsValue::NULL, None, &JsValue::NULL),
            next_id: 0,
            flight: None,
            schedule: Schedule::default(),
        }
    }
}

impl InteractiveSession {
    fn status(&self) -> JsValue {
        field(&self.snapshot, "status")
    }

    fn idle(&self) -> bool {
        !self.schedule.paused
            && self.flight.is_none()
            && self.owner.as_ref().is_some_and(|id| !id.is_empty())
    }

    fn clear_operation(&mut self) {
        self.flight = None;
        self.snapshot = view(&self.status(), None, &field(&self.snapshot, "error"));
    }

    fn pump(&mut self) -> JsValue {
        if !self.idle() {
            return JsValue::UNDEFINED;
        }
        if std::mem::take(&mut self.schedule.synchronize) {
            return self.refresh();
        }
        let status = self.status();
        if self.schedule.dirty
            && field(&status, "running").is_truthy()
            && !field(&status, "busy").is_truthy()
            && field(&status, "mode") != "transient"
        {
            return self.tick(&status);
        }
        JsValue::UNDEFINED
    }
}

#[wasm_bindgen]
impl InteractiveSession {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn snapshot(&self) -> JsValue {
        self.snapshot.clone()
    }

    pub fn set_owner(&mut self, owner: Option<String>) -> bool {
        if self.owner == owner {
            return false;
        }
        self.owner = owner;
        self.flight = None;
        self.schedule.dirty = false;
        self.schedule.synchronize = false;
        self.snapshot = view(&JsValue::NULL, None, &JsValue::NULL);
        true
    }

    pub fn set_paused(&mut self, paused: bool) -> bool {
        if paused == self.schedule.paused {
            return false;
        }
        self.schedule.paused = paused;
        self.clear_operation();
        !paused
    }

    pub fn synchronize(&mut self) -> JsValue {
        self.schedule.synchronize = true;
        self.pump()
    }

    pub fn source_changed(&mut self) {
        self.schedule.dirty = true;
        let status = self.status();
        if field(&field(&status, "impedances"), "length").is_truthy() {
            self.snapshot = view(
                &clear_readings(&status),
                self.flight.as_ref().map(|request| request.operation),
                &field(&self.snapshot, "error"),
            );
        }
    }

    pub fn pending(&mut self) -> JsValue {
        self.pump()
    }

    pub fn pulse(&mut self) -> JsValue {
        if !self.idle() || field(&self.snapshot, "error").is_truthy() {
            return JsValue::UNDEFINED;
        }
        let status = self.status();
        if status.is_null() || field(&status, "busy").is_truthy() {
            return self.refresh();
        }
        if field(&status, "running").is_truthy()
            && (field(&status, "mode") == "transient" || self.schedule.dirty)
        {
            return self.tick(&status);
        }
        JsValue::UNDEFINED
    }
}
