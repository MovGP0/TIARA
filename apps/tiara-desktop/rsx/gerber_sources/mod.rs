//! One draft per layer. The native session serializes parsing and owns revision numbers.
mod text;

use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::{Deserialize, Serialize};
use text::{Buffer, Highlight, InkQuery, Language, Viewport};

crate::instrument_view!(GerberSourceEditor, Snapshot, EditorCommand, render);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    name: String,
    language: Language,
    initial: Option<String>,
    close_request: usize,
    event: Option<EditorEvent>,
    field_id: String,
    font: text::Font,
    viewport: Viewport,
    ink: Option<Highlight>,
}

#[derive(Clone, PartialEq, Deserialize)]
struct EditorEvent {
    sequence: usize,
    value: Response,
}

#[derive(Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Response {
    Cancel,
    Discard,
    SaveClose,
    Checked {
        generation: usize,
        error: Option<String>,
    },
    Saved {
        path: Option<String>,
        error: Option<String>,
    },
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
enum EditorCommand {
    Mounted,
    Close,
    Save,
    Status(Status),
    Check {
        generation: usize,
        bytes: String,
        delay: usize,
    },
    Highlight(InkQuery),
}

#[derive(Clone, PartialEq, Serialize)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "The host tracks independent tab, preview, and modal states"
)]
struct Status {
    dirty: bool,
    busy: bool,
    ready: bool,
    confirm: bool,
    error: String,
}

#[derive(Default, PartialEq, Eq)]
enum Operation {
    #[default]
    Idle,
    Checking,
    Discarding,
    Saving {
        close: bool,
    },
}

struct Draft {
    field: Option<web_sys::HtmlTextAreaElement>,
    buffer: Buffer,
    saved: String,
    original: String,
    newline: &'static str,
    generation: usize,
    operation: Operation,
    diagnostic: String,
    save_error: String,
    notice: String,
    confirm: bool,
    manifest: bool,
}

type SendCommand = Callback<EditorCommand>;

impl Draft {
    fn new(snapshot: &Snapshot) -> Self {
        let original = snapshot.initial.clone().unwrap_or_default();
        let newline = original.find(['\n', '\r']).map_or("\n", |i| {
            if original[i..].starts_with("\r\n") {
                "\r\n"
            } else if original[i..].starts_with('\r') {
                "\r"
            } else {
                "\n"
            }
        });
        let saved = original.replace("\r\n", "\n").replace('\r', "\n");
        Self {
            field: None,
            buffer: Buffer::new(saved.clone()),
            saved,
            original,
            newline,
            generation: 0,
            operation: Operation::Idle,
            diagnostic: String::new(),
            save_error: String::new(),
            notice: String::new(),
            confirm: false,
            manifest: snapshot.language == Language::Json,
        }
    }

    fn status(&self) -> Status {
        Status {
            dirty: self.buffer.value != self.saved,
            busy: matches!(
                self.operation,
                Operation::Saving { .. } | Operation::Discarding
            ),
            ready: !matches!(self.operation, Operation::Checking | Operation::Discarding)
                && self.diagnostic.is_empty(),
            confirm: self.confirm,
            error: if self.save_error.is_empty() {
                self.diagnostic.clone()
            } else {
                self.save_error.clone()
            },
        }
    }

    fn bytes(&self) -> String {
        if self.buffer.value == self.saved {
            self.original.clone()
        } else {
            self.buffer.value.replace('\n', self.newline)
        }
    }

    fn change(&mut self, value: String, discard: bool, send: SendCommand) {
        if self.manifest || self.status().busy {
            return;
        }
        self.buffer = Buffer::new(value);
        self.generation += 1;
        self.operation = if discard {
            Operation::Discarding
        } else {
            Operation::Checking
        };
        self.diagnostic.clear();
        self.save_error.clear();
        self.notice.clear();
        send.call(EditorCommand::Check {
            generation: self.generation,
            bytes: self.bytes(),
            delay: if discard || self.buffer.value == self.saved {
                0
            } else {
                220
            },
        });
    }

    fn revert(&mut self, discard: bool, send: SendCommand) {
        if self.manifest || self.status().busy {
            return;
        }
        self.confirm = false;
        if let Some(field) = &self.field {
            field.set_value(&self.saved);
        }
        self.change(self.saved.clone(), discard, send);
    }

    fn save(&mut self, close: bool, send: SendCommand) {
        let status = self.status();
        if self.manifest || status.busy || !status.ready {
            return;
        }
        self.operation = Operation::Saving { close };
        self.save_error.clear();
        self.notice.clear();
        send.call(EditorCommand::Save);
    }

    fn apply(&mut self, response: &Response, send: SendCommand) {
        match response {
            Response::Cancel => self.confirm = false,
            Response::Discard => self.revert(true, send),
            Response::SaveClose => self.save(true, send),
            Response::Checked { generation, error } => {
                if *generation != self.generation {
                    return;
                }
                if let Some(reason) = error {
                    self.diagnostic.clone_from(reason);
                } else if self.operation == Operation::Discarding {
                    send.call(EditorCommand::Close);
                }
                self.operation = Operation::Idle;
            }
            Response::Saved { path, error } => {
                if let Some(reason) = error {
                    self.save_error = format!("Save failed. {reason}");
                } else if let Some(path) = path {
                    self.original = self.bytes();
                    self.saved.clone_from(&self.buffer.value);
                    self.notice = format!("Saved as {path}");
                    if matches!(self.operation, Operation::Saving { close: true }) {
                        send.call(EditorCommand::Close);
                    }
                }
                self.operation = Operation::Idle;
            }
        }
    }
}

fn render(view: &Snapshot, send: SendCommand) -> Element {
    let mut draft = use_signal(|| Draft::new(view));
    use_effect(use_reactive((&view.event,), move |(event,)| {
        if let Some(event) = event {
            draft.write().apply(&event.value, send);
        }
    }));
    use_effect(use_reactive((&view.close_request,), move |(request,)| {
        if request == 0 {
            return;
        }
        let status = draft.peek().status();
        if status.dirty || !status.ready {
            draft.write().confirm = true;
        } else {
            send.call(EditorCommand::Close);
        }
    }));
    let state = draft.read();
    let status = state.status();
    use_effect(use_reactive((&status,), move |(status,)| {
        send.call(EditorCommand::Status(status));
    }));
    let editor = text::render(view, draft, &state, send);
    let title = view.language.title();
    rsx! {
        section {
            class: "gerber-source",
            aria_label: "Source editor {view.name}",
            onkeydown: move |event| {
                let key = event.as_web_event();
                key.stop_propagation();
                if (key.ctrl_key() || key.meta_key()) && key.key().eq_ignore_ascii_case("s") {
                    event.prevent_default();
                    if !key.repeat() { draft.write().save(false, send); }
                }
            },
            div {
                class: "source-actions",
                strong { "{title}" }
                span { class: "toolbar-spacer" }
                if state.manifest {
                    span { "Read-only" }
                } else {
                    button {
                        r#type: "button",
                        disabled: status.busy || (!status.dirty && status.ready),
                        onclick: move |_| draft.write().revert(false, send),
                        "Revert"
                    }
                    button {
                        r#type: "button",
                        class: "primary",
                        disabled: status.busy || !status.ready,
                        title: "Save original-format source as a copy (Ctrl+S)",
                        onclick: move |_| draft.write().save(false, send),
                        "Save As…"
                    }
                }
            }
            {editor}
            if !state.manifest {
                if !state.save_error.is_empty() {
                    div { role: "alert", "{state.save_error}" }
                } else if !state.diagnostic.is_empty() {
                    div { role: "alert", "Showing last valid artwork. {state.diagnostic}" }
                } else {
                    div {
                        role: "status",
                        if !status.ready { "Checking source…" }
                        else if !state.notice.is_empty() { "{state.notice}" }
                        else { "Live preview" }
                    }
                }
            }
        }
    }
}
