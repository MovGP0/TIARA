use super::{Context, encode};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use wasm_bindgen::prelude::*;

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
enum Visibility {
    Resource,
    Always,
    Never,
    InsideMacro,
    InteractiveRunning,
    NotInteractiveRunning,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Independent flags in the reference menu file"
)]
struct Entry {
    id: String,
    label: String,
    visible: bool,
    enabled: bool,
    separator: bool,
    shortcut: Option<String>,
    accelerator: Option<usize>,
    children: Vec<Self>,
    visibility_rule: Visibility,
    reference_unavailable: bool,
}

impl Entry {
    const fn shown(&self, context: &Context) -> bool {
        match self.visibility_rule {
            Visibility::Resource => self.visible,
            Visibility::Always => true,
            Visibility::Never => false,
            Visibility::InsideMacro => context.inside_macro,
            Visibility::InteractiveRunning => context.interactive_running,
            Visibility::NotInteractiveRunning => !context.interactive_running,
        }
    }

    fn resolve(&mut self, context: &Context) {
        self.visible = self.shown(context);
        for child in &mut self.children {
            child.resolve(context);
        }
    }

    fn collect(&self, ids: &mut BTreeSet<String>) {
        ids.insert(self.id.clone());
        for item in &self.children {
            item.collect(ids);
        }
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Action {
    run: bool,
    disabled: bool,
    hidden: bool,
    reason: Option<String>,
    checked: Option<bool>,
}

#[derive(Deserialize)]
struct MenuQuery {
    state: Context,
    actions: BTreeMap<String, Action>,
    #[serde(default)]
    extra: BTreeSet<String>,
}

impl MenuQuery {
    fn visible(&self, entry: &Entry) -> bool {
        entry.shown(&self.state)
            && !self
                .actions
                .get(&entry.id)
                .is_some_and(|action| action.hidden)
    }

    fn items(&self, parent: &Entry, root: bool) -> Vec<Value> {
        let mut items: Vec<_> = parent
            .children
            .iter()
            .filter(|child| self.visible(child))
            .map(|child| self.item(child))
            .collect();
        if !parent.children.is_empty() && self.extra.contains(&parent.id) {
            if root && !items.is_empty() {
                items.push(json!({"id":format!("{}:draft-separator",parent.id),"label":"-","separator":true}));
            }
            // Extra commands retain native callback closures in the adapter.
            items.push(json!({"append":parent.id}));
        }
        items
    }

    fn item(&self, entry: &Entry) -> Value {
        if entry.separator {
            return json!({"id":entry.id,"label":"-","separator":true});
        }
        let action = self.actions.get(&entry.id);
        let children = self.items(entry, false);
        let leaf = children.is_empty();
        let disabled = entry.reference_unavailable
            || action.is_some_and(|a| a.disabled)
            || if leaf {
                !action.is_some_and(|a| a.run)
            } else {
                !entry.enabled
            };
        let reason = if entry.reference_unavailable {
            Some("This command is not supported.")
        } else if leaf && action.is_none() {
            Some("This feature is not available yet.")
        } else {
            action.and_then(|a| a.reason.as_deref())
        };
        let mut item = json!({"id":entry.id,"label":entry.label,"disabled":disabled});
        if let Some(reason) = reason {
            item["reason"] = json!(reason);
        }
        if let Some(index) = entry.accelerator {
            item["accelerator"] = json!(index);
        }
        if let Some(shortcut) = &entry.shortcut {
            item["shortcut"] = json!(shortcut);
        }
        if let Some(checked) = action.and_then(|a| a.checked) {
            item["checked"] = json!(checked);
        }
        if !leaf {
            item["children"] = Value::Array(children);
        }
        item
    }

    fn visit(
        &self,
        entries: &[Entry],
        path: &mut Vec<String>,
        visible: bool,
        rows: &mut Vec<Value>,
    ) {
        for entry in entries.iter().filter(|e| !e.separator) {
            path.push(entry.label.clone());
            let shown = visible && self.visible(entry);
            let state = if !entry.children.is_empty() {
                "submenu"
            } else if entry.reference_unavailable {
                "referenceUnavailable"
            } else if self.actions.get(&entry.id).is_some_and(|a| a.run) {
                "connected"
            } else {
                "pending"
            };
            rows.push(json!({"id":entry.id,"path":path,"visible":shown,"state":state}));
            self.visit(&entry.children, path, shown, rows);
            path.pop();
        }
    }
}

#[wasm_bindgen]
pub struct WorkbenchMenus {
    roots: Vec<Entry>,
    ids: BTreeSet<String>,
}

#[wasm_bindgen]
impl WorkbenchMenus {
    #[wasm_bindgen(constructor)]
    pub fn new(source: &str) -> Result<Self, JsError> {
        let roots: Vec<Entry> = serde_json::from_str(source)?;
        let mut ids = BTreeSet::new();
        for root in &roots {
            root.collect(&mut ids);
        }
        Ok(Self { roots, ids })
    }

    pub fn entries(&self, state: &str) -> Result<String, JsError> {
        let context = serde_json::from_str(state)?;
        let mut roots = self.roots.clone();
        for entry in &mut roots {
            entry.resolve(&context);
        }
        encode(&roots)
    }

    pub fn menus(&self, input: &str) -> Result<String, JsError> {
        let query: MenuQuery = serde_json::from_str(input)?;
        if let Some(id) = query.actions.keys().find(|id| !self.ids.contains(*id)) {
            return Err(JsError::new(&format!(
                "Unknown reference menu command: {id}"
            )));
        }
        let roots: Vec<_> = self
            .roots
            .iter()
            .filter(|root| query.visible(root))
            .map(|root| {
                let mut menu =
                    json!({"id":root.id,"label":root.label,"items":query.items(root,true)});
                if let Some(index) = root.accelerator {
                    menu["accelerator"] = json!(index);
                }
                menu
            })
            .collect();
        encode(&roots)
    }

    pub fn coverage(&self, input: &str) -> Result<String, JsError> {
        let query: MenuQuery = serde_json::from_str(input)?;
        let mut rows = Vec::new();
        query.visit(&self.roots, &mut Vec::new(), true, &mut rows);
        encode(&rows)
    }

    pub fn shortcut(&self, input: &str) -> Result<Option<String>, JsError> {
        let query: ShortcutQuery = serde_json::from_str(input)?;
        Ok(query.find(&self.roots).map(str::to_owned))
    }
}

#[derive(Deserialize)]
struct ShortcutQuery {
    state: Context,
    hidden: BTreeSet<String>,
    key: String,
    control: bool,
    alt: bool,
    shift: bool,
}

impl ShortcutQuery {
    fn find<'a>(&self, entries: &'a [Entry]) -> Option<&'a str> {
        entries
            .iter()
            .filter(|e| {
                e.shown(&self.state) && !e.reference_unavailable && !self.hidden.contains(&e.id)
            })
            .find_map(|e| {
                if e.shortcut.as_deref().is_some_and(|s| self.matches(s)) {
                    Some(e.id.as_str())
                } else {
                    self.find(&e.children)
                }
            })
    }

    fn matches(&self, shortcut: &str) -> bool {
        let normalized = shortcut.to_lowercase();
        let mut parts = normalized.split('+');
        let name = match parts.next_back() {
            Some("del") => "delete",
            Some("ins") => "insert",
            Some("space") => " ",
            Some(name) => name,
            None => return false,
        };
        name == self.key
            && parts.clone().any(|key| key == "ctrl") == self.control
            && parts.clone().any(|key| key == "alt") == self.alt
            && parts.any(|key| key == "shift") == self.shift
    }
}
