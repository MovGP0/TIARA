//! Modeless circuit explorer. Search and refresh commands use the latest session,
//! while a row selection retains the token belonging to the displayed node.
#[path = "../explorer_state/mod.rs"]
mod explorer_state;

use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use explorer_state::{Frame, MINIMUM, use_frame};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use wasm_bindgen::JsCast;

crate::instrument_view!(ComponentExplorerWindow, Snapshot, ExplorerCommand, render);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    identity: String,
    node: String,
    label: String,
    parent: Option<String>,
    part: Option<u64>,
    #[serde(default)]
    properties_available: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Info {
    session: String,
    rows: Vec<Row>,
    selected: Option<String>,
    #[serde(default)]
    query: String,
    #[serde(default)]
    search_available: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Dock {
    Left,
    Right,
    Floating,
}

#[derive(Deserialize)]
struct Snapshot {
    info: Info,
    title: String,
    activation: u32,
    revision: u32,
    blocked: bool,
    response: u32,
    reveal: bool,
    error: Option<String>,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum Request {
    Refresh {
        session: String,
    },
    Search {
        session: String,
        query: String,
        next: bool,
    },
    Select {
        session: String,
        node: String,
    },
    Properties {
        session: String,
        node: String,
    },
    Close {
        session: String,
    },
}

#[derive(Serialize)]
#[serde(tag = "type")]
#[allow(
    clippy::enum_variant_names,
    reason = "Command suffix identifies each serialized message"
)]
enum ExplorerCommand {
    RequestCommand { action: Request, id: u32 },
    FocusSheetCommand,
}

#[derive(Default)]
struct Queue {
    entries: VecDeque<Request>,
    issued: u32,
    closing: bool,
}

impl Queue {
    fn push(&mut self, request: Request) {
        if self.closing {
            return;
        }
        match request {
            Request::Close { .. } => {
                self.closing = true;
                self.entries.clear();
            }
            Request::Refresh { .. }
                if self
                    .entries
                    .iter()
                    .any(|entry| matches!(entry, Request::Refresh { .. })) =>
            {
                return;
            }
            _ => {}
        }
        self.entries.push_back(request);
    }

    fn issue(&mut self, session: &str) -> Option<ExplorerCommand> {
        let mut action = self.entries.pop_front()?;
        match &mut action {
            Request::Search { session: token, .. }
            | Request::Refresh { session: token }
            | Request::Close { session: token } => session.clone_into(token),
            Request::Select { .. } | Request::Properties { .. } => {}
        }
        self.issued += 1;
        Some(ExplorerCommand::RequestCommand {
            action,
            id: self.issued,
        })
    }

    fn refresh(&mut self) {
        self.push(Request::Refresh {
            session: String::new(),
        });
    }

    fn close(&mut self) {
        self.push(Request::Close {
            session: String::new(),
        });
    }

    fn search(&mut self, query: String, next: bool) {
        self.push(Request::Search {
            session: String::new(),
            query,
            next,
        });
    }
}

#[derive(Clone, Copy)]
struct Controls {
    root: Signal<Option<web_sys::Element>>,
    queue: Signal<Queue>,
    collapsed: Signal<BTreeSet<String>>,
    send: Callback<ExplorerCommand>,
    disabled: bool,
}

impl Controls {
    fn toggle(mut self, identity: &str) {
        let mut collapsed = self.collapsed.write();
        if !collapsed.remove(identity) {
            collapsed.insert(identity.to_owned());
        }
    }

    fn activate(mut self, session: &str, node: &str, properties: bool) {
        let session = session.to_owned();
        let node = node.to_owned();
        self.queue.write().push(if properties {
            Request::Properties { session, node }
        } else {
            Request::Select { session, node }
        });
    }
}

fn dock_button(layout: Frame, side: Dock) -> Element {
    let label = match side {
        Dock::Left => "Dock Component Explorer left",
        Dock::Right => "Dock Component Explorer right",
        Dock::Floating => "Float Component Explorer",
    };
    rsx! {
        button {
            r#type: "button",
            title: label,
            aria_label: label,
            aria_pressed: "{layout.dock == side}",
            disabled: side != Dock::Floating && !layout.can_dock,
            onclick: move |_| layout.choose(side),
            svg {
                width: "16",
                height: "16",
                view_box: "0 0 16 16",
                "aria-hidden": "true",
                fill: "none",
                stroke: "currentColor",
                if side == Dock::Floating {
                    path { d: "M3 10H1.5V1.5H11V4 M5.5 5.5H14.5V14.5H5.5Z" }
                } else {
                    rect {
                        x: "1.5",
                        y: "2.5",
                        width: "13",
                        height: "11",
                        rx: "1",
                    }
                    path { d: if side == Dock::Left { "M6 3V13" } else { "M10 3V13" } }
                }
            }
        }
    }
}

fn heading(layout: Frame, title: &str, mut controls: Controls) -> Element {
    rsx! {
        header {
            tabindex: "0",
            aria_label: "Move Component Explorer",
            ondoubleclick: move |event| layout.toggle(&event),
            h2 { id: "{title}", "Component Explorer" }
            for side in [Dock::Left, Dock::Right, Dock::Floating] {
                {dock_button(layout, side)}
            }
            button {
                r#type: "button",
                aria_label: "Close Component Explorer",
                onclick: move |_| controls.queue.write().close(),
                "×"
            }
        }
    }
}

struct Tree<'a> {
    rows: Vec<&'a Row>,
    roots: BTreeMap<&'a str, usize>,
    children: BTreeMap<&'a str, usize>,
    selected: Option<&'a str>,
    tab: usize,
    session: &'a str,
}

impl<'a> Tree<'a> {
    fn new(info: &'a Info, collapsed: &BTreeSet<String>) -> Self {
        let mut rows = Vec::new();
        let mut roots = BTreeMap::new();
        let mut children = BTreeMap::new();
        let selected = info.selected.as_deref();
        let mut tab = 0;
        for row in &info.rows {
            if let Some(parent) = row.parent.as_deref() {
                children.entry(parent).or_insert(rows.len());
                if collapsed.contains(parent) {
                    continue;
                }
            } else {
                roots.insert(row.identity.as_str(), rows.len());
            }
            if selected == Some(row.identity.as_str()) {
                tab = rows.len();
            }
            rows.push(row);
        }
        Self {
            rows,
            roots,
            children,
            selected,
            tab,
            session: &info.session,
        }
    }
}

#[derive(Clone, Copy)]
struct Navigation {
    index: usize,
    last: usize,
    parent: Option<usize>,
    child: Option<usize>,
    collapsed: bool,
}

impl Navigation {
    fn key(self, event: &KeyboardEvent, controls: Controls, identity: &str) {
        let target = match event.key() {
            Key::ArrowDown => Some((self.index + 1).min(self.last)),
            Key::ArrowUp => Some(self.index.saturating_sub(1)),
            Key::Home => Some(0),
            Key::End => Some(self.last),
            Key::ArrowLeft if self.parent.is_some() => self.parent,
            Key::ArrowLeft => {
                if !self.collapsed {
                    controls.toggle(identity);
                }
                None
            }
            Key::ArrowRight if self.parent.is_none() => {
                if self.collapsed {
                    controls.toggle(identity);
                    None
                } else {
                    self.child
                }
            }
            _ => return,
        };
        event.prevent_default();
        if let Some(index) = target
            && let Some(root) = controls.root.peek().as_ref()
            && let Ok(rows) = root.query_selector_all("[role=treeitem]")
            && let Ok(i) = u32::try_from(index)
            && let Some(row) = rows
                .item(i)
                .and_then(|node| node.dyn_into::<web_sys::HtmlElement>().ok())
        {
            let _ = row.focus();
        }
    }
}

fn tree_row(tree: &Tree<'_>, index: usize, controls: Controls) -> Element {
    let row = tree.rows[index];
    let child = tree.children.get(row.identity.as_str()).copied();
    let collapsed = controls.collapsed.read().contains(&row.identity);
    let nav = Navigation {
        index,
        last: tree.rows.len() - 1,
        parent: row
            .parent
            .as_deref()
            .and_then(|id| tree.roots.get(id).copied()),
        child,
        collapsed,
    };
    let expandable = row.parent.is_none() && child.is_some();
    let verb = if collapsed { "Expand" } else { "Collapse" };
    let toggle = row.identity.clone();
    let identity = row.identity.clone();
    let session = tree.session.to_owned();
    let node = row.node.clone();
    let properties = row.properties_available;
    rsx! {
            if expandable {
                button {
                    r#type: "button",
                    class: "component-explorer-toggle",
                    tabindex: "-1",
                    aria_label: "{verb} {row.label}",
                    onclick: move |_| controls.toggle(&toggle),
                    if collapsed { "▸" } else { "▾" }
                }
            } else {
                span { class: "component-explorer-indent" }
            }
            button {
                r#type: "button",
                role: "treeitem",
                aria_level: if row.parent.is_some() { "2" } else { "1" },
                aria_expanded: expandable.then(|| (!collapsed).to_string()),
                aria_selected: "{tree.selected == Some(row.identity.as_str())}",
                tabindex: if tree.tab == index { "0" } else { "-1" },
                disabled: controls.disabled,
                onkeydown: move |event| nav.key(&event, controls, &identity),
                onclick: move |event| controls.activate(
                    &session,
                    &node,
                    properties && event.as_web_event().detail() > 1,
                ),
                "{row.label}"
            }
    }
}

fn footer(info: &Info, tree: &Tree<'_>, mut controls: Controls, pending: bool) -> Element {
    let node = tree
        .rows
        .get(tree.tab)
        .filter(|row| row.properties_available)
        .map(|row| row.node.clone());
    let session = info.session.clone();
    let count = info.rows.iter().filter(|row| row.part.is_some()).count();
    rsx! {
        footer {
            button {
                r#type: "button",
                disabled: controls.disabled,
                onclick: move |_| controls.queue.write().refresh(),
                "Refresh"
            }
            button {
                r#type: "button",
                disabled: controls.disabled,
                onclick: move |_| controls.send.call(ExplorerCommand::FocusSheetCommand),
                "Focus schematic"
            }
            button {
                r#type: "button",
                disabled: node.is_none() || controls.disabled,
                onclick: move |_| {
                    if let Some(node) = &node { controls.activate(&session, node, true); }
                },
                "Properties"
            }
            span {
                role: "status",
                if pending { "Working…" } else { "{count} components" }
            }
        }
    }
}

fn scroll(root: &web_sys::Element) {
    if let Ok(Some(row)) = root.query_selector("[role=treeitem][aria-selected=true]") {
        let options = web_sys::ScrollIntoViewOptions::new();
        options.set_block(web_sys::ScrollLogicalPosition::Nearest);
        row.scroll_into_view_with_scroll_into_view_options(&options);
    }
}

fn use_requests(view: &Snapshot, send: Callback<ExplorerCommand>) -> Controls {
    let root = use_signal(|| None::<web_sys::Element>);
    let mut queue = use_signal(Queue::default);
    let mut collapsed = use_signal(BTreeSet::<String>::new);
    let running = queue.read().issued != view.response;
    let ready = !running && !view.blocked && !queue.read().entries.is_empty();
    let disabled = queue.read().closing || (view.blocked && !running);
    use_effect(use_reactive((&view.revision,), move |_| {
        queue.write().refresh();
    }));
    use_effect(use_reactive(
        (&ready, &view.response, &view.info.session),
        move |(ready, _, session)| {
            if ready {
                let command = queue.write().issue(&session);
                if let Some(command) = command {
                    send.call(command);
                }
            }
        },
    ));
    use_effect(use_reactive((&view.activation,), move |_| {
        if let Some(panel) = root.read().as_ref()
            && let Ok(Some(input)) = panel.query_selector("input")
            && let Ok(input) = input.dyn_into::<web_sys::HtmlInputElement>()
        {
            let _ = input.focus();
            input.select();
        }
    }));
    let parent = view
        .info
        .rows
        .iter()
        .find(|row| Some(row.identity.as_str()) == view.info.selected.as_deref())
        .filter(|_| view.error.is_none())
        .and_then(|row| row.parent.clone());
    let reveal = view.reveal && view.error.is_none();
    use_effect(use_reactive((&view.response,), move |(response,)| {
        if response == 0 {
            return;
        }
        if let Some(parent) = &parent {
            let hidden = collapsed.peek().contains(parent);
            if hidden {
                collapsed.write().remove(parent);
            }
        }
        if reveal && let Some(panel) = root.peek().as_ref() {
            scroll(panel);
        }
    }));
    use_effect(move || {
        drop(collapsed.read());
        if let Some(panel) = root.read().as_ref() {
            scroll(panel);
        }
    });
    Controls {
        root,
        queue,
        collapsed,
        send,
        disabled,
    }
}

fn render(view: &Snapshot, send: Callback<ExplorerCommand>) -> Element {
    let mut controls = use_requests(view, send);
    let mut query = use_signal(|| view.info.query.clone());
    let mut focused = use_signal(|| false);
    let tree = Tree::new(&view.info, &controls.collapsed.read());
    let available = view.info.search_available;
    let running = controls.queue.read().issued != view.response;
    let pending = running || !controls.queue.read().entries.is_empty();
    let closing = controls.queue.read().closing;
    let error = view.error.as_deref().filter(|_| !running);
    let layout = use_frame();
    let dock = layout.dock.name();
    let preview = layout.preview();
    rsx! {
        section {
            class: "component-explorer-window island",
            "data-dock": dock,
            "data-drop": preview,
            role: "dialog",
            aria_modal: "false",
            aria_labelledby: "{view.title}",
            style: layout.style(),
            onmounted: move |event| controls.root.set(Some(event.as_web_event())),
            onpointerdown: move |event| layout.start(&event),
            onpointermove: move |event| layout.movement(&event),
            onpointerup: move |event| layout.finish(&event,false),
            onpointercancel: move |event| layout.finish(&event,true),
            onlostpointercapture: move |event| layout.finish(&event,true),
            onkeydown: move |event| {
                let key=event.as_web_event();
                key.stop_propagation();
                if key.key()=="F5" || ((key.ctrl_key() || key.meta_key()) &&
                    matches!(key.key().to_ascii_lowercase().as_str(),"n"|"o"|"s")) {
                    event.prevent_default();
                }
                match event.key() {
                    Key::Escape => {
                        event.prevent_default();
                        controls.queue.write().close();
                    }
                    Key::F3 => {
                        event.prevent_default();
                        if available { controls.queue.write().search(query(), true); }
                    }
                    _ => {}
                }
            },
            {heading(layout, &view.title, controls)}
            input {
                class: "component-explorer-search",
                aria_label: "Search circuit tree",
                placeholder: "<Search>",
                value: query(),
                disabled: !available || closing,
                title: if available { "Search by prefix; F3 finds the next match" } else { "Locale-aware search requires Windows" },
                onfocus: move |_| focused.set(true),
                onblur: move |_| focused.set(false),
                oninput: move |event| {
                    let value = event.value();
                    query.set(value.clone());
                    controls.queue.write().search(value, false);
                },
            }
            div {
                class: if focused() { "component-explorer-tree search-active" } else { "component-explorer-tree" },
                role: "tree",
                aria_label: "Open circuits and components",
                for (index, row) in tree.rows.iter().enumerate() {
                    div {
                        key: "{row.identity}",
                        class: if row.parent.is_some() { "component-explorer-row child" } else { "component-explorer-row root" },
                        {tree_row(&tree, index, controls)}
                    }
                }
            }
            if let Some(message) = error {
                p {
                    role: "alert",
                    class: "component-explorer-error",
                    "{message}"
                }
            }
            {footer(&view.info, &tree, controls, pending)}
            div {
                role: "separator",
                aria_label: "Resize Component Explorer",
                aria_orientation: "vertical",
                tabindex: "0",
                aria_valuenow: "{layout.width}",
                aria_valuemin: "{MINIMUM.min(layout.maximum)}",
                aria_valuemax: "{layout.maximum}",
                class: "component-explorer-resize",
                onkeydown: move |event| layout.resize_key(&event),
            }
        }
    }
}
