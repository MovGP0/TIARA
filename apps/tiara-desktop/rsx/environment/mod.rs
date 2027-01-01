#[path = "../explorer_state/palette.rs"]
mod palette;
pub use palette::{SHAPES, default_options};
mod colors;

use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Action {
    Copy,
    Open,
}

impl Action {
    const fn icon(self) -> &'static str {
        match self {
            Self::Copy => "copy",
            Self::Open => "open",
        }
    }

    fn caption(self, label: &str) -> String {
        let label = label.to_lowercase();
        match self {
            Self::Copy => format!("Copy {label} path"),
            Self::Open => format!("Open {label}"),
        }
    }
}

const FOLDERS: [(&str, &str); 4] = [
    ("settings", "Settings folder"),
    ("privateCatalog", "Private catalog folder"),
    ("sharedCatalog", "Shared catalog folder"),
    ("temporary", "Temporary folder"),
];

#[derive(Deserialize)]
struct Snapshot {
    title: String,
    paths: Option<BTreeMap<String, String>>,
    error: String,
    busy: bool,
    completed: Option<Action>,
}

#[derive(Serialize)]
enum FolderCommand {
    Close,
    Focus(&'static str),
    Act {
        folder: &'static str,
        action: Action,
    },
}

crate::instrument_view!(EnvironmentDialog, Snapshot, FolderCommand, render);

#[derive(Clone, Copy)]
struct Menu {
    open: Signal<Option<&'static str>>,
    send: Callback<FolderCommand>,
}

impl Menu {
    fn dismiss(mut self) {
        let folder = self.open.write().take();
        if let Some(folder) = folder {
            self.send.call(FolderCommand::Focus(folder));
        }
    }

    fn act(self, folder: &'static str, action: Action, disabled: bool) {
        self.dismiss();
        if !disabled {
            self.send.call(FolderCommand::Act { folder, action });
        }
    }

    fn key(mut self, event: &KeyboardEvent, folder: &'static str, disabled: bool) {
        let shortcut = event
            .modifiers()
            .intersects(Modifiers::CONTROL | Modifiers::META);
        let action = match event.key() {
            Key::Enter => Action::Open,
            Key::Character(key) if shortcut && key.eq_ignore_ascii_case("c") => Action::Copy,
            Key::ContextMenu | Key::F10
                if event.key() == Key::ContextMenu
                    || event.modifiers().contains(Modifiers::SHIFT) =>
            {
                event.prevent_default();
                self.open.set(Some(folder));
                return;
            }
            _ => return,
        };
        event.prevent_default();
        self.act(folder, action, disabled);
    }
}

fn render(view: &Snapshot, send: Callback<FolderCommand>) -> Element {
    let menu = Menu {
        open: use_signal(|| None),
        send,
    };
    rsx! {
        header {
            h2 {
                id: "{view.title}",
                "Environment Variables"
            }
            button {
                r#type: "button",
                "aria-label": "Close Environment Variables",
                onclick: move |_| send.call(FolderCommand::Close),
                "×"
            }
        }
        div {
            class: "environment-body",
            p { "Double-click a path to open its folder. Right-click to copy the path." }
            if let Some(paths) = &view.paths {
                table {
                    "aria-label": "Application folders",
                    thead {
                        tr {
                            th { "Folder" }
                            th { "Path" }
                            th { "Actions" }
                        }
                    }
                    tbody {
                        for (folder, label) in FOLDERS {
                            {row(folder, label, paths.get(folder).map_or("", String::as_str), view.busy, menu)}
                        }
                    }
                }
            } else if view.error.is_empty() {
                p {
                    role: "status",
                    "Reading folders…"
                }
            }
            if !view.error.is_empty() {
                div {
                    role: "alert",
                    class: "dialog-error",
                    "{view.error}"
                }
            }
        }
        footer {
            span {
                role: "status",
                if view.completed == Some(Action::Copy) { "Path copied" }
            }
            span { class: "toolbar-spacer" }
            button {
                r#type: "button",
                class: "primary",
                onmounted: move |event| async move { let _ = event.set_focus(true).await; },
                onclick: move |_| send.call(FolderCommand::Close),
                "Close"
            }
        }
    }
}

fn row(
    folder: &'static str,
    label: &'static str,
    path: &str,
    busy: bool,
    mut menu: Menu,
) -> Element {
    let available = !path.is_empty();
    let disabled = !available || busy;
    rsx! {
        tr {
            th {
                scope: "row",
                "{label}"
            }
            td {
                "data-folder": folder,
                tabindex: available.then_some("0"),
                ondoubleclick: move |_| menu.act(folder, Action::Open, disabled),
                oncontextmenu: move |event| {
                    event.prevent_default();
                    if available { menu.open.set(Some(folder)); }
                },
                onkeydown: move |event| menu.key(&event, folder, disabled),
                "{path}"
                if *menu.open.read() == Some(folder) {
                    div {
                        role: "menu",
                        "aria-label": label,
                        button {
                            r#type: "button",
                            role: "menuitem",
                            onmounted: move |event| async move { let _ = event.set_focus(true).await; },
                            onkeydown: move |event| {
                                event.stop_propagation();
                                if event.key() == Key::Escape {
                                    event.prevent_default();
                                    menu.dismiss();
                                }
                            },
                            onblur: move |_| menu.open.set(None),
                            onclick: move |_| menu.act(folder, Action::Copy, disabled),
                            "Copy as text"
                        }
                    }
                }
            }
            td {
                for action in [Action::Copy, Action::Open] {
                    button {
                        r#type: "button",
                        "aria-label": action.caption(label),
                        title: action.caption(label),
                        disabled,
                        onclick: move |_| menu.act(folder, action, disabled),
                        span { "data-rsx-slot": action.icon() }
                    }
                }
            }
        }
    }
}
