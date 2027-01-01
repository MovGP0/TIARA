//! A device belongs to its part. Panel visibility and observation are separate:
//! the native scope and CSV recorder can outlive their panel.
mod bank;
mod csv;

use super::stream_state::Fields;
use std::cell::Cell;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    // Borrow callbacks only for this update. Retaining a host in WASM would
    // keep the React subscription and the owning bank alive after unmount.
    #[wasm_bindgen(typescript_type = "object")]
    pub type Host;
    #[wasm_bindgen(typescript_type = "object")]
    type Analysis;
    #[wasm_bindgen(typescript_type = "object")]
    type Recording;

    #[wasm_bindgen(method, getter)]
    fn view(this: &Host) -> JsValue;
    #[wasm_bindgen(method, setter)]
    fn set_view(this: &Host, view: &JsValue);
    #[wasm_bindgen(method, getter)]
    fn observer(this: &Host) -> Option<js_sys::Function>;
    #[wasm_bindgen(method, getter, js_name = scopeAnalysis)]
    fn analysis(this: &Host) -> Option<Analysis>;
    #[wasm_bindgen(method, getter)]
    fn log(this: &Host) -> Recording;
    #[wasm_bindgen(method)]
    fn notify(this: &Host);
    #[wasm_bindgen(method)]
    fn disconnect(this: &Host);
    #[wasm_bindgen(method, js_name = stopScope)]
    fn stop_scope(this: &Host);
    #[wasm_bindgen(method)]
    fn label(this: &Analysis, scope: &JsValue) -> String;
    #[wasm_bindgen(method)]
    fn consume(this: &Analysis, scope: &JsValue) -> bool;
    #[wasm_bindgen(method)]
    fn append(this: &Recording, view: &JsValue) -> bool;
    #[wasm_bindgen(method, getter)]
    fn length(this: &Recording) -> u32;
}

fn scope(view: &JsValue) -> Option<JsValue> {
    let scope = view.field("device").field("scope");
    scope.is_object().then_some(scope)
}

fn status(host: &Host) -> String {
    let Some(scope) = scope(&host.view()) else {
        return String::new();
    };
    let frames = scope.field("frames");
    let count = frames.items("times").length();
    let mut parts = Vec::new();
    if frames.field("recording").is_truthy() {
        let limit = frames.field("limit").as_f64().unwrap_or_default();
        parts.push(format!("Recording {count}/{limit}"));
    } else if count > 0 {
        parts.push(format!("{count} frames"));
    }
    let loads = scope
        .field("settings")
        .items("channels")
        .iter()
        .filter(|channel| channel.field("loaded").is_truthy())
        .count();
    if loads > 0 {
        parts.push(format!("{loads} × 1 MΩ"));
    }
    if let Some(analysis) = host.analysis() {
        let label = analysis.label(&scope);
        if !label.is_empty() {
            parts.push(label);
        }
    }
    parts.join(" · ")
}

#[wasm_bindgen]
pub enum DetachCommand {
    Disconnect,
    CheckVisibility,
}

#[derive(Default)]
#[wasm_bindgen]
pub struct DeviceSession {
    visible: Cell<bool>,
    recording: Cell<bool>,
}

#[wasm_bindgen]
impl DeviceSession {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    #[wasm_bindgen(getter)]
    #[allow(
        clippy::missing_const_for_fn,
        reason = "wasm-bindgen cannot export const functions"
    )]
    pub fn recording(&self) -> bool {
        self.recording.get()
    }

    pub fn show(&self, host: &Host, visible: bool) {
        self.visible.set(visible);
        host.notify();
    }

    #[wasm_bindgen(js_name = inRack)]
    pub fn in_rack(&self, host: &Host) -> bool {
        !self.visible.get()
            && (self.recording() || host.log().length() > 0 || !status(host).is_empty())
    }

    pub fn receive(&self, host: &Host, view: &JsValue) -> Result<(), JsValue> {
        let previous = host.view().field("state");
        let before = status(host);
        host.set_view(view);
        if let Some(observer) = host.observer() {
            observer.call1(host, view)?;
        } else if let Some(scope) = scope(view)
            && host
                .analysis()
                .is_some_and(|analysis| analysis.consume(&scope))
        {
            host.stop_scope();
        }
        let state = view.field("state");
        if (self.recording() && state == "live" && host.log().append(view))
            || state != previous
            || status(host) != before
        {
            host.notify();
        }
        Ok(())
    }

    pub fn detach(&self, host: &Host) -> DetachCommand {
        if self.recording() || !status(host).is_empty() {
            DetachCommand::CheckVisibility
        } else {
            DetachCommand::Disconnect
        }
    }

    // Wait until React has run the panel cleanup. Stopping acquisition
    // independently of the panel must release its native subscription.
    #[wasm_bindgen(js_name = afterCleanup)]
    pub fn after_cleanup(&self, host: &Host) {
        if self.visible.get() && host.observer().is_none() {
            host.disconnect();
        }
    }

    pub fn reset(&self) {
        self.recording.set(false);
    }

    pub fn toggle(&self, host: &Host) {
        self.recording.set(!self.recording());
        if self.recording() {
            let view = host.view();
            if view.field("state") == "live" {
                host.log().append(&view);
            }
        } else if host.observer().is_none() && status(host).is_empty() {
            host.disconnect();
        }
        host.notify();
    }
}

#[wasm_bindgen]
pub fn device_scope_status(host: &Host) -> String {
    status(host)
}
