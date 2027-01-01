//! Netlist menu projection and dispatch share one catalogue and the same live guards.
mod catalog;
mod command;

use catalog::MENUS;
use command::{MenuQuery, NetlistMenuCommand};
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

struct Entry {
    id: &'static str,
    caption: &'static str,
    kind: Kind,
}

enum Kind {
    Group(&'static [Entry]),
    Separator,
    Action {
        shortcut: Option<&'static str>,
        address: &'static str,
        command: NetlistMenuCommand,
    },
}

const fn group(id: &'static str, caption: &'static str, children: &'static [Entry]) -> Entry {
    Entry {
        id,
        caption,
        kind: Kind::Group(children),
    }
}

const fn separator(id: &'static str) -> Entry {
    Entry {
        id,
        caption: "-",
        kind: Kind::Separator,
    }
}

const fn action(
    id: &'static str,
    caption: &'static str,
    shortcut: Option<&'static str>,
    address: &'static str,
    command: NetlistMenuCommand,
) -> Entry {
    Entry {
        id,
        caption,
        kind: Kind::Action {
            shortcut,
            address,
            command,
        },
    }
}

impl Entry {
    fn project(&self, query: Option<&MenuQuery>, root: bool) -> Value {
        let mut item = json!({
            "id": self.id,
            "label": self.caption.replace('&', ""),
        });
        if let Some(position) = self.caption.find('&') {
            item["accelerator"] = json!(position);
        }
        if query.is_none() {
            item["caption"] = json!(self.caption);
        }
        match self.kind {
            Kind::Separator => item["separator"] = Value::Bool(true),
            Kind::Group(children) => {
                let key = if root && query.is_some() {
                    "items"
                } else {
                    "children"
                };
                item[key] = Value::Array(
                    children
                        .iter()
                        .map(|child| child.project(query, false))
                        .collect(),
                );
                if !root && let Some(state) = query {
                    item["disabled"] = Value::Bool(!state.available);
                }
            }
            Kind::Action {
                shortcut,
                address,
                command,
            } => {
                if let Some(key) = shortcut {
                    item["shortcut"] = json!(key);
                }
                if let Some(state) = query {
                    item["disabled"] = Value::Bool(!command.enabled(state));
                    if let Some(key) = command.shortcut() {
                        item["shortcut"] = json!(key);
                    }
                    if let Some(checked) = command.checked(state) {
                        item["checked"] = Value::Bool(checked);
                    }
                    if let Some(reason) = command.reason(state) {
                        item["reason"] = json!(reason);
                    }
                } else {
                    item["handler"] = json!(format!("{}Click", self.id));
                    item["address"] = json!(address);
                }
            }
        }
        item
    }

    fn lookup(&self, id: &str) -> Option<NetlistMenuCommand> {
        match self.kind {
            Kind::Action { command, .. } if self.id == id => Some(command),
            Kind::Group(children) => children.iter().find_map(|child| child.lookup(id)),
            _ => None,
        }
    }
}

fn project(query: Option<&MenuQuery>) -> String {
    Value::Array(
        MENUS
            .iter()
            .map(|entry| entry.project(query, true))
            .collect(),
    )
    .to_string()
}

fn parse(snapshot: &str) -> Result<MenuQuery, JsError> {
    serde_json::from_str(snapshot).map_err(|error| JsError::new(&error.to_string()))
}

#[wasm_bindgen(js_name = netlistMenuCatalog)]
pub fn netlist_menu_catalog() -> String {
    project(None)
}

#[wasm_bindgen(js_name = netlistMenuModel)]
pub fn netlist_menu_model(snapshot: &str) -> Result<String, JsError> {
    Ok(project(Some(&parse(snapshot)?)))
}

// Callbacks can outlive a render while the controller acquires a modal lease.
#[wasm_bindgen(js_name = netlistMenuCommand)]
pub fn netlist_menu_command(id: &str, snapshot: &str) -> Result<String, JsError> {
    let query = parse(snapshot)?;
    let command = MENUS
        .iter()
        .find_map(|entry| entry.lookup(id))
        .filter(|command| command.enabled(&query));
    serde_json::to_string(&command).map_err(|error| JsError::new(&error.to_string()))
}
