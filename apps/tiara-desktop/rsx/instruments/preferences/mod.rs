//! Serialize native preference requests per instrument, across panel lifetimes.
#![allow(
    clippy::future_not_send,
    reason = "The webview owns the preference callbacks and runs them on its local executor"
)]

use super::stream_state::Fields;
use js_sys::{Function, Object, Promise};
use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, VecDeque, hash_map::Entry},
    rc::Rc,
};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};

#[derive(Clone, PartialEq, Eq, Hash)]
struct PreferenceKey {
    device: String,
    slot: u32,
}

enum PreferenceCommand {
    Read,
    Save(Function),
    Reset,
}

struct Job {
    panel: Rc<Panel>,
    command: PreferenceCommand,
}

thread_local! {
    static QUEUES: RefCell<HashMap<PreferenceKey, VecDeque<Job>>> = RefCell::default();
}

impl PreferenceKey {
    // An empty queue still owns its key while a native call is in flight.
    fn enqueue(&self, job: Job) {
        let start = QUEUES.with_borrow_mut(|queues| match queues.entry(self.clone()) {
            Entry::Occupied(mut entry) => {
                entry.get_mut().push_back(job);
                false
            }
            Entry::Vacant(entry) => {
                entry.insert(VecDeque::from([job]));
                true
            }
        });
        if start {
            let key = self.clone();
            spawn_local(async move {
                while let Some(job) = key.next_job() {
                    job.panel.execute(&job.command).await;
                }
            });
        }
    }

    fn next_job(&self) -> Option<Job> {
        QUEUES.with_borrow_mut(|queues| {
            let next = queues.get_mut(self)?.pop_front();
            if next.is_none() {
                queues.remove(self);
            }
            next
        })
    }

    fn action(&self) -> JsValue {
        let key: JsValue = Object::new().into();
        key.put("device", self.device.as_str());
        key.put("slot", self.slot);
        let action: JsValue = Object::new().into();
        action.put("key", key);
        action
    }

    fn validate(&self, result: &JsValue) -> Result<PreferenceResponse, JsValue> {
        let profile = result.field("profile");
        if result.field("version") != 1
            || result.field("slot") != self.slot
            || profile.field("device") != JsValue::from_str(&self.device)
        {
            return Err("Unexpected instrument settings. Reload and retry.".into());
        }
        Ok(PreferenceResponse {
            revision: result.field("revision"),
            settings: profile.field("settings"),
        })
    }
}

#[derive(Default, Clone)]
struct PreferenceResponse {
    revision: JsValue,
    settings: JsValue,
}

struct Panel {
    key: PreferenceKey,
    port: Function,
    publish: RefCell<Option<Function>>,
    record: RefCell<PreferenceResponse>,
    waiting: Cell<usize>,
    failed: Cell<bool>,
}

impl Panel {
    fn submit(self: &Rc<Self>, command: PreferenceCommand) {
        if self.failed.get() || self.publish.borrow().is_none() {
            return;
        }
        let editing = !matches!(command, PreferenceCommand::Read);
        self.waiting.set(self.waiting.get() + 1);
        self.key.enqueue(Job {
            panel: Rc::clone(self),
            command,
        });
        if editing {
            self.show();
        }
    }

    fn emit(&self, view: &JsValue) {
        let listener = self.publish.borrow().clone();
        if let Some(listener) = listener {
            let _ = listener.call1(&JsValue::UNDEFINED, view);
        }
    }

    fn show(&self) {
        let record = self.record.borrow().clone();
        let view: JsValue = Object::new().into();
        view.put(
            "state",
            if self.waiting.get() == 0 {
                "ready"
            } else {
                "saving"
            },
        );
        view.put("revision", record.revision);
        view.put("settings", record.settings);
        self.emit(&view);
    }

    // Evaluate the edit only after the previous writer has returned its revision.
    fn request(&self, command: &PreferenceCommand) -> Result<JsValue, JsValue> {
        let action = self.key.action();
        match command {
            PreferenceCommand::Read => action.put("type", "read"),
            PreferenceCommand::Reset => {
                action.put("type", "reset");
                action.put("revision", self.record.borrow().revision.clone());
            }
            PreferenceCommand::Save(edit) => {
                let record = self.record.borrow().clone();
                let settings = edit.call1(&JsValue::UNDEFINED, &record.settings)?;
                let profile: JsValue = Object::new().into();
                profile.put("device", self.key.device.as_str());
                profile.put("settings", settings);
                action.put("type", "save");
                action.put("revision", record.revision);
                action.put("profile", profile);
            }
        }
        self.port.call1(&JsValue::UNDEFINED, &action)
    }

    async fn execute(&self, command: &PreferenceCommand) {
        if self.failed.get()
            || (matches!(command, PreferenceCommand::Read) && self.publish.borrow().is_none())
        {
            return;
        }
        let result = match self.request(command) {
            Ok(promise) => JsFuture::from(Promise::resolve(&promise)).await,
            Err(error) => Err(error),
        };
        match result.and_then(|result| self.key.validate(&result)) {
            Ok(record) => {
                self.record.replace(record);
                self.waiting.set(self.waiting.get() - 1);
                self.show();
            }
            Err(error) => {
                self.failed.set(true);
                let view: JsValue = Object::new().into();
                view.put("state", "error");
                view.put("error", error);
                self.emit(&view);
            }
        }
    }
}

#[wasm_bindgen]
pub struct PreferenceSession(Rc<Panel>);

#[wasm_bindgen]
impl PreferenceSession {
    #[wasm_bindgen(constructor)]
    pub fn new(device: String, slot: u32, port: Function, publish: Function) -> Self {
        let panel = Rc::new(Panel {
            key: PreferenceKey { device, slot },
            port,
            publish: RefCell::new(Some(publish)),
            record: RefCell::default(),
            waiting: Cell::new(0),
            failed: Cell::new(false),
        });
        panel.submit(PreferenceCommand::Read);
        Self(panel)
    }

    pub fn save(&self, edit: Function) {
        self.0.submit(PreferenceCommand::Save(edit));
    }

    pub fn reset(&self) {
        self.0.submit(PreferenceCommand::Reset);
    }

    pub fn close(&self) {
        self.0.publish.take();
    }
}
