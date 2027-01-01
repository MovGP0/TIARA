//! One serial configuration queue and one cancellable read loop per circuit.
//! Keep JS panel keys, captures and callbacks by reference across the WASM boundary.
#![allow(
    clippy::future_not_send,
    reason = "The stream runs exclusively via spawn_local on the webview thread that owns the JS callbacks and promises"
)]
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    rc::Rc,
};

use js_sys::{Array, Function, Object, Promise, Reflect};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};

type Reply<T = JsValue> = Result<T, JsValue>;

fn error(message: &str) -> JsValue {
    js_sys::Error::new(message).into()
}

pub(super) trait Fields {
    fn field(&self, key: &str) -> JsValue;
    fn put(&self, key: &str, value: impl Into<JsValue>);
    fn items(&self, key: &str) -> Array;
    fn text(&self, key: &str) -> String;
    fn copy_fields(&self) -> JsValue;
}

impl Fields for JsValue {
    fn field(&self, key: &str) -> JsValue {
        if self.is_object() {
            Reflect::get(self, &key.into()).unwrap_or_default()
        } else {
            Self::UNDEFINED
        }
    }

    fn put(&self, key: &str, value: impl Into<Self>) {
        // Only fresh view and action objects are written through this path.
        let _ = Reflect::set(self, &key.into(), &value.into());
    }

    fn items(&self, key: &str) -> Array {
        self.field(key).dyn_into().unwrap_or_else(|_| Array::new())
    }

    fn text(&self, key: &str) -> String {
        self.field(key).as_string().unwrap_or_default()
    }

    fn copy_fields(&self) -> JsValue {
        Object::assign(&Object::new(), self.unchecked_ref()).into()
    }
}

macro_rules! record {
    ($($field:literal: $value:expr),+ $(,)?) => {{
        let object: JsValue = js_sys::Object::new().into();
        $(object.put($field, $value);)+
        object
    }};
}

mod bind;
mod clock;
mod configure;
mod keys;
mod read;

#[wasm_bindgen]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum StreamCommand {
    Lcr,
    Trigger,
    Statistics,
    QuickStatistics,
    Hold,
    Scope,
    Generator,
    Power,
    Bench,
}

struct Press {
    panel: Rc<Panel>,
    channel: u32,
    command: StreamCommand,
    control: JsValue,
    resolve: Function,
    reject: Function,
    pending: Option<Promise>,
}

struct Panel {
    key: JsValue,
    settings: JsValue,
    publish: Function,
    rejected: Cell<bool>,
    cache: JsValue,
}

impl Panel {
    fn connected(&self) -> bool {
        self.settings.field("paused").is_falsy()
            && (self.settings.items("channels").length() > 0 || self.binding().is_truthy())
    }

    fn binding(&self) -> JsValue {
        ["scope", "generator", "meter", "power", "bench"]
            .iter()
            .map(|name| self.settings.field(name))
            .find(JsValue::is_truthy)
            .unwrap_or_default()
    }

    fn publish(&self, view: &JsValue) -> Reply<()> {
        self.publish.call1(&JsValue::UNDEFINED, view).map(|_| ())
    }

    fn quick(&self) -> bool {
        self.settings.items("channels").iter().any(|channel| {
            matches!(
                channel.field("port").text("type").as_str(),
                "schematicVoltmeter" | "schematicAmmeter"
            )
        })
    }
}

#[derive(Clone)]
struct Binding {
    key: JsValue,
    instance: JsValue,
    signature: JsValue,
}

#[derive(Default)]
struct State {
    panels: Vec<Rc<Panel>>,
    bindings: Vec<Binding>,
    queue: VecDeque<Press>,
    status: JsValue,
    power_read: Option<Promise>,
}

struct Stream {
    owner: JsValue,
    port: Function,
    released: Function,
    helpers: JsValue,
    state: RefCell<State>,
    generation: Cell<u32>,
    configuring: Cell<bool>,
    paused: Cell<bool>,
    check_revision: Cell<bool>,
    next_sampler: Cell<usize>,
}

#[wasm_bindgen]
pub struct StreamSession(Rc<Stream>);

#[wasm_bindgen]
impl StreamSession {
    #[wasm_bindgen(constructor)]
    pub fn new(owner: String, port: Function, released: Function, helpers: JsValue) -> Self {
        Self(Rc::new(Stream {
            owner: owner.into(),
            port,
            released,
            helpers,
            state: RefCell::default(),
            generation: Cell::default(),
            configuring: Cell::default(),
            paused: Cell::default(),
            check_revision: Cell::default(),
            next_sampler: Cell::default(),
        }))
    }

    pub fn set(&self, key: &JsValue, settings: &JsValue, publish: Function) -> Reply<()> {
        let previous = self.0.panel(key);
        let panel = Rc::new(Panel {
            key: key.clone(),
            settings: settings.copy_fields(),
            publish,
            rejected: Cell::new(previous.as_ref().is_some_and(|p| p.rejected.get())),
            cache: previous
                .as_ref()
                .map_or_else(|| Object::new().into(), |p| p.cache.copy_fields()),
        });
        {
            let panels = &mut self.0.state.borrow_mut().panels;
            if let Some(old) = panels.iter_mut().find(|p| &p.key == key) {
                let binding = panel.binding();
                if binding.is_truthy() && binding.field("circuit") != old.binding().field("circuit")
                {
                    self.0.check_revision.set(true);
                }
                *old = panel.clone();
            } else {
                panels.push(panel.clone());
            }
        }
        let state = if settings.field("paused").is_truthy() {
            "paused"
        } else if panel.connected() {
            "connecting"
        } else {
            "disconnected"
        };
        panel.publish(&record!("state": state))?;
        self.0.changed();
        Ok(())
    }

    pub fn remove(&self, key: &JsValue) {
        if self.0.panel(key).is_some() {
            self.0.state.borrow_mut().panels.retain(|p| &p.key != key);
            self.0.changed();
        }
    }

    pub fn enqueue(
        &self,
        key: &JsValue,
        channel: u32,
        command: StreamCommand,
        control: JsValue,
        resolve: Function,
        reject: Function,
    ) -> Reply<()> {
        let panel = self
            .0
            .panel(key)
            .filter(|_| self.0.binding(key).is_some())
            .ok_or_else(|| error("Meter disconnected."))?;
        let pending = self.0.state.borrow().power_read.clone();
        self.0.state.borrow_mut().queue.push_back(Press {
            panel,
            channel,
            command,
            control,
            resolve,
            reject,
            pending,
        });
        self.0.changed();
        Ok(())
    }
}

impl Stream {
    fn panel(&self, key: &JsValue) -> Option<Rc<Panel>> {
        self.state
            .borrow()
            .panels
            .iter()
            .find(|p| &p.key == key)
            .cloned()
    }

    fn binding(&self, key: &JsValue) -> Option<Binding> {
        self.state
            .borrow()
            .bindings
            .iter()
            .find(|b| &b.key == key)
            .cloned()
    }

    fn status(&self) -> JsValue {
        self.state.borrow().status.clone()
    }

    fn helper(&self, name: &str) -> Function {
        self.helpers.field(name).unchecked_into()
    }

    fn message(&self, reason: &JsValue) -> JsValue {
        self.helper("describe")
            .call1(&JsValue::UNDEFINED, reason)
            .unwrap_or_default()
    }

    fn request(&self, action: &JsValue) -> Reply<Promise> {
        self.port.call1(&JsValue::UNDEFINED, action)?.dyn_into()
    }

    fn query(&self) -> Reply<Promise> {
        self.request(&record!("type": "status", "owner": &self.owner))
    }

    async fn command(&self, action: &JsValue) -> Reply {
        let result = JsFuture::from(self.request(action)?).await?;
        let status = result.field("status");
        if result.field("type") != "status" || status.field("owner") != self.owner {
            return Err(error("The instrument owner changed."));
        }
        self.state.borrow_mut().status = status;
        Ok(result)
    }

    fn changed(self: &Rc<Self>) {
        self.generation.set(self.generation.get().wrapping_add(1));
        if !self.configuring.replace(true) {
            let stream = self.clone();
            spawn_local(async move {
                stream.configure().await;
            });
        }
    }
}

fn target(status: &JsValue) -> Reply {
    if status.field("session").is_falsy() || status.field("ready").is_falsy() {
        return Err(error("Instrument session is unavailable."));
    }
    Ok(record!("session": status.field("session"), "revision": status.field("revision")))
}

fn same_target(a: &JsValue, b: &JsValue) -> bool {
    a.field("session") == b.field("session") && a.field("revision") == b.field("revision")
}

fn device(status: &JsValue, instance: &JsValue) -> JsValue {
    status
        .items("devices")
        .iter()
        .find(|d| d.field("instance") == *instance)
        .unwrap_or_default()
}
