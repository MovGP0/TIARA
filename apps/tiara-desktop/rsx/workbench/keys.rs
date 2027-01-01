use super::encode;
use serde::{Deserialize, Serialize};
use wasm_bindgen::{JsCast, prelude::*};
use web_sys::{Element, KeyboardEvent};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Independent capabilities and event ownership"
)]
struct KeyQuery {
    modal: bool,
    busy: bool,
    exam: bool,
    metadata_selection: bool,
    reference: Option<String>,
    available: bool,
    editable: bool,
    can_label: bool,
    transformable: bool,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum KeyCommand<'a> {
    Menu { id: &'a str },
    Disarm,
    Select,
    Label,
    Tool { tool: &'static str },
    Delete,
    Rotate,
}

fn within(target: Option<&Element>, selector: &str) -> bool {
    target.is_some_and(|node| node.closest(selector).ok().flatten().is_some())
}

fn control_command(key: &str, shift: bool) -> Option<&'static str> {
    Some(match key {
        "n" => "mnNew",
        "o" => "Open",
        "s" if shift => "SaveAs",
        "s" => "Save",
        "z" if shift => "mnRedo",
        "z" => "mnUndo",
        "y" => "mnRedo",
        "a" => "mnSelectAll",
        "c" => "Copy",
        "x" => "Cut",
        "v" => "Paste",
        _ => return None,
    })
}

fn tool(key: &str) -> Option<&'static str> {
    Some(match key {
        "r" => "R",
        "c" => "C",
        "l" => "L",
        "d" => "D",
        "v" => "V",
        "i" => "I",
        "g" => "GND",
        "w" => "wire",
        "h" => "pan",
        "s" => "select",
        _ => return None,
    })
}

impl KeyQuery {
    fn command(&self, event: &KeyboardEvent) -> Option<KeyCommand<'_>> {
        let raw = event.key();
        let key = raw.to_lowercase();
        let control = event.ctrl_key() || event.meta_key();
        if self.modal {
            if raw == "F5" || (control && matches!(key.as_str(), "n" | "o" | "s" | "p")) {
                event.prevent_default();
            }
            return None;
        }
        if raw == "F5" {
            event.prevent_default();
            return (!self.busy).then_some(KeyCommand::Menu { id: "mnRedraw" });
        }
        if event.default_prevented() || event.is_composing() {
            return None;
        }
        if control && !event.alt_key() && !event.shift_key() && raw == "," {
            event.prevent_default();
            return (!event.repeat()).then_some(KeyCommand::Menu {
                id: "mnEditorOptions",
            });
        }
        if self.exam && raw == "Escape" {
            event.prevent_default();
            return Some(KeyCommand::Disarm);
        }
        let target = event.target().and_then(|t| t.dyn_into::<Element>().ok());
        let target = target.as_ref();
        if (raw == " " && within(target, "button"))
            || (control && key == "c" && self.metadata_selection)
            || (raw != "F1"
                && (target.is_some_and(|e| e.matches("input, textarea, select").unwrap_or(false))
                    || within(target, ".analysis-table")))
            || (self.exam && !control)
        {
            return None;
        }
        if let Some(id) = self.reference.as_deref() {
            event.prevent_default();
            return (!(self.busy || id == "Contents" && event.repeat()))
                .then_some(KeyCommand::Menu { id });
        }
        if event.alt_key() || !self.available {
            return None;
        }
        if control {
            let id = control_command(&key, event.shift_key())?;
            event.prevent_default();
            // The unavailable assistant shortcut must not fall through to Select All.
            return (!(event.shift_key() && key == "a")).then_some(KeyCommand::Menu { id });
        }
        if within(target, "[role=menubar]") {
            return None;
        }
        if raw == "Escape" {
            return Some(KeyCommand::Select);
        }
        if !self.editable {
            return None;
        }
        let command = match key.as_str() {
            "n" if self.can_label => KeyCommand::Label,
            "delete" => KeyCommand::Delete,
            " " if self.transformable => KeyCommand::Rotate,
            _ => return tool(&key).map(|tool| KeyCommand::Tool { tool }),
        };
        event.prevent_default();
        Some(command)
    }
}

#[wasm_bindgen]
pub fn workbench_key(event: &KeyboardEvent, snapshot: &str) -> Result<String, JsError> {
    let query: KeyQuery = serde_json::from_str(snapshot)?;
    encode(&query.command(event))
}
