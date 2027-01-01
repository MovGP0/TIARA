//! Document docking. The webview owns the mounted editors and native windows.
mod drag;
mod overlay;
mod strip;

use dioxus::prelude::{Key, KeyboardEvent};
use dioxus_web::WebEventExt;
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

#[derive(Clone, Deserialize, Serialize)]
struct Window {
    id: String,
    label: String,
}

#[derive(Deserialize, Serialize)]
struct Groups {
    // The first entry owned by a window is its selected tab.
    members: Vec<(String, String)>,
    roster: Vec<Window>,
}

#[derive(Deserialize)]
enum OwnershipCommand {
    ReturnWindowCommand(String),
    MoveTabCommand { id: String, target: Option<String> },
}

#[wasm_bindgen]
pub fn dock_ownership(previous: &str, action: &str) -> Result<String, JsError> {
    let mut groups: Groups = serde_json::from_str(previous)?;
    match serde_json::from_str(action)? {
        OwnershipCommand::ReturnWindowCommand(window) => {
            groups.members.retain(|(_, owner)| *owner != window);
        }
        OwnershipCommand::MoveTabCommand { id, target } => {
            groups.members.retain(|(tab, _)| *tab != id);
            if let Some(owner) = target {
                groups.members.insert(0, (id, owner));
            }
        }
    }
    groups
        .roster
        .retain(|window| groups.members.iter().any(|(_, owner)| *owner == window.id));
    for (_, owner) in &groups.members {
        if groups.roster.iter().any(|window| window.id == *owner) {
            continue;
        }
        let mut number = 1;
        while groups
            .roster
            .iter()
            .any(|w| w.label == format!("Editor {number}"))
        {
            number += 1;
        }
        groups.roster.push(Window {
            id: owner.clone(),
            label: format!("Editor {number}"),
        });
    }
    Ok(serde_json::to_string(&groups)?)
}

fn closest(event: &web_sys::Event, selector: &str) -> Option<web_sys::Element> {
    event
        .target()?
        .dyn_into::<web_sys::Element>()
        .ok()?
        .closest(selector)
        .ok()?
}

fn consume(event: &KeyboardEvent) {
    event.prevent_default();
    event.stop_propagation();
    event.as_web_event().stop_propagation();
}

enum Navigation {
    Tabs,
    Menu,
}

fn navigate(event: &KeyboardEvent, kind: Navigation) {
    let (parent, selector) = match kind {
        Navigation::Tabs => (".editor-tabs", r#"[role="tab"]:enabled"#),
        Navigation::Menu => (".dock-menu", "button:enabled"),
    };
    let native = event.as_web_event();
    let Some(list) = closest(&native, parent) else {
        return;
    };
    let Ok(items) = list.query_selector_all(selector) else {
        return;
    };
    let count = items.length();
    if count == 0 {
        return;
    }
    let current = closest(&native, selector)
        .and_then(|el| {
            (0..count).find(|&i| {
                items
                    .get(i)
                    .is_some_and(|node| node.is_same_node(Some(&el)))
            })
        })
        .unwrap_or_default();
    let index = match (kind, event.key()) {
        (Navigation::Tabs, Key::Home) => 0,
        (Navigation::Tabs, Key::End) => count - 1,
        (Navigation::Tabs, Key::ArrowRight) | (Navigation::Menu, Key::ArrowDown) => {
            (current + 1) % count
        }
        (Navigation::Tabs, Key::ArrowLeft) | (Navigation::Menu, Key::ArrowUp) => {
            (current + count - 1) % count
        }
        _ => return,
    };
    consume(event);
    if let Some(item) = items
        .get(index)
        .and_then(|n| n.dyn_into::<web_sys::HtmlElement>().ok())
    {
        let _ = item.focus();
    }
}

#[derive(Deserialize, Serialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub enum Zone {
    Left,
    Right,
    Top,
    Bottom,
    Center,
}

pub fn zone_at(x: f64, y: f64) -> Zone {
    let (zone, distance) = [
        (Zone::Left, x),
        (Zone::Right, 1.0 - x),
        (Zone::Top, y),
        (Zone::Bottom, 1.0 - y),
    ]
    .into_iter()
    .min_by(|a, b| a.1.total_cmp(&b.1))
    .unwrap_or((Zone::Center, 1.0));
    if distance > 0.23 { Zone::Center } else { zone }
}
