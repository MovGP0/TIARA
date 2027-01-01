//! Text tools popup. Both the reference and the active menu use the same tree.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
#[derive(Clone, Copy)]
pub enum MemoShortcut {
    SelectAll,
    Cut,
    Copy,
    Paste,
    Undo,
    Redo,
}

#[wasm_bindgen]
pub fn memo_shortcut(key: &str, primary: bool, alt: bool, shift: bool) -> Option<MemoShortcut> {
    use MemoShortcut::{Copy, Cut, Paste, Redo, SelectAll, Undo};
    if !primary || alt {
        return None;
    }
    match (key, shift) {
        ("a" | "A", false) => Some(SelectAll),
        ("c" | "C", false) => Some(Copy),
        ("x" | "X", false) => Some(Cut),
        ("v" | "V", false) => Some(Paste),
        ("z" | "Z", false) => Some(Undo),
        ("z" | "Z", true) | ("y" | "Y", false) => Some(Redo),
        _ => None,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Service {
    Open,
    Save,
    SaveAs,
    Cut,
    Copy,
    Paste,
}

impl Service {
    const fn reason(self, bound: bool) -> &'static str {
        match (self, bound) {
            (Self::Open, false) => "Opening equation text files is not supported yet.",
            (Self::Save | Self::SaveAs, false) => {
                "Saving equation text files is not supported yet."
            }
            (Self::Cut, false) => "Cutting text to the clipboard is not supported yet.",
            (Self::Copy, false) => "Copying text to the clipboard is not supported yet.",
            (Self::Paste, false) => "Pasting text from the clipboard is not supported yet.",
            (Self::Open, true) => "Open requires the file dialog service and an active text entry.",
            (Self::Save | Self::SaveAs, true) => {
                "Saving requires the file dialog service and an active text entry."
            }
            (Self::Copy, true) => {
                "Copy requires the system clipboard service and an active text entry."
            }
            (Self::Cut, true) => {
                "Cut requires the system clipboard service and an active editable text entry."
            }
            (Self::Paste, true) => {
                "Paste requires the system clipboard service and an active editable text entry."
            }
        }
    }
}

#[derive(Clone, Copy)]
enum Action {
    Service(Service),
    SelectAll,
    Wrap,
    Appearance,
    Separator,
    Group(&'static [Entry]),
}

struct Entry {
    id: &'static str,
    caption: &'static str,
    action: Action,
    address: Option<&'static str>,
}

const fn item(
    id: &'static str,
    caption: &'static str,
    action: Action,
    address: &'static str,
) -> Entry {
    Entry {
        id,
        caption,
        action,
        address: Some(address),
    }
}

const fn separator(id: &'static str) -> Entry {
    Entry {
        id,
        caption: "-",
        action: Action::Separator,
        address: None,
    }
}

const fn group(id: &'static str, caption: &'static str, children: &'static [Entry]) -> Entry {
    Entry {
        id,
        caption,
        action: Action::Group(children),
        address: None,
    }
}

const ITEMS: &[Entry] = &[
    item(
        "OpenMnu",
        "&Open...",
        Action::Service(Service::Open),
        "0146c2d0",
    ),
    item(
        "SaveMnu",
        "&Save...",
        Action::Service(Service::Save),
        "0146c460",
    ),
    item(
        "SaveAsMnu",
        "Save &As...",
        Action::Service(Service::SaveAs),
        "0146c470",
    ),
    separator("N3"),
    item("CutMnu", "Cut", Action::Service(Service::Cut), "0146c690"),
    item(
        "CopyMnu",
        "Copy",
        Action::Service(Service::Copy),
        "0146c6b0",
    ),
    item(
        "PasteMnu",
        "Paste",
        Action::Service(Service::Paste),
        "0146c6d0",
    ),
    item("Selectall1", "Select all", Action::SelectAll, "0146ca10"),
    separator("N1"),
    item("AutoWrapMnu", "Wrap lines", Action::Wrap, "0146c620"),
    separator("N2"),
    item("PopupText", "Popup text", Action::Appearance, "0146c6f0"),
    group(
        "Background1",
        "&Background",
        &[
            item(
                "TransparentMnu",
                "Transparent",
                Action::Appearance,
                "0146b9c0",
            ),
            item("OpaqueMnu", "Opaque...", Action::Appearance, "0146ba00"),
        ],
    ),
    group(
        "Border1",
        "B&order",
        &[
            item("NoneMnu", "None", Action::Appearance, "0146bdb0"),
            item("SolidMnu", "Solid", Action::Appearance, "0146be00"),
            item("DottedMnu", "Dotted", Action::Appearance, "0146c1f0"),
        ],
    ),
    item(
        "Properties1",
        "&Properties...",
        Action::Appearance,
        "0146b080",
    ),
];

#[derive(Deserialize)]
struct Setting {
    checked: Option<bool>,
    reason: Option<String>,
}

#[derive(Deserialize)]
struct MenuQuery {
    available: bool,
    services: BTreeMap<Service, bool>,
    #[serde(default)]
    settings: BTreeMap<String, Setting>,
}

#[derive(Serialize, Default)]
struct MenuItem<'a> {
    id: &'static str,
    label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    caption: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    handler: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    address: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    accelerator: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    shortcut: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    separator: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    checked: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    disabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    command: Option<MenuCommand>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    children: Vec<Self>,
}

#[derive(Serialize)]
enum MenuCommand {
    SelectAll,
    Setting,
    Service(Service),
}

impl Entry {
    fn build<'a>(&self, query: Option<&'a MenuQuery>) -> MenuItem<'a> {
        let mut row = MenuItem {
            id: self.id,
            label: self.caption.replace('&', ""),
            accelerator: self.caption.find('&'),
            shortcut: match self.action {
                Action::SelectAll => Some("Ctrl+A"),
                Action::Service(Service::Cut) => Some("Ctrl+X"),
                Action::Service(Service::Copy) => Some("Ctrl+C"),
                Action::Service(Service::Paste) => Some("Ctrl+V"),
                _ => None,
            },
            ..MenuItem::default()
        };
        if query.is_none() {
            row.caption = Some(self.caption);
            row.address = self.address;
            row.handler = self.address.map(|_| format!("{}Click", self.id));
        }
        match self.action {
            Action::Separator => row.separator = Some(true),
            Action::Group(entries) => {
                row.disabled = query.map(|state| !state.available);
                row.children = entries.iter().map(|entry| entry.build(query)).collect();
            }
            action => {
                if let Some(state) = query {
                    row.bind(action, state);
                }
            }
        }
        row
    }
}

impl<'a> MenuItem<'a> {
    fn bind(&mut self, action: Action, state: &'a MenuQuery) {
        self.disabled = Some(!state.available);
        if let Some(setting) = state.settings.get(self.id) {
            self.command = Some(MenuCommand::Setting);
            self.checked = setting.checked;
            self.reason = setting.reason.as_deref();
            self.disabled = Some(!state.available || self.reason.is_some_and(|s| !s.is_empty()));
            return;
        }
        match action {
            Action::Service(service) => {
                let bound = state.services.get(&service);
                self.command = bound.map(|_| MenuCommand::Service(service));
                self.reason = Some(service.reason(bound.is_some()));
                self.disabled = Some(!state.available || bound != Some(&true));
            }
            Action::SelectAll => self.command = Some(MenuCommand::SelectAll),
            Action::Wrap | Action::Appearance => {
                self.disabled = Some(true);
                self.reason = Some(if matches!(action, Action::Wrap) {
                    "Wrapping requires an active text editor."
                } else {
                    "This text session does not provide editable appearance settings."
                });
            }
            Action::Separator | Action::Group(_) => {}
        }
    }
}

#[derive(Serialize)]
struct MenuResponse<'a> {
    id: &'static str,
    label: &'static str,
    items: Vec<MenuItem<'a>>,
}

#[wasm_bindgen]
pub fn memo_menu(query: &str) -> Result<String, JsError> {
    let state: Option<MenuQuery> = serde_json::from_str(query)?;
    Ok(serde_json::to_string(&MenuResponse {
        id: "TTPopUpBtn",
        label: "Text tools",
        items: ITEMS
            .iter()
            .map(|entry| entry.build(state.as_ref()))
            .collect(),
    })?)
}
