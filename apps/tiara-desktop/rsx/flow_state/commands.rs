use super::{Fields, FlowSession};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use wasm_bindgen::JsCast;
use web_sys::{Element, KeyboardEvent};

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub(super) enum EditorCommand {
    Select {
        id: Option<u64>,
    },
    Place {
        index: Option<usize>,
    },
    Add {
        x: i32,
        y: i32,
    },
    Edit {
        draft: Option<Fields>,
    },
    Apply,
    Dismiss,
    Cancel,
    Confirm {
        save: bool,
    },
    Escape,
    #[serde(untagged)]
    Native(Action),
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub(super) enum Action {
    New {
        #[serde(default)]
        discard: bool,
    },
    Open {
        #[serde(default)]
        discard: bool,
    },
    OpenMcu {
        owner: String,
        id: u64,
        discard: bool,
    },
    Close {
        discard: bool,
    },
    Save,
    SaveAs,
    Undo,
    Redo,
    Target {
        target: String,
    },
    Export {
        format: String,
    },
    Add {
        x: i32,
        y: i32,
        block: Value,
    },
    Move {
        id: u64,
        x: i32,
        y: i32,
    },
    Delete {
        id: u64,
    },
    Update {
        id: u64,
        block: Value,
    },
    Label {
        id: u64,
        text: String,
    },
    Connect {
        source: u64,
        branch: usize,
        destination: u64,
    },
    Disconnect {
        source: u64,
        branch: usize,
    },
}

impl Action {
    pub(super) const fn leaving(&self) -> bool {
        matches!(
            self,
            Self::New { .. } | Self::Open { .. } | Self::OpenMcu { .. } | Self::Close { .. }
        )
    }

    pub(super) const fn discard(&mut self) {
        match self {
            Self::New { discard }
            | Self::Open { discard }
            | Self::OpenMcu { discard, .. }
            | Self::Close { discard } => *discard = true,
            _ => {}
        }
    }
}

impl FlowSession {
    pub(super) fn key_command(&self, event: &KeyboardEvent) -> Option<EditorCommand> {
        if self.prompt.is_some() || event.default_prevented() || event.alt_key() {
            return None;
        }
        let key = event.key().to_ascii_lowercase();
        if !(event.ctrl_key() || event.meta_key()) {
            return (key == "escape").then_some(EditorCommand::Escape);
        }
        if !matches!(key.as_str(), "s" | "o" | "n" | "z" | "y") {
            return None;
        }
        if matches!(key.as_str(), "z" | "y")
            && event
                .target()
                .and_then(|node| node.dyn_into::<Element>().ok())
                .and_then(|node| {
                    node.closest("input,textarea,select,[contenteditable=true]")
                        .ok()
                        .flatten()
                })
                .is_some()
        {
            return None;
        }
        event.prevent_default();
        if event.repeat() {
            return None;
        }
        Some(EditorCommand::Native(match key.as_str() {
            "s" if event.shift_key() => Action::SaveAs,
            "s" => Action::Save,
            "n" => Action::New { discard: false },
            "o" => Action::Open { discard: false },
            _ if self.draft.is_some() => return None,
            "z" if !event.shift_key() && self.chart.can_undo => Action::Undo,
            "z" if !event.shift_key() => return None,
            "y" | "z" if self.chart.can_redo => Action::Redo,
            _ => return None,
        }))
    }
}
