use super::encode;
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;
use web_sys::{Element, HtmlElement, KeyboardEvent, PointerEvent};

const TRANSCRIPT_LIMIT: usize = 256 * 1024;
const POLL_INTERVAL: u32 = 150;

#[derive(Deserialize, Serialize)]
struct Sequence {
    enabled: bool,
    text: String,
}

#[derive(Deserialize)]
struct MonitorResponse {
    connected: bool,
    issue: Option<String>,
    #[serde(default)]
    received: String,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
enum Request {
    Connect,
    Disconnect,
    Send,
    Advance,
    Edit,
}

#[derive(Serialize)]
struct MonitorSnapshot {
    connected: bool,
    busy: bool,
    editing: bool,
    sequence: Sequence,
    error: String,
    sent: u32,
    received: String,
}

impl MonitorSnapshot {
    fn append(&mut self, text: &str) {
        self.received.push_str(text);
        // UART text is Windows-1252, one UTF-16 code unit per decoded character.
        if self.received.len() > TRANSCRIPT_LIMIT
            && let Some((index, c)) = self.received.char_indices().rev().nth(TRANSCRIPT_LIMIT)
        {
            self.received.drain(..index + c.len_utf8());
        }
    }

    fn connection(&mut self, reply: &MonitorResponse) {
        self.connected = reply.connected && reply.issue.as_deref().is_none_or(str::is_empty);
    }
}

#[derive(Default)]
struct Frame {
    position: Option<[f64; 2]>,
    drag: [f64; 2],
}

impl Frame {
    fn place(&mut self, pane: &HtmlElement, position: Option<[f64; 2]>) {
        let Some(window) = web_sys::window() else {
            return;
        };
        let Some(width) = window.inner_width().ok().and_then(|v| v.as_f64()) else {
            return;
        };
        let Some(height) = window.inner_height().ok().and_then(|v| v.as_f64()) else {
            return;
        };
        let [left, top] = position
            .or(self.position)
            .unwrap_or_else(|| [width - 608.0, 88.0_f64.min(height - 480.0).max(0.0)]);
        let rect = pane.get_bounding_client_rect();
        let x = left.min(width - rect.width()).max(0.0);
        let y = top.min(height - rect.height()).max(0.0);
        self.position = Some([x, y]);
        let style = pane.style();
        let _ = style.set_property("left", &format!("{x}px"));
        let _ = style.set_property("top", &format!("{y}px"));
    }
}

fn heading(pane: &HtmlElement) -> Option<HtmlElement> {
    pane.query_selector("header").ok()??.dyn_into().ok()
}

#[wasm_bindgen]
pub struct SerialMonitorSession {
    snapshot: MonitorSnapshot,
    frame: Frame,
    request: Option<Request>,
}

#[wasm_bindgen]
impl SerialMonitorSession {
    #[wasm_bindgen(constructor)]
    pub fn new(sequence: &str) -> Result<Self, JsError> {
        Ok(Self {
            snapshot: MonitorSnapshot {
                busy: false,
                editing: false,
                connected: false,
                sequence: serde_json::from_str(sequence)?,
                error: String::new(),
                received: String::new(),
                sent: 0,
            },
            frame: Frame::default(),
            request: None,
        })
    }

    pub fn snapshot(&self) -> Result<String, JsError> {
        encode(&self.snapshot)
    }

    #[allow(
        clippy::missing_const_for_fn,
        reason = "wasm-bindgen cannot export const functions"
    )]
    pub fn interval(&self) -> u32 {
        if self.snapshot.connected && !self.snapshot.editing {
            POLL_INTERVAL
        } else {
            0
        }
    }

    pub fn can_poll(&self) -> bool {
        self.request.is_none() && self.interval() != 0
    }

    pub fn poll(&mut self, input: &str) -> Result<bool, JsError> {
        let reply: MonitorResponse = serde_json::from_str(input)?;
        self.snapshot.append(&reply.received);
        self.snapshot.connection(&reply);
        if !self.snapshot.connected {
            self.snapshot.error = reply
                .issue
                .unwrap_or_else(|| "Serial connection lost. Connect again to resume.".into());
        }
        Ok(!self.snapshot.connected || !reply.received.is_empty())
    }

    pub fn fail_poll(&mut self, error: String) {
        self.snapshot.connected = false;
        self.snapshot.error = error;
    }

    // Reserve the command before awaiting a previous poll. No new poll may
    // start until the command has observed that poll's resulting connection.
    pub fn begin(&mut self, kind: &str) -> Result<bool, JsError> {
        if self.request.is_some() {
            return Ok(false);
        }
        self.request = Some(serde_json::from_str(kind)?);
        self.snapshot.busy = true;
        self.snapshot.error.clear();
        Ok(true)
    }

    #[allow(
        clippy::missing_const_for_fn,
        reason = "wasm-bindgen cannot export const functions"
    )]
    pub fn ready(&mut self) -> bool {
        match self.request {
            Some(Request::Edit) => {
                self.snapshot.editing = true;
                false
            }
            Some(Request::Connect) => true,
            Some(_) => self.snapshot.connected,
            None => false,
        }
    }

    pub fn accept(&mut self, input: &str) -> Result<bool, JsError> {
        let reply: MonitorResponse = serde_json::from_str(input)?;
        self.snapshot.connection(&reply);
        if let Some(issue) = reply.issue.filter(|s| !s.is_empty()) {
            self.snapshot.error = issue;
            return Ok(false);
        }
        if matches!(self.request, Some(Request::Disconnect)) {
            return Ok(false);
        }
        if !self.snapshot.connected {
            self.snapshot.error = "Connection unavailable. Check the circuit and reconnect.".into();
            return Ok(false);
        }
        if matches!(self.request, Some(Request::Send)) {
            self.snapshot.sent = self.snapshot.sent.wrapping_add(1);
        }
        Ok(!matches!(self.request, Some(Request::Advance)))
    }

    pub fn finish(&mut self, error: Option<String>) {
        if let Some(message) = error {
            self.snapshot.error = message;
        }
        self.request = None;
        self.snapshot.busy = false;
    }

    pub fn apply_sequence(
        &mut self,
        reply: &str,
        sequence: &str,
    ) -> Result<Option<String>, JsError> {
        let reply: MonitorResponse = serde_json::from_str(reply)?;
        self.snapshot.connection(&reply);
        if let Some(issue) = reply.issue.filter(|s| !s.is_empty()) {
            return Ok(Some(issue));
        }
        self.snapshot.sequence = serde_json::from_str(sequence)?;
        Ok(None)
    }

    pub fn refresh_failed(&mut self, reason: &str) {
        self.snapshot.error =
            format!("Sequence applied, but refreshing the sheet failed. {reason}");
    }

    #[allow(
        clippy::missing_const_for_fn,
        reason = "wasm-bindgen cannot export const functions"
    )]
    pub fn close_sequence(&mut self) {
        self.snapshot.editing = false;
    }
    pub fn clear_received(&mut self) {
        self.snapshot.received.clear();
    }

    pub fn fit(&mut self, pane: &HtmlElement) {
        self.frame.place(pane, None);
    }

    pub fn key(&mut self, pane: &HtmlElement, event: &KeyboardEvent, title: &str) -> bool {
        let key = event.key();
        let target = event.target().and_then(|t| t.dyn_into::<Element>().ok());
        if key == "Escape" && self.request.is_none() {
            event.prevent_default();
            return true;
        }
        if key == "F5"
            || ((event.ctrl_key() || event.meta_key())
                && matches!(key.to_ascii_lowercase().as_str(), "n" | "s" | "o"))
            || (key == "Enter"
                && (event.repeat() || event.is_composing())
                && target
                    .as_ref()
                    .is_some_and(|element| element.id() == format!("{title}-tx")))
        {
            event.prevent_default();
        }
        if target.is_none() || target != pane.query_selector("header").ok().flatten() {
            return false;
        }
        let Some([x, y]) = self.frame.position else {
            return false;
        };
        let next = match key.as_str() {
            "ArrowLeft" => [x - 10.0, y],
            "ArrowRight" => [x + 10.0, y],
            "ArrowUp" => [x, y - 10.0],
            "ArrowDown" => [x, y + 10.0],
            _ => return false,
        };
        event.prevent_default();
        self.frame.place(pane, Some(next));
        false
    }

    pub fn pointer_down(&mut self, pane: &HtmlElement, event: &PointerEvent) {
        if event.button() != 0 || !event.is_primary() {
            return;
        }
        let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
            return;
        };
        let Some(header) = heading(pane) else {
            return;
        };
        if !header.contains(Some(&target)) || target.closest("button").ok().flatten().is_some() {
            return;
        }
        let Some([x, y]) = self.frame.position else {
            return;
        };
        event.prevent_default();
        let _ = header.focus();
        self.frame.drag = [
            f64::from(event.client_x()) - x,
            f64::from(event.client_y()) - y,
        ];
        let _ = header.set_pointer_capture(event.pointer_id());
    }

    pub fn pointer_move(&mut self, pane: &HtmlElement, event: &PointerEvent) {
        if heading(pane).is_some_and(|header| header.has_pointer_capture(event.pointer_id())) {
            let [x, y] = self.frame.drag;
            self.frame.place(
                pane,
                Some([
                    f64::from(event.client_x()) - x,
                    f64::from(event.client_y()) - y,
                ]),
            );
        }
    }
}
